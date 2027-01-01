//! What a system has to offer for looking at windows. It only says how things are. Whether that will do is decided in `job.rs`, in
//! one place for all systems.

use crate::{picture::Picture, tree::Node};
use std::{fmt, time::Duration};

#[derive(Clone, PartialEq, Eq, Hash)]
pub struct App {
    /// The bundle identifier on macOS, the name of the program file on Windows.
    pub id: String,
    /// What people call it.
    pub name: String,
}

/// In the pixels of the system, as for the ledges of the stage.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl Frame {
    /// What both have in common, if it is anything.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code, reason = "elsewhere the system says what can be seen"))]
    pub(crate) fn within(&self, other: &Self) -> Option<Self> {
        let (x, y) = (self.x.max(other.x), self.y.max(other.y));
        let width = (self.x + self.width).min(other.x + other.width) - x;
        let height = (self.y + self.height).min(other.y + other.height) - y;
        (width > 0.0 && height > 0.0).then_some(Self { x, y, width, height })
    }
}

/// A window from the outside. Its title is as private as what is in it, so it is not here.
#[derive(Clone, PartialEq)]
pub struct WindowRef {
    pub id: u64,
    pub process: u32,
    /// When that process began, in whatever the system counts. Systems use the other two numbers again.
    pub started: u64,
    pub app: App,
    pub frame: Frame,
}

impl WindowRef {
    pub(crate) fn is_same(&self, other: &Self) -> bool {
        (self.id, self.process, self.started, &self.app.id) == (other.id, other.process, other.started, &other.app.id)
    }
}

/// Logs get this, and they are not to say what someone uses.
impl fmt::Debug for WindowRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("WindowRef")
    }
}

/// How things are at this moment. None is for what the system does not say, and then nothing is looked at.
#[derive(Clone, Default)]
pub struct Now {
    /// The window at the very front, leaving out those of anone and of the system itself, such as the menu bar. None when it is not
    /// sure that the person is at this one.
    pub front: Option<WindowRef>,
    pub is_locked: Option<bool>,
    /// The person is in a field for a password.
    pub types_secret: Option<bool>,
}

/// That a moment ago everything was fine for reading one thing from one window. Only this crate makes these, and each is used up by
/// reading.
pub struct Clear {
    window: WindowRef,
}

impl Clear {
    pub(crate) fn new(window: WindowRef) -> Self {
        Self { window }
    }

    pub fn window(&self) -> &WindowRef {
        &self.window
    }
}

pub trait Eyes: Send {
    /// The windows that are open, the front one first and without those of anone. It reads no titles. One whose app the system does
    /// not tell is there too, with an app without a name, because it may lie over the others.
    fn windows(&mut self) -> Vec<WindowRef>;

    /// For right before something is read. For every second there is [`windows`](Self::windows), which asks no other app.
    fn now(&mut self) -> Now;

    /// None when the system does not tell.
    fn title(&mut self, clear: Clear) -> Result<Option<String>, Refusal>;

    /// What is in the window, as it is there for screen readers. Nothing is read before someone asks the node for it.
    fn content(&mut self, clear: Clear) -> Result<Box<dyn Node>, Refusal>;

    /// Some apps only begin to get that ready when they are asked for it the first time. This is how long they get for it.
    fn wait(&mut self) {
        std::thread::sleep(Duration::from_millis(700));
    }

    /// What can be seen of this window, and of no other. It goes nowhere but into memory. `Unreadable` if the system does not let it.
    fn picture(&mut self, clear: Clear) -> Result<Picture, Refusal>;
}

/// Why it did not look, or why nothing came of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("the person has stopped it")]
    Stopped,
    #[error("the person does not allow it, or not any more")]
    NotAllowed,
    #[error("this app is never looked at")]
    Never,
    #[error("the window is not at the front any more, or it is another one")]
    Changed,
    #[error("the screen is locked, or nobody knows")]
    Locked,
    #[error("a password is being typed, or nobody knows")]
    Secret,
    #[error("it is a private window, or nobody knows")]
    PrivateWindow,
    #[error("someone is visiting")]
    Guest,
    #[error("it is looking already")]
    Busy,
    #[error("the system does not let it read")]
    Unreadable,
}
