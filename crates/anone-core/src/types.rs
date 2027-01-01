//! The same shapes as `packages/contracts`. Both sides are tested with the files in `packages/contracts/fixtures`.

use serde::{Deserialize, Deserializer, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

pub const PROTOCOL: u32 = 1;
pub const REVISION_HEADER: &str = "x-anone-revision";
/// `local`: this app thinks for its mascot itself.
pub const BRAIN_HEADER: &str = "x-anone-brain";
pub const PEER_HEADER: &str = "x-anone-peer";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Receive {
    /// The person has not been told yet that mascots come without asking. So none comes.
    Ask,
    Auto,
    Deny,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisitState {
    Preparing,
    /// The two PCs look for each other. Only for visits with a link.
    Connecting,
    Active,
    Returning,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisitAction {
    Ready,
    Hidden,
    Call,
    Dismiss,
    /// The head, which has stayed at home, wants it back.
    Leave,
}

/// What a PC says of its link to the other one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkAction {
    Connected,
    Lost,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseReason {
    PrepareFailed,
    WentHome,
    Dismissed,
    HostOffline,
    Unfriended,
}

/// What a mascot said to its owner, who called it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Called {
    Coming,
    Staying,
}

/// The character of Ambit that all mascots are, in looks of their own.
pub const CHARACTER: &str = "human-v1";

/// What a mascot looks like: an appearance of Ambit, version 2. It names parts by ID and revision, and never a file.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Look {
    pub version: u32,
    pub character_id: String,
    /// By slot. None leaves the slot empty.
    pub parts: BTreeMap<String, Option<String>>,
    pub morphs: BTreeMap<String, f64>,
    pub materials: BTreeMap<String, Material>,
    /// What it wears, by slot.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub accessories: BTreeMap<String, Accessory>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Accessory {
    pub asset: String,
    /// By the names in its model. What is not here has the color it was made in.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub materials: BTreeMap<String, Material>,
}

impl Look {
    /// As Ambit takes it, which wants to be told about accessories even when there are none.
    pub fn preset(&self) -> String {
        let mut preset = serde_json::to_value(self).expect("its keys are strings");
        preset["accessories"] = serde_json::json!(self.accessories);
        preset.to_string()
    }
}

/// What has become of a mascot since it was born. What it was born with follows from its ID.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Nature {
    pub shifts: Shifts,
    /// The oldest first.
    pub habits: Vec<Habit>,
    /// What it is taken with right now, the oldest first. It shows in what it does, and may come up in a talk.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub into: Vec<Pastime>,
}

/// How far each of the Big Five has moved, from -15 to 15.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Shifts {
    pub extraversion: i8,
    pub openness: i8,
    pub agreeableness: i8,
    pub neuroticism: i8,
    pub conscientiousness: i8,
}

/// What a mascot does every time that something happens.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Habit {
    /// Turns away from someone new, and steals a glance now and then.
    ShyOfStrangers,
    /// Walks a little before it goes to rest.
    WalkBeforeBed,
    /// Stiffens when it is stroked, and turns only then.
    Freeze,
    /// Looks up when the stroking stops.
    LookUp,
    /// Looks round where it has been put.
    LookRound,
    /// Goes on dreaming for a while after a rest.
    SlowToWake,
    /// Goes on looking at the person when a chat is over.
    Linger,
    /// Looks at the place of a guest that has just left.
    LookAfter,
}

/// What a mascot does for fun.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pastime {
    /// The first two with another one, and the others also when it is alone.
    Hop,
    Chase,
    Ball,
    Book,
    Computer,
    Magnifier,
    Walk,
    Watch,
    /// Up on windows.
    Climb,
    Pointer,
}

/// How often it has done each of them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(from = "BTreeMap<Pastime, u32>", into = "BTreeMap<Pastime, u32>")]
pub struct Pastimes([u32; Pastime::ALL.len()]);

impl Pastime {
    pub const ALL: [Self; 10] = [
        Self::Hop,
        Self::Chase,
        Self::Ball,
        Self::Book,
        Self::Computer,
        Self::Magnifier,
        Self::Walk,
        Self::Watch,
        Self::Climb,
        Self::Pointer,
    ];
}

impl Pastimes {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl From<BTreeMap<Pastime, u32>> for Pastimes {
    fn from(map: BTreeMap<Pastime, u32>) -> Self {
        Self(Pastime::ALL.map(|what| map.get(&what).copied().unwrap_or(0)))
    }
}

impl From<Pastimes> for BTreeMap<Pastime, u32> {
    fn from(Pastimes(times): Pastimes) -> Self {
        Pastime::ALL.into_iter().zip(times).filter(|(_, times)| *times > 0).collect()
    }
}

/// Something that leaves a trace in a mascot when it happens day after day.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deed {
    Stroke,
    /// It was touched when it had enough.
    Bother,
    /// With the other mascot, as the next two are.
    Play,
    Chat,
    Quarrel,
    /// The person has said something to it.
    Talk,
    /// The person has put it somewhere else.
    Move,
    /// The mascot that lives where it is a guest sleeps.
    Nap,
    /// The person where it is a guest has work to do.
    Busy,
    Fun(Pastime),
}

/// How often each of them has happened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Deeds {
    pub strokes: u32,
    pub bothers: u32,
    pub plays: u32,
    pub chats: u32,
    pub quarrels: u32,
    pub talks: u32,
    pub moves: u32,
    pub naps: u32,
    pub busy: u32,
    #[serde(default, skip_serializing_if = "Pastimes::is_empty")]
    pub pastimes: Pastimes,
}

impl Deeds {
    pub fn add(&mut self, deed: Deed) {
        let count = match deed {
            Deed::Stroke => &mut self.strokes,
            Deed::Bother => &mut self.bothers,
            Deed::Play => &mut self.plays,
            Deed::Chat => &mut self.chats,
            Deed::Quarrel => &mut self.quarrels,
            Deed::Talk => &mut self.talks,
            Deed::Move => &mut self.moves,
            Deed::Nap => &mut self.naps,
            Deed::Busy => &mut self.busy,
            Deed::Fun(what) => &mut self.pastimes.0[what as usize],
        };
        // The server takes no more than this.
        *count = (*count + 1).min(100_000);
    }
}

/// All that has happened to a mascot since this PC got the lease with this epoch.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Lived {
    pub epoch: u64,
    pub deeds: Deeds,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<Mood>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errand: Option<ErrandDone>,
}

/// How a mascot feels, from 0 to 100. It takes that along from one PC to the next.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Mood {
    pub energy: u8,
    pub curiosity: u8,
    pub company: u8,
    pub space: u8,
}

/// Something that a mascot would like to do now, if it can.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Errand {
    pub id: Uuid,
    pub kind: ErrandKind,
    /// The mascot to do it with.
    pub with: Option<Uuid>,
    /// For how much longer, from when the server said so.
    pub for_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrandKind {
    Rest,
    Explore,
    Play,
    Talk,
    /// From a newer server. This app leaves it alone.
    #[serde(other)]
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ErrandDone {
    pub id: Uuid,
    pub how: ErrandEnd,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrandEnd {
    Done,
    Declined,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub color: String,
}

/// How two mascots get along, as far as it is to be seen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Bond {
    Close,
    #[default]
    Plain,
    Distant,
    /// They had a quarrel, and this is the first time since.
    MadeUp,
}

/// How attached a mascot is to its owner.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Fondness {
    Close,
    #[default]
    Plain,
    Apart,
}

/// What can be told of a visit. Each of them has really happened.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaleKind {
    Played,
    Petted,
    Quarrelled,
    MadeUp,
    HostSlept,
    HostOut,
    Busy,
    Late,
    /// What the host has given it to say.
    Message,
}

/// Something that the own mascot has to tell.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tale {
    pub visit_id: Uuid,
    pub kind: TaleKind,
    pub host_name: String,
    pub host_mascot_name: String,
    /// The words of the host, for a message.
    pub text: Option<String>,
    /// It waits to be asked.
    pub asked: bool,
    /// From when on it tells that, in Unix milliseconds.
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub id: Uuid,
    pub mascot_id: Uuid,
    pub mascot_name: String,
    /// None is the look that everyone starts with.
    pub look: Option<Look>,
    pub nature: Nature,
    pub owner_id: Uuid,
    pub owner_name: String,
    pub host_id: Uuid,
    pub host_name: String,
    pub state: VisitState,
    pub note: Option<String>,
    /// Only the host is told.
    pub deadline: Option<i64>,
    /// It may tell others what it hears.
    pub loose: bool,
    /// With the mascot that lives there. Only the host is told.
    pub bond: Option<Bond>,
    /// What the host has given it to say at home. Only the host is told, and the owner hears it from the mascot.
    pub reply: Option<String>,
    pub called: Option<Called>,
    pub reason: Option<CloseReason>,
    pub version: u64,
    /// Only while it is on its way or there, and only when its head stays at home. Without it, the server speaks for it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<LinkTo>,
}

/// How the two PCs of a visit find each other.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct LinkTo {
    /// Of the visit.
    pub epoch: u64,
    /// For one connection.
    pub nonce: Uuid,
    /// Both have said that they are connected.
    pub up: bool,
    /// None is WebRTC.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub way: Option<LinkWay>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinkWay {
    Iroh,
}

/// What helps this PC to find the other one, for one connection.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Ways {
    pub ice: Vec<IceServer>,
    /// Only for a link by iroh.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub iroh: Option<IrohWays>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct IrohWays {
    /// The key of the other PC.
    pub peer: String,
    pub relays: Vec<String>,
    /// Lets this PC use the relays.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct IceServer {
    pub urls: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub username: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub credential: Option<String>,
}

/// What the other PC needs to find this one.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Signal {
    pub nonce: Uuid,
    pub kind: SignalKind,
    pub sdp: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SignalKind {
    Offer,
    Answer,
}

/// It has the addresses of someone's PC in it.
impl std::fmt::Debug for Signal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Signal({:?})", self.kind)
    }
}

/// Otherwise `null` would be the same as nothing.
fn told<'de, D: Deserializer<'de>, T: Deserialize<'de>>(deserializer: D) -> Result<Option<T>, D::Error> {
    T::deserialize(deserializer).map(Some)
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    pub user_id: Uuid,
    pub name: String,
    pub mascot_id: Uuid,
    pub mascot_name: String,
    /// None: the server has not said. Some(None) is the look that everyone starts with.
    #[serde(default, deserialize_with = "told", skip_serializing_if = "Option::is_none")]
    pub look: Option<Option<Look>>,
    pub receive: Receive,
    /// What the own mascot tells this friend when it is there the next time.
    pub note: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub user_id: Uuid,
    pub name: String,
    pub mascot_id: Uuid,
    pub mascot_name: String,
    pub look: Option<Look>,
    pub nature: Nature,
    pub fondness: Fondness,
    pub loose: bool,
    /// Until when no mascot comes to visit, in Unix milliseconds.
    pub rest_until: Option<i64>,
    /// Whether mascots recall earlier conversations with this person. None: the server cannot say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remembers: Option<bool>,
    /// The company that makes the answers, and gets what is said for that. None: it stays on the server.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answers_by: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    pub protocol: u32,
    pub revision: u64,
    pub server_time: i64,
    pub me: Me,
    pub friends: Vec<Friend>,
    pub visits: Vec<Visit>,
    pub tales: Vec<Tale>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TurnStatus {
    Pending,
    Done,
    Failed,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Turn {
    pub id: Uuid,
    pub mascot_id: Uuid,
    pub prompt: String,
    pub answer: String,
    pub status: TurnStatus,
    pub at: i64,
    /// The mascot tells nobody. Once it is so, it stays so.
    pub secret: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Turns {
    pub turns: Vec<Turn>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Changed {
        revision: u64,
    },
    Turn {
        turn: Turn,
    },
    Signal {
        #[serde(rename = "visitId")]
        visit_id: Uuid,
        signal: Signal,
    },
}

/// Someone who starts, with a mascot that has lived on this PC only so far. The PC makes the token and the ID of the mascot, so
/// that the same request again is the same account.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewAccount {
    pub token: String,
    pub mascot_id: Uuid,
    pub name: String,
    pub mascot_name: String,
    pub look: Option<Look>,
    /// A friend's invite or the operator's code. None: they begin alone, to invite others.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub token: String,
    pub user_id: Uuid,
    pub mascot_id: Uuid,
}

impl Account {
    /// For someone who is not registered yet. The IDs and the secret are random.
    pub fn new(mascot_id: Uuid) -> Self {
        let user_id = Uuid::new_v4();
        Self { token: format!("{user_id}.{}", Uuid::new_v4().simple()), user_id, mascot_id }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    pub expires_at: i64,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendTurn {
    pub id: Uuid,
    pub mascot_id: Uuid,
    pub epoch: u64,
    pub text: String,
    /// The company that the person has been told this goes to. Without it, nothing goes there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sent_to: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lease {
    pub epoch: u64,
    pub valid_for_ms: u64,
    pub renew_after_ms: u64,
    /// Only when the lease begins.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mood: Option<Mood>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub errand: Option<Errand>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    Unauthorized,
    NotFound,
    Invalid,
    BadCode,
    Unavailable,
    Conflict,
    NotHere,
    LeaseLost,
    TooMany,
    Internal,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiError {
    pub code: ErrorCode,
    pub retryable: bool,
    pub request_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::de::DeserializeOwned;

    fn round_trip<T: DeserializeOwned + Serialize>(json: &str) {
        let before: serde_json::Value = serde_json::from_str(json).unwrap();
        let typed: T = serde_json::from_value(before.clone()).unwrap();
        assert_eq!(serde_json::to_value(typed).unwrap(), without_pins(before));
    }

    /// Servers still send where they were, for apps from before, and this one does not look at it.
    fn without_pins(mut value: serde_json::Value) -> serde_json::Value {
        if let Some(state) = value.as_object_mut() {
            state.remove("memories");
            for visit in state.get_mut("visits").and_then(|visits| visits.as_array_mut()).into_iter().flatten() {
                visit.as_object_mut().unwrap().remove("pin");
            }
        }
        value
    }

    macro_rules! fixture {
        ($name:literal) => {
            include_str!(concat!("../../../packages/contracts/fixtures/", $name, ".json"))
        };
    }

    #[test]
    fn fixtures_keep_every_field() {
        round_trip::<State>(fixture!("state"));
        round_trip::<Event>(fixture!("event"));
        round_trip::<Event>(fixture!("event_turn"));
        round_trip::<Turns>(fixture!("turns"));
        round_trip::<SendTurn>(fixture!("send_turn"));
        round_trip::<Account>(fixture!("account"));
        round_trip::<Invite>(fixture!("invite"));
        round_trip::<Lease>(fixture!("lease"));
        round_trip::<ApiError>(fixture!("error"));
        round_trip::<NewAccount>(fixture!("new_account"));
        round_trip::<Lived>(fixture!("lived"));
        round_trip::<Visit>(fixture!("visit_link"));
        round_trip::<Ways>(fixture!("ways"));
        round_trip::<Visit>(fixture!("visit_iroh"));
        round_trip::<Ways>(fixture!("ways_iroh"));
        round_trip::<Signal>(fixture!("signal"));
        round_trip::<Event>(fixture!("event_signal"));
    }

    /// What a server from before says. See `PROTOCOL` in packages/contracts.
    #[test]
    fn the_published_version_is_still_understood() {
        round_trip::<State>(fixture!("published/state"));
        round_trip::<Event>(fixture!("published/event"));
        round_trip::<Event>(fixture!("published/event_turn"));
        round_trip::<Turns>(fixture!("published/turns"));
        round_trip::<Account>(fixture!("published/account"));
        round_trip::<Invite>(fixture!("published/invite"));
        round_trip::<Lease>(fixture!("published/lease"));
        round_trip::<ApiError>(fixture!("published/error"));
    }
}
