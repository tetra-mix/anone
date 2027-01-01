//! The line between two PCs during a visit. The body of the mascot is at one of them, and its head at the other. What they may say
//! to each other is in `anone_mind::wire`, and the design in `docs/design/06-peer.md`.

mod frames;
mod keep;
mod link;
mod rtc;
mod session;
mod station;

pub use keep::{Ask, News, Over, keep};
pub use link::Link;
pub use rtc::{Dial, Ice, Ways, answer, offer};
pub use session::{ANSWER, Call, Cut, Got, LONGEST_PERSON, LONGEST_SAY, Session, Side, TURN, Tell, Untold};
pub use station::{Key, Net, Peer, Station};
