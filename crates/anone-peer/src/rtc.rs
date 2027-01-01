//! Finds the other PC and opens one WebRTC data channel to it, ordered and without loss.
//!
//! Each side sends a single text, with everything in it that the other one needs. The fingerprint of its key is part of that,
//! and WebRTC ends the connection when the other one has another key. So it is as sure who the other one is as it is where that
//! text came from.

use crate::link::Link;
use std::{sync::Arc, time::Duration};
use tokio::{
    sync::{mpsc, oneshot, watch},
    time::{sleep, timeout},
};
use webrtc::{
    data_channel::{DataChannel, DataChannelEvent},
    error::{Error, Result},
    peer_connection::{
        PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder,
        RTCIceGatheringState, RTCIceServer, RTCPeerConnectionState, RTCSessionDescription, SettingEngine,
    },
};

/// For finding out under which addresses this PC can be reached. What is known by then has to do.
const LOOK_ROUND: Duration = Duration::from_secs(3);
/// Without a sign of life for this long, the line is dead. There is one every second.
const SILENCE: Duration = Duration::from_secs(4);
const SIGN: Duration = Duration::from_secs(1);
/// So that the last words still get there before this side hangs up.
const LAST_WORDS: Duration = Duration::from_millis(300);

/// A server that helps to find the other one.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ice {
    pub urls: Vec<String>,
    pub username: Option<String>,
    pub credential: Option<String>,
}

/// A connection that is not there yet.
pub struct Dial {
    pc: Arc<dyn PeerConnection>,
    opened: oneshot::Receiver<Link>,
}

struct Handler {
    gathered: watch::Sender<bool>,
    state: watch::Sender<RTCPeerConnectionState>,
    channels: mpsc::Sender<Arc<dyn DataChannel>>,
}

#[async_trait::async_trait]
impl PeerConnectionEventHandler for Handler {
    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        if state == RTCIceGatheringState::Complete {
            self.gathered.send_replace(true);
        }
    }

    async fn on_connection_state_change(&self, state: RTCPeerConnectionState) {
        self.state.send_replace(state);
    }

    async fn on_data_channel(&self, channel: Arc<dyn DataChannel>) {
        // One is enough. The others are dropped.
        let _ = self.channels.try_send(channel);
    }
}

/// What `connect` leaves to those who use it.
struct Fresh {
    pc: Arc<dyn PeerConnection>,
    gathered: watch::Receiver<bool>,
    state: watch::Receiver<RTCPeerConnectionState>,
    channels: mpsc::Receiver<Arc<dyn DataChannel>>,
}

/// Calls the other PC. The text is for it, and its answer for [`Dial::accept`].
pub async fn offer(ice: &[Ice]) -> Result<(String, Dial)> {
    let Fresh { pc, mut gathered, state, .. } = connect(ice).await?;
    let channel = pc.create_data_channel("anone", None).await?;
    let offer = pc.create_offer(None).await?;
    let sdp = describe(&*pc, offer, &mut gathered).await?;
    let (open, opened) = oneshot::channel();
    tokio::spawn(carry(pc.clone(), state, async move { Some(channel) }, open));
    Ok((sdp, Dial { pc, opened }))
}

/// Answers a call.
pub async fn answer(ice: &[Ice], offer: &str) -> Result<(String, Dial)> {
    let Fresh { pc, mut gathered, state, mut channels } = connect(ice).await?;
    pc.set_remote_description(RTCSessionDescription::offer(offer.to_owned())?).await?;
    let answer = pc.create_answer(None).await?;
    let sdp = describe(&*pc, answer, &mut gathered).await?;
    let (open, opened) = oneshot::channel();
    tokio::spawn(carry(pc.clone(), state, async move { channels.recv().await }, open));
    Ok((sdp, Dial { pc, opened }))
}

impl Dial {
    pub async fn accept(&self, answer: &str) -> Result<()> {
        self.pc.set_remote_description(RTCSessionDescription::answer(answer.to_owned())?).await
    }

    /// None when they did not find each other.
    pub async fn open(self) -> Option<Link> {
        self.opened.await.ok()
    }
}

async fn connect(ice: &[Ice]) -> Result<Fresh> {
    let servers = ice.iter().cloned().map(|Ice { urls, username, credential }| RTCIceServer {
        urls,
        username: username.unwrap_or_default(),
        credential: credential.unwrap_or_default(),
    });
    let mut settings = SettingEngine::default();
    settings.set_ice_timeouts(Some(SILENCE), Some(SILENCE), Some(SIGN));
    let (gathered, is_gathered) = watch::channel(false);
    let (state, is_state) = watch::channel(RTCPeerConnectionState::New);
    let (found, channels) = mpsc::channel(1);
    let pc = PeerConnectionBuilder::new()
        .with_configuration(RTCConfigurationBuilder::new().with_ice_servers(servers.collect()).build())
        .with_setting_engine(settings)
        .with_handler(Arc::new(Handler { gathered, state, channels: found }))
        .with_udp_addrs(vec!["0.0.0.0:0", "[::]:0"])
        .build()
        .await?;
    Ok(Fresh { pc: Arc::new(pc), gathered: is_gathered, state: is_state, channels })
}

async fn describe(
    pc: &dyn PeerConnection,
    description: RTCSessionDescription,
    gathered: &mut watch::Receiver<bool>,
) -> Result<String> {
    pc.set_local_description(description).await?;
    let _ = timeout(LOOK_ROUND, gathered.wait_for(|all| *all)).await;
    Ok(pc.local_description().await.ok_or(Error::ErrPeerConnLocalDescriptionNil)?.sdp)
}

/// Moves texts between the channel and a [`Link`] until one of the two ends.
async fn carry(
    pc: Arc<dyn PeerConnection>,
    mut state: watch::Receiver<RTCPeerConnectionState>,
    channel: impl Future<Output = Option<Arc<dyn DataChannel>>>,
    mut open: oneshot::Sender<Link>,
) {
    use RTCPeerConnectionState::{Closed, Disconnected, Failed};
    let is_dead = async {
        let _ = state.wait_for(|state| matches!(state, Disconnected | Failed | Closed)).await;
    };
    let talk = async {
        let channel = tokio::select! {
            channel = channel => channel?,
            () = open.closed() => return None,
        };
        loop {
            let event = tokio::select! {
                event = channel.poll() => event?,
                () = open.closed() => return None,
            };
            match event {
                DataChannelEvent::OnOpen => break,
                DataChannelEvent::OnClose => return None,
                _ => {}
            }
        }
        let (link, mut ours) = Link::pair();
        open.send(link).ok()?;
        loop {
            tokio::select! {
                event = channel.poll() => match event? {
                    DataChannelEvent::OnMessage(message) => {
                        // What is no text makes no sense either, and that is for the session to say.
                        let text = String::from_utf8(message.data.to_vec()).unwrap_or_default();
                        if ours.said.send(text).await.is_err() {
                            return None;
                        }
                    }
                    DataChannelEvent::OnClose => return None,
                    _ => {}
                },
                text = ours.heard.recv() => match text {
                    Some(text) => channel.send_text(&text).await.ok()?,
                    None => {
                        sleep(LAST_WORDS).await;
                        return None;
                    }
                },
            }
        }
    };
    let _: Option<()> = tokio::select! {
        ended = talk => ended,
        () = is_dead => None,
    };
    let _ = pc.close().await;
}
