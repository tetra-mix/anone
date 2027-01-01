//! What the mascots want, and what becomes of it when there are two. It hears that something happens and says what someone
//! begins. How that looks is up to the stage, and so is every word: nothing that anyone said gets in here.
//!
//! The same mascot, the same events and the same times always give the same decisions.

mod hands;
mod mind;
mod room;
mod traits;

pub use hands::Hands;
pub use mind::{Activity, Dice, Drives, Feeling, Mind, Thing, Touch, Without};
pub use room::{Act, Around, Game, Heard, MISSED, Room, Subject, Topic};
pub use traits::{Temper, Traits};
