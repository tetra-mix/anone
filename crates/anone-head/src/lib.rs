//! The head of the mascot that lives on this PC. `anone-mind` has the rules for what it remembers and may tell, `anone-voice` the
//! words, and `anone-core` the line to the other PC. Here they are put to work, still without a screen.

mod head;
mod talk;
mod tastes;
mod visit;

pub use head::{Head, Home, Looked, Pace, Voice};
pub use talk::{feeling_of, for_owner};
pub use tastes::things_in;
