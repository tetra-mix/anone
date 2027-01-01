//! The head of a mascot: what has happened to it, what it makes of that, and what it would like to do next. Its body, which walks
//! and nods, is `anone-behavior`. The design is in `docs/design/v2`.
//!
//! Times are in Unix milliseconds and come from outside, as does chance. So the same days can be lived again in a moment.

mod event;
mod goal;
pub mod model;
mod plan;
mod policy;
mod recall;
pub mod sight;
mod store;
pub mod wire;
mod words;

pub use event::{Event, EventId, Feeling, Kind, Source, Who};
pub use goal::{Candidate, Goal, GoalKind, MOST_GOALS, Peer, Situation, candidates, choose, is_possible};
pub use plan::{Command, End, Plan, Report, Step};
pub use policy::{Atom, Draft, Epoch, HOLD_MS, Listener, Refusal, Released, Share, Together};
pub use recall::{Cue, Method, recall};
pub use store::{Entry, Error, Note, Store};
pub use words::{adds_nothing, is_sensitive, keeps_secret, one_line};
