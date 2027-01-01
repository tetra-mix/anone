//! What goes from one PC to the other during a visit. Nothing else does: no memories, no goals, no reasons and no moods.

use crate::policy::Released;
use serde::{Deserialize, Serialize};
use std::fmt;
use uuid::Uuid;

pub const VERSION: u32 = 1;
/// In bytes, for one message.
pub const LONGEST: usize = 2_048;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Envelope {
    pub version: u32,
    pub visit: Uuid,
    /// Of the visit, as the server has numbered it.
    pub epoch: u64,
    /// From 1, and one more each time.
    pub seq: u64,
    pub id: Uuid,
    pub message: Message,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// The first one each way. `nonce` is the one that the server gave both of them for this visit.
    Hello {
        nonce: Uuid,
    },
    Ready,
    /// The body is at the other PC, which says whose turn it is. The head has a moment to answer.
    Turn {
        reply_to: Option<Uuid>,
    },
    /// From a mascot, to the mascot and the person there.
    Say {
        words: Words,
        reply_to: Option<Uuid>,
    },
    /// It would rather not say anything.
    Pass,
    /// It was said, and how to read on. Until then nobody counts it as told.
    Shown {
        say: Uuid,
    },
    /// From the person that the mascot is visiting. Their app has told them where this goes.
    Person {
        text: Heard,
    },
    /// What has become of the body.
    Body {
        deed: BodyDeed,
    },
    /// To a guest: it may take one of these home.
    Present {
        #[serde(default)]
        things: Vec<String>,
    },
    /// What it has taken, which is one of [`crate::THINGS`]. It says nothing when it does not take any.
    Took {
        thing: String,
    },
    Leave {
        why: Why,
    },
    /// From a newer app. This one leaves it alone.
    #[serde(other)]
    Unknown,
}

/// Words of a mascot. To send some, they have to be [`Released`].
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Words(String);

/// Words of a person. They are never written down where they arrive.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Heard(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BodyDeed {
    Played,
    Petted,
    Quarrelled,
    MadeUp,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    HadEnough,
    Called,
    SentHome,
    Closing,
}

impl From<Released> for Words {
    fn from(released: Released) -> Self {
        Self(released.into_text())
    }
}

impl Words {
    pub fn text(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Words {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Words({})", self.0.chars().count())
    }
}

impl fmt::Debug for Heard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Heard({})", self.0.chars().count())
    }
}
