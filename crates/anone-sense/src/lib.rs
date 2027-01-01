//! How a mascot takes a look at what the person is doing: only in the apps that they allow, only after it has shown that it is about
//! to, and only once. All that is left of it is one [`Event`](anone_mind::Event). The design is in `docs/design/v2/05-perception.md`.
//!
//! An [`Observer`] keeps the order of things and never waits. It hands out a [`Job`], which reads, and which belongs on a thread of
//! its own. What was read does not leave the job, except to a [`Reader`], which only says what it is about, and neither does the one
//! picture that a [`Judge`] may get to see.

mod apps;
mod clip;
mod extract;
mod eyes;
pub mod fake;
mod job;
mod observer;
mod permits;
mod picture;
pub mod system;
mod topics;
pub mod tree;

pub use apps::can_be_allowed;
pub use clip::Clip;
pub use eyes::{App, Clear, Eyes, Frame, Now, Refusal, WindowRef};
pub use job::{Answer, Job, Wits};
pub use observer::{CUE, Found, Observer, Stage};
pub use permits::{Permits, Target};
pub use picture::{Judge, Picture};
pub use topics::{About, Reader, Topics};
