//! What goes between the app and the process of the model: one line of JSON each.

use anone_mind::model::ModelError;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize)]
pub struct Ask {
    /// Later ones are higher.
    pub id: u64,
    pub prompt: String,
    pub tokens: usize,
    pub within_ms: u64,
    pub grammar: Option<String>,
    pub seed: u32,
    pub temperature: f32,
    /// If there are any, it only says how well each would go on from the prompt, as a list of numbers in JSON.
    #[serde(default)]
    pub weighs: Vec<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ToModel {
    Ask(Ask),
    /// Nobody waits any more for this one, nor for any before it.
    Stop(u64),
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FromModel {
    /// It has read its file.
    Ready,
    Done {
        id: u64,
        text: String,
    },
    Not {
        id: u64,
        why: Why,
    },
}

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    Late,
    Stopped,
    Failed,
}

impl From<Why> for ModelError {
    fn from(why: Why) -> Self {
        match why {
            Why::Late => Self::Late,
            Why::Stopped => Self::Stopped,
            Why::Failed => Self::Failed,
        }
    }
}
