//! How a mascot puts what it has to say. What that is has been decided before, and a set phrase for it is always there. A small model
//! on this PC may find nicer words, which count only if they pass every check. The design is in `docs/design/v2/04-voice.md`.
//!
//! The model runs in a process of its own, so that it can fall over without taking the mascots along, and so that the memory comes
//! back when nobody talks. The app starts itself again with `--voice` and the file, and calls [`serve`] in there.

mod chat;
mod check;
mod helper;
#[cfg(feature = "llama")]
mod llama;
#[cfg(any(feature = "llama", test))]
mod pieces;
#[cfg(feature = "llama")]
mod reader;
mod reply;
mod samples;
mod say;
mod serve;
mod shelf;
mod tone;
mod wire;

pub use chat::{Hello, Open, Question, open};
pub use check::Fault;
pub use helper::{Helper, Line, Rank, Timing};
pub use reply::{Answer, Before, Grounds, MOST_BEFORE, listen, reply};
pub use say::{Say, Scene, Spoken, Ways, rehearse, say, set_phrase};
pub use serve::{Engine, serve_with};
#[cfg(feature = "llama")]
pub use serve::{serve, serve_reader};
pub use shelf::{FetchError, OFFERS, Offer, PICTURES, READER, Shelf};
pub use tone::Manner;
pub use wire::Ask;

/// What the app is started with to be the process of the model. The file of the model comes after it.
pub const FLAG: &str = "--voice";

/// The same for the model that finds what a text means, see [`anone_mind::meaning`].
pub const READER_FLAG: &str = "--reader";
