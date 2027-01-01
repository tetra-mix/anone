use serde::{Deserialize, Serialize};

/// How much it talks with its person by itself. That is part of what it is like, and its person chooses it only once.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chattiness {
    Chatty,
    #[default]
    Usual,
    Quiet,
}
