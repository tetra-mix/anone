//! What Wayland does not tell an app, but the desktop does when it is asked in its own way: where the windows of other apps
//! are, and where the panels are. Only places go from there to here, not what windows are called or show.

use super::{gnome, kwin, session, session::Kind, sway};
use crate::{Frame, ledge::Ledge};
use serde::Deserialize;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Clone, Debug, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Desk {
    /// The windows of other apps, the front one first.
    pub windows: Vec<Seen>,
    /// The windows of this app.
    pub own: Vec<Own>,
    /// What is free of panels on each screen, the main one first.
    pub areas: Vec<At>,
}

/// From the left, from the top, width and height.
pub type At = [f64; 4];

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Seen {
    pub id: u64,
    pub at: At,
    /// It fills the screen, as a film or slides do.
    #[serde(default)]
    pub full: bool,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct Own {
    pub title: String,
    pub at: At,
}

pub fn frame([x, y, width, height]: At) -> Frame {
    Frame { x, y, width, height }
}

/// From the desktops that tell by themselves.
fn told() -> MutexGuard<'static, Desk> {
    static TOLD: Mutex<Desk> = Mutex::new(Desk { windows: Vec::new(), own: Vec::new(), areas: Vec::new() });
    TOLD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Understands what a desktop has told.
pub fn tell(text: &str) {
    match serde_json::from_str(text) {
        Ok(desk) => *told() = desk,
        Err(error) => eprintln!("the desktop told something else: {error}"),
    }
}

pub fn forget() {
    *told() = Desk::default();
}

fn with<T>(look: impl FnOnce(&Desk) -> T) -> T {
    match session::kind() {
        Kind::Layers if sway::is_there() => look(&sway::look()),
        kind => {
            match kind {
                // They tell the thread of GTK.
                _ if !gtk::is_initialized_main_thread() => {}
                Kind::Layers => kwin::start(),
                Kind::Shell => gnome::start(),
                Kind::X11 | Kind::Bare => {}
            }
            look(&told())
        }
    }
}

pub fn others() -> Vec<Ledge> {
    with(|desk| desk.windows.iter().map(|seen| Ledge { id: seen.id, frame: frame(seen.at) }).collect())
}

/// Empty where the desktop does not tell.
pub fn areas() -> Vec<Frame> {
    with(|desk| desk.areas.iter().copied().map(frame).collect())
}

/// Whether the front window at a point fills the screen.
pub fn is_filled(at: (f64, f64)) -> bool {
    with(|desk| desk.windows.iter().find(|seen| frame(seen.at).has(at)).is_some_and(|seen| seen.full))
}

/// Where a window of this app is that the person puts where they like.
pub fn own(title: &str) -> Option<Frame> {
    with(|desk| desk.own.iter().find(|own| own.title == title).map(|own| frame(own.at)))
}
