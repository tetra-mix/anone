use serde::{Deserialize, Serialize};

/// How much it talks with its person by itself. Its person chooses that, and can change it in the settings.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Chattiness {
    Chatty,
    #[default]
    Usual,
    Quiet,
}
