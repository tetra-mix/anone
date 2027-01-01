//! Reaches the other PC of a visit by its key, with iroh. The server says which key that is, and by which relays it can be found.
//! Where there is a direct way, iroh finds it from there.
//!
//! The one who calls opens a stream and says which connection this is for. The other one only answers when it waits for just
//! that, from just that key. Everything after that is for the [`Link`].

use crate::{
    frames::{Frames, frame},
    link::Link,
};
use iroh::{
    Endpoint, EndpointAddr, EndpointId, RelayMap, RelayMode, RelayUrl, SecretKey,
    endpoint::{Connection, IdleTimeout, QuicTransportConfig, RecvStream, SendStream, VarInt, presets},
};
use std::{
    collections::HashMap,
    fmt,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::{
    sync::oneshot,
    task::AbortHandle,
    time::{sleep, timeout},
};
use uuid::Uuid;

const ALPN: &[u8] = b"anone/visit/1";
/// Without a sign of life for this long, the line is dead. QUIC counts from the last sign of this side that came after the last one
/// from there, and there is one every second. So it can take 4 seconds.
const SILENCE: Duration = Duration::from_secs(3);
const SIGN: Duration = Duration::from_secs(1);
/// How long it may take to get there and back, as long as nobody knows.
const FIRST_GUESS: Duration = Duration::from_millis(100);
/// How long to wait for the last words to get there before this side hangs up.
const LAST_WORDS: Duration = Duration::from_secs(1);
/// For one try to get through, and until the next one. The other PC may not wait for the call yet.
const TRY: Duration = Duration::from_secs(5);
const TRY_AGAIN: Duration = Duration::from_millis(300);
/// What the one who is called says to the right call.
const COME_IN: &str = "";
const PIECE: usize = 4_096;

/// What makes this PC the one that it is for others. It never leaves the PC.
#[derive(Clone)]
pub struct Key(SecretKey);

impl Key {
    pub fn generate() -> Self {
        Self(SecretKey::generate())
    }

    pub fn from_bytes(bytes: &[u8; 32]) -> Self {
        Self(SecretKey::from_bytes(bytes))
    }

    pub fn to_bytes(&self) -> [u8; 32] {
        self.0.to_bytes()
    }

    /// What others know this PC by.
    pub fn id(&self) -> String {
        self.0.public().to_string()
    }
}

impl fmt::Debug for Key {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Key({})", self.id())
    }
}

/// How this PC is connected to all others.
#[derive(Clone, PartialEq, Eq)]
pub struct Net {
    pub relays: Vec<String>,
    /// Lets this PC use the relays.
    pub token: Option<String>,
    /// The other PC does not learn the address of this one. Nothing is sent to it directly, and where no relay can be reached they
    /// do not find each other.
    pub relay_only: bool,
}

/// What both have been told of one connection.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Peer {
    /// See [`Key::id`].
    pub id: String,
    pub nonce: Uuid,
}

/// Where all calls of this PC start and arrive. It is only connected while there is one.
#[derive(Clone)]
pub struct Station(Arc<Inner>);

struct Inner {
    key: Key,
    desk: tokio::sync::Mutex<Option<Arc<Desk>>>,
}

/// The connection of this PC to the net.
struct Desk {
    net: Net,
    relays: Vec<RelayUrl>,
    endpoint: Endpoint,
    awaited: Arc<Awaited>,
    door: AbortHandle,
}

type Awaited = Mutex<HashMap<(EndpointId, Uuid), oneshot::Sender<Line>>>;

/// Keeps the desk open.
struct Seat {
    station: Arc<Inner>,
    desk: Option<Arc<Desk>>,
}

struct Line {
    connection: Connection,
    send: SendStream,
    recv: RecvStream,
    frames: Frames,
}

/// Nobody is awaited any more when it is dropped.
struct Waits<'a>(&'a Awaited, (EndpointId, Uuid));

impl Drop for Waits<'_> {
    fn drop(&mut self) {
        locked(self.0).remove(&self.1);
    }
}

fn locked(awaited: &Awaited) -> MutexGuard<'_, HashMap<(EndpointId, Uuid), oneshot::Sender<Line>>> {
    awaited.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Station {
    pub fn new(key: Key) -> Self {
        Self(Arc::new(Inner { key, desk: Default::default() }))
    }

    pub fn id(&self) -> String {
        self.0.key.id()
    }

    /// Calls the other PC until it answers. None when there is no sense in that. All calls are to use the same `net`: with another
    /// one, those from before end.
    pub async fn call(&self, net: &Net, peer: &Peer) -> Option<Link> {
        let id: EndpointId = peer.id.parse().ok()?;
        let seat = self.sit_down(net).await?;
        loop {
            let desk = seat.desk();
            if let Ok(Some(line)) = timeout(TRY, desk.reach(id, peer.nonce)).await {
                return Some(carry(line, seat));
            }
            if desk.endpoint.is_closed() {
                return None;
            }
            sleep(TRY_AGAIN).await;
        }
    }

    /// Waits until the other PC calls. All others who call are turned away.
    pub async fn wait(&self, net: &Net, peer: &Peer) -> Option<Link> {
        let id: EndpointId = peer.id.parse().ok()?;
        let seat = self.sit_down(net).await?;
        let (found, line) = oneshot::channel();
        let desk = seat.desk().clone();
        locked(&desk.awaited).insert((id, peer.nonce), found);
        let _waits = Waits(&desk.awaited, (id, peer.nonce));
        tokio::select! {
            line = line => Some(carry(line.ok()?, seat)),
            _ = desk.endpoint.closed() => None,
        }
    }

    async fn sit_down(&self, net: &Net) -> Option<Seat> {
        let mut desk = self.0.desk.lock().await;
        if desk.as_ref().is_some_and(|desk| desk.net != *net || desk.endpoint.is_closed())
            && let Some(old) = desk.take()
        {
            // Two with the same key would take the relay from each other.
            old.endpoint.close().await;
        }
        if desk.is_none() {
            *desk = Some(Arc::new(Desk::open(&self.0.key, net).await?));
        }
        Some(Seat { station: self.0.clone(), desk: desk.clone() })
    }
}

impl Seat {
    fn desk(&self) -> &Arc<Desk> {
        self.desk.as_ref().expect("it is only given up at the end")
    }
}

/// The last one to leave closes it.
impl Drop for Seat {
    fn drop(&mut self) {
        let (station, mine) = (self.station.clone(), self.desk.take());
        // Without a runtime everything ends anyway.
        let Ok(runtime) = tokio::runtime::Handle::try_current() else { return };
        runtime.spawn(async move {
            let mut desk = station.desk.lock().await;
            drop(mine);
            if desk.as_ref().is_some_and(|desk| Arc::strong_count(desk) == 1)
                && let Some(last) = desk.take()
            {
                last.endpoint.close().await;
            }
        });
    }
}

impl Desk {
    async fn open(key: &Key, net: &Net) -> Option<Self> {
        let relays: Vec<RelayUrl> = net.relays.iter().filter_map(|url| url.parse().ok()).collect();
        // They are all that the two know of each other at first.
        if relays.is_empty() {
            return None;
        }
        let map: RelayMap = relays.iter().cloned().map(iroh::RelayConfig::from).collect();
        let map = match &net.token {
            Some(token) => map.with_auth_token(token),
            None => map,
        };
        let transport = QuicTransportConfig::builder()
            .max_idle_timeout(Some(IdleTimeout::try_from(SILENCE).expect("it is short")))
            // The first words get lost while the other PC is not at the relay yet. They are said again sooner then.
            .initial_rtt(FIRST_GUESS)
            .keep_alive_interval(SIGN)
            .default_path_keep_alive_interval(SIGN)
            .default_path_max_idle_timeout(SILENCE)
            .max_concurrent_bidi_streams(VarInt::from_u32(1))
            .max_concurrent_uni_streams(VarInt::from_u32(0));
        // `Minimal` asks nobody for addresses and tells nobody.
        let builder = Endpoint::builder(presets::Minimal)
            .secret_key(key.0.clone())
            .alpns(vec![ALPN.to_vec()])
            .relay_mode(RelayMode::Custom(map))
            .transport_config(transport.build());
        let builder = if net.relay_only { builder.clear_ip_transports() } else { builder };
        let endpoint = builder.bind().await.ok()?;
        let awaited = Arc::new(Awaited::default());
        let door = tokio::spawn(answer(endpoint.clone(), awaited.clone())).abort_handle();
        Some(Self { net: net.clone(), relays, endpoint, awaited, door })
    }

    async fn reach(&self, id: EndpointId, nonce: Uuid) -> Option<Line> {
        let address = self.relays.iter().cloned().fold(EndpointAddr::new(id), EndpointAddr::with_relay_url);
        // iroh ends it when the other one has another key.
        let connection = self.endpoint.connect(address, ALPN).await.ok()?;
        let (send, recv) = connection.open_bi().await.ok()?;
        let mut line = Line { connection, send, recv, frames: Frames::default() };
        line.say(&nonce.to_string()).await?;
        (line.hear().await? == COME_IN).then_some(line)
    }
}

impl Drop for Desk {
    fn drop(&mut self) {
        self.door.abort();
    }
}

/// Lets in who is awaited, once.
async fn answer(endpoint: Endpoint, awaited: Arc<Awaited>) {
    while let Some(incoming) = endpoint.accept().await {
        let awaited = awaited.clone();
        tokio::spawn(timeout(TRY, async move {
            let connection = incoming.await.ok()?;
            let id = connection.remote_id();
            // Before anything of what they say is read.
            if !locked(&awaited).keys().any(|(known, _)| *known == id) {
                connection.close(VarInt::from_u32(0), b"");
                return None;
            }
            let (send, recv) = connection.accept_bi().await.ok()?;
            let mut line = Line { connection, send, recv, frames: Frames::default() };
            let nonce = line.hear().await?.parse().ok()?;
            let found = locked(&awaited).remove(&(id, nonce))?;
            line.say(COME_IN).await?;
            found.send(line).ok()
        }));
    }
}

impl Line {
    async fn say(&mut self, text: &str) -> Option<()> {
        self.send.write_all(&frame(text)?).await.ok()
    }

    /// None when the line has ended, or makes no sense. It can be given up and called again without losing anything.
    async fn hear(&mut self) -> Option<String> {
        let mut piece = [0; PIECE];
        loop {
            if let Some(text) = self.frames.next().ok()? {
                return Some(text);
            }
            let size = self.recv.read(&mut piece).await.ok()??;
            self.frames.push(&piece[..size]);
        }
    }
}

/// Moves texts between the line and a [`Link`] until one of the two ends.
fn carry(mut line: Line, seat: Seat) -> Link {
    let (link, mut ours) = Link::pair();
    tokio::spawn(async move {
        loop {
            tokio::select! {
                text = line.hear() => match text {
                    Some(text) => if ours.said.send(text).await.is_err() { break },
                    None => break,
                },
                text = ours.heard.recv() => match text {
                    Some(text) => if line.say(&text).await.is_none() { break },
                    None => {
                        let _ = line.send.finish();
                        let _ = timeout(LAST_WORDS, line.send.stopped()).await;
                        break;
                    }
                },
            }
        }
        line.connection.close(VarInt::from_u32(0), b"");
        drop(seat);
    });
    link
}
