use crate::types::{Look, Nature, Pin};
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
    /// None is the look that everyone starts with.
    pub look: Option<Look>,
    pub nature: Nature,
    /// Whose mascot it is, for a guest.
    pub owner_name: Option<String>,
    /// When a guest has to go home, in Unix milliseconds.
    pub leaves_at: Option<i64>,
    pub pin: Option<Pin>,
    pub thinking: bool,
    /// It has not been called by its name yet. Then it is not registered either.
    pub asleep: bool,
    pub says: Option<Says>,
    pub cue: Option<Cue>,
}

/// The latest answer to the person at this PC, if it came while the app ran.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Says {
    pub turn: Uuid,
    /// All of it so far. Empty until the first words come.
    pub text: String,
    pub done: bool,
    /// Unix milliseconds.
    pub at: i64,
}

/// How the mascot got here, to be shown once. The same `id` again is the same cue.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct Cue {
    pub id: u64,
    pub entrance: Entrance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Entrance {
    /// A guest that has not been here before, as far as anyone remembers.
    FirstVisit,
    VisitAgain,
    CameHome,
    /// It opens its eyes for the first time.
    Born,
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
