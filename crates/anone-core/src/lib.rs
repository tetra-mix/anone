//! The part of anone that runs on a person's PC and knows nothing of windows: what the server said, which mascots may be
//! shown right now, and what is therefore on the desktop.

mod alone;
mod api;
mod clock;
mod core;
mod engine;
mod line;
mod notifier;
mod scene;
pub mod types;

pub use anone_peer::Key;
pub use api::{Api, Error};
pub use core::{Meeting, View};
pub use engine::{Engine, Heard};
pub use scene::{Actor, Cue, Cushion, Entrance, Place, Says, Scene, Stage};
