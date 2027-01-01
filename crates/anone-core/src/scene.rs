use crate::types::{Bond, Called, Errand, Fondness, Look, Mood, Nature, Tale};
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
    /// What the own mascot has to tell, if it is here.
    pub tales: Vec<Tale>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Place {
    Own,
    Guest,
}

impl Place {
    pub const BOTH: [Self; 2] = [Self::Own, Self::Guest];

    /// That of the other mascot.
    pub fn other(self) -> Self {
        match self {
            Self::Own => Self::Guest,
            Self::Guest => Self::Own,
        }
    }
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
    /// How a guest gets along with the one who lives here.
    pub bond: Bond,
    /// How attached the own mascot is to the person.
    pub fondness: Fondness,
    /// It may tell others what it hears, and says so.
    pub loose: bool,
    pub thinking: bool,
    /// It has not been called by its name yet. Then it is not registered either.
    pub asleep: bool,
    pub says: Option<Says>,
    pub cue: Option<Cue>,
    /// How it felt when it got here. None when nobody knows.
    pub mood: Option<Mood>,
    /// What it would like to do now. Nobody at the PC is told.
    #[serde(skip)]
    pub errand: Option<Errand>,
}

/// The latest that it has said: an answer to the person at this PC, if it came while the app ran, or something to the other one.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Says {
    pub turn: Uuid,
    /// All of it so far. Empty until the first words come.
    pub text: String,
    pub done: bool,
    /// Unix milliseconds.
    pub at: i64,
    /// It is for the other mascot, and not for the person here.
    pub aside: bool,
}

/// How the mascot got here, or that it is about to go. To be shown once. The same `id` again is the same cue.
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
    /// It goes out in a moment.
    SetsOut,
    /// It opens its eyes for the first time.
    Born,
}

/// Only that it is out can be seen. Where it is, one has to ask.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cushion {
    pub host_name: String,
    /// What it has answered to being called.
    pub called: Option<Called>,
}
