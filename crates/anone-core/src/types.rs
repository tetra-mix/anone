//! The same shapes as `packages/contracts`. Both sides are tested with the files in `packages/contracts/fixtures`.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use uuid::Uuid;

pub const PROTOCOL: u32 = 1;
pub const REVISION_HEADER: &str = "x-anone-revision";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Pin {
    PaperPlane,
    Star,
    Leaf,
    Coffee,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Receive {
    Ask,
    Auto,
    Deny,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisitState {
    Requested,
    Preparing,
    Active,
    Returning,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VisitAction {
    Accept,
    Decline,
    Cancel,
    Ready,
    Hidden,
    Recall,
    Dismiss,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CloseReason {
    Declined,
    Cancelled,
    Expired,
    PrepareFailed,
    TimeUp,
    Recalled,
    Dismissed,
    HostOffline,
    Unfriended,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Party {
    Owner,
    Host,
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
}

impl Look {
    /// As Ambit takes it, which wants to be told about accessories too.
    pub fn preset(&self) -> String {
        let mut preset = serde_json::to_value(self).expect("its keys are strings");
        preset["accessories"] = serde_json::json!({});
        preset.to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Material {
    pub color: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Visit {
    pub id: Uuid,
    pub mascot_id: Uuid,
    pub mascot_name: String,
    /// None is the look that everyone starts with.
    pub look: Option<Look>,
    pub owner_id: Uuid,
    pub owner_name: String,
    pub host_id: Uuid,
    pub host_name: String,
    pub started_by: Party,
    pub state: VisitState,
    pub owner_ok: bool,
    pub host_ok: bool,
    pub minutes: u32,
    pub note: Option<String>,
    pub deadline: i64,
    pub reason: Option<CloseReason>,
    pub pin: Option<Pin>,
    pub version: u64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Friend {
    pub user_id: Uuid,
    pub name: String,
    pub mascot_id: Uuid,
    pub mascot_name: String,
    pub receive: Receive,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Memory {
    pub visit_id: Uuid,
    pub mascot_id: Uuid,
    pub mascot_name: String,
    pub giver_id: Uuid,
    pub giver_name: String,
    pub owner_id: Uuid,
    pub pin: Pin,
    pub worn: bool,
    pub at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Me {
    pub user_id: Uuid,
    pub name: String,
    pub mascot_id: Uuid,
    pub mascot_name: String,
    pub look: Option<Look>,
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
    /// The latest first.
    pub memories: Vec<Memory>,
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
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Turns {
    pub turns: Vec<Turn>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Event {
    Changed { revision: u64 },
    Turn { turn: Turn },
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub token: String,
    pub user_id: Uuid,
    pub mascot_id: Uuid,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    pub expires_at: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestVisit {
    pub id: Uuid,
    pub host_id: Uuid,
    pub minutes: u32,
    pub note: Option<String>,
}

#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendTurn {
    pub id: Uuid,
    pub mascot_id: Uuid,
    pub epoch: u64,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lease {
    pub epoch: u64,
    pub valid_for_ms: u64,
    pub renew_after_ms: u64,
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
        assert_eq!(serde_json::to_value(typed).unwrap(), before);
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
        round_trip::<RequestVisit>(fixture!("request_visit"));
    }
}
