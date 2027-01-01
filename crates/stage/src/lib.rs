//! The mascots on the desktop: a transparent window above all others, with nothing of the web in it. Everything belongs to
//! the main thread.

#[cfg(any(test, feature = "ambit"))]
#[cfg_attr(not(feature = "ambit"), allow(dead_code))]
mod antics;
#[cfg(feature = "ambit")]
mod artist;
#[cfg_attr(not(feature = "ambit"), allow(dead_code))]
mod body;
#[cfg(feature = "ambit")]
mod call;
#[cfg(feature = "ambit")]
mod cast;
#[cfg(any(test, feature = "ambit"))]
#[cfg_attr(not(feature = "ambit"), allow(dead_code))]
mod director;
#[cfg(any(test, feature = "ambit"))]
#[cfg_attr(not(feature = "ambit"), allow(dead_code))]
mod gesture;
mod glow;
mod input;
#[cfg_attr(not(feature = "ambit"), allow(dead_code))]
mod ledge;
#[cfg_attr(not(feature = "ambit"), allow(dead_code))]
mod lines;
#[cfg_attr(not(feature = "ambit"), allow(dead_code))]
mod marks;
mod overlay;
#[cfg(feature = "ambit")]
mod shade;
mod size;
mod speech;
mod stage;
#[cfg(feature = "ambit")]
mod theater;
mod theme;
#[cfg_attr(not(feature = "ambit"), allow(dead_code))]
mod trip;
#[cfg_attr(target_os = "linux", path = "window/linux.rs")]
#[cfg_attr(target_os = "macos", path = "window/macos.rs")]
#[cfg_attr(target_os = "windows", path = "window/windows.rs")]
mod window;

pub use anone_behavior::{Heard, Without};
pub use input::{Event, Target};
pub use overlay::{Bubble, Words, box_of, drawing};
pub use size::Size;
pub use stage::{Heed, Look, Moment, Options, Stage, Wishes};
#[cfg(feature = "ambit")]
pub use theater::{Act, Picture, Theater};
pub use trip::Roams;
pub use window::Window;
#[cfg(target_os = "linux")]
pub use window::desktop;

/// What the mascots take up in logical pixels. The upper part is for what they say.
const SIZE: (f64, f64) = (330.0, 280.0);
/// The size of the window, which begins at the same corner. Below the mascots is room for what they say at the top of the
/// screen. Elsewhere nothing is there, and it may be off the screen.
const WINDOW: (f64, f64) = (SIZE.0, 342.0);

/// A place on the desktop, from the top left of the main screen. It counts as the system does: in physical pixels on
/// Windows, and in logical ones elsewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    pub(crate) fn has(&self, (x, y): (f64, f64)) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }

    pub fn contains(&self, other: &Frame) -> bool {
        other.x >= self.x
            && other.y >= self.y
            && other.x + other.width <= self.x + self.width
            && other.y + other.height <= self.y + self.height
    }
}
