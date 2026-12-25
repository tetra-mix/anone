//! The part of anone that runs on a person's PC and knows nothing of windows: what the server said, which mascots may be
//! shown right now, and what is therefore on the desktop.

mod api;
mod clock;
mod core;
mod engine;
mod notifier;
mod scene;
pub mod types;

pub use api::{Api, Error};
pub use core::View;
pub use engine::Engine;
pub use scene::{Actor, Cue, Cushion, Entrance, Notice, Place, Says, Scene, Stage};
