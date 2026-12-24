use crate::types::Pin;
use serde::Serialize;
use uuid::Uuid;

/// Where scenes are shown.
pub trait Stage: Send + 'static {
    /// Shows exactly this. What was there before and is not in `scene` is gone when it returns.
    fn show(&mut self, scene: &Scene);
}

/// All that is on the desktop at one moment.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Scene {
    /// At most two, one in each place.
    pub actors: Vec<Actor>,
    /// What stays at home while the mascot is out.
    pub cushion: Option<Cushion>,
    pub notice: Option<Notice>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Own,
    Guest,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Actor {
    pub mascot_id: Uuid,
    pub place: Place,
    pub name: String,
    /// Whose mascot it is, for a guest.
    pub owner_name: Option<String>,
    pub pin: Option<Pin>,
    pub thinking: bool,
    pub cue: Option<Cue>,
}

/// A motion to play once. The same `id` again is the same cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Cue {
    pub id: u64,
    pub motion: Motion,
}

/// Named like the motions of Ambit.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Motion {
    Peek,
    SlowNod,
}

impl Motion {
    pub fn name(self) -> &'static str {
        match self {
            Self::Peek => "Peek",
            Self::SlowNod => "SlowNod",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cushion {
    pub host_name: String,
    /// Unix milliseconds. None while the mascot is on its way.
    pub until: Option<i64>,
}

/// Someone wants something from the person at the PC.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", tag = "kind")]
pub enum Notice {
    /// A friend's mascot would like to come.
    #[serde(rename_all = "camelCase")]
    WantsToCome { owner_name: String, mascot_name: String },
    /// A friend would like to have the own mascot over.
    #[serde(rename_all = "camelCase")]
    Invited { host_name: String },
}
