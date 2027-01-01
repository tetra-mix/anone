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
        RTCIceGatheringState, RTCIceServer, RTCIceTransportPolicy, RTCPeerConnectionState, RTCSessionDescription,
        SettingEngine,
    },
};

/// For finding out under which addresses this PC can be reached. What is known by then has to do.
const LOOK_ROUND: Duration = Duration::from_secs(3);
/// Without a sign of life for this long, the line is dead. There is one every second.
const SILENCE: Duration = Duration::from_secs(4);
const SIGN: Duration = Duration::from_secs(1);
/// How long to wait for the last words to get there before this side hangs up.
const LAST_WORDS: Duration = Duration::from_secs(1);

/// A server that helps to find the other one.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Ice {
    pub urls: Vec<String>,
    pub username: Option<String>,
    pub credential: Option<String>,
}

impl Ice {
    /// `webrtc` can only talk to relays over UDP.
    fn relays(&self) -> Vec<String> {
        let can_use = |url: &&String| url.starts_with("turn:") && !url.ends_with("transport=tcp");
        if self.username.is_none() || self.credential.is_none() {
            Vec::new()
        } else {
            self.urls.iter().filter(can_use).cloned().collect()
        }
    }
}

/// How this PC may reach the other one.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Ways {
    pub ice: Vec<Ice>,
    /// The other PC does not learn the address of this one. Without a relay they do not find each other then.
    pub relay_only: bool,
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
pub async fn offer(ways: &Ways) -> Result<(String, Dial)> {
    let Fresh { pc, mut gathered, state, .. } = connect(ways).await?;
    let channel = pc.create_data_channel("anone", None).await?;
    let offer = pc.create_offer(None).await?;
    let sdp = describe(&*pc, offer, &mut gathered, ways).await?;
    let (open, opened) = oneshot::channel();
    tokio::spawn(carry(pc.clone(), state, async move { Some(channel) }, open));
    Ok((sdp, Dial { pc, opened }))
}

/// Answers a call.
pub async fn answer(ways: &Ways, offer: &str) -> Result<(String, Dial)> {
    let Fresh { pc, mut gathered, state, mut channels } = connect(ways).await?;
    pc.set_remote_description(RTCSessionDescription::offer(offer.to_owned())?).await?;
    let answer = pc.create_answer(None).await?;
    let sdp = describe(&*pc, answer, &mut gathered, ways).await?;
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

async fn connect(ways: &Ways) -> Result<Fresh> {
    let finders = ways.ice.iter().map(|ice| RTCIceServer {
        urls: ice.urls.iter().filter(|url| url.starts_with("stun:")).cloned().collect(),
        ..Default::default()
    });
    let relays = ways.ice.iter().map(|ice| RTCIceServer {
        urls: ice.relays(),
        username: ice.username.clone().unwrap_or_default(),
        credential: ice.credential.clone().unwrap_or_default(),
    });
    let servers: Vec<_> = finders.chain(relays).filter(|server| !server.urls.is_empty()).collect();
    // `webrtc` refuses to begin when there is no relay then.
    let policy = if ways.relay_only { RTCIceTransportPolicy::Relay } else { RTCIceTransportPolicy::All };
    let configuration = RTCConfigurationBuilder::new().with_ice_servers(servers).with_ice_transport_policy(policy);
    let mut settings = SettingEngine::default();
    settings.set_ice_timeouts(Some(SILENCE), Some(SILENCE), Some(SIGN));
    let (gathered, is_gathered) = watch::channel(false);
    let (state, is_state) = watch::channel(RTCPeerConnectionState::New);
    let (found, channels) = mpsc::channel(1);
    let pc = PeerConnectionBuilder::new()
        .with_configuration(configuration.build())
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
    ways: &Ways,
) -> Result<String> {
    pc.set_local_description(description).await?;
    let _ = timeout(LOOK_ROUND, gathered.wait_for(|all| *all)).await;
    let sdp = pc.local_description().await.ok_or(Error::ErrPeerConnLocalDescriptionNil)?.sdp;
    Ok(if ways.relay_only { only_relays(&sdp) } else { sdp })
}

/// A relay comes with the address that this PC has in its own network, which is what must not get out.
fn only_relays(sdp: &str) -> String {
    let lines = sdp.lines().filter_map(|line| {
        if !line.starts_with("a=candidate:") {
            return Some(line.to_owned());
        }
        let (relay, _) = line.split_once(" raddr ").filter(|(relay, _)| relay.ends_with(" typ relay"))?;
        Some(format!("{relay} raddr 0.0.0.0 rport 0"))
    });
    lines.map(|line| line + "\r\n").collect()
}

/// Until the other PC has said that it has everything.
async fn arrived(channel: &dyn DataChannel) {
    while channel.outstanding_bytes().await.is_ok_and(|bytes| bytes > 0) {
        sleep(Duration::from_millis(10)).await;
    }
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
                        let _ = timeout(LAST_WORDS, arrived(&*channel)).await;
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
