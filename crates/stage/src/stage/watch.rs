//! Looking at a window that the person allows: the mascot goes there, and then the glass that it takes and the light around the window say so. What is
//! in the window is not read here, and nobody may read it before [`Stage::shows_look`] says that the signs are there.

use super::*;
use crate::{glow::Glow, marks::Sign, theme::Theme};

/// It may not get there. Then it says so from where it is.
const GOES: Duration = Duration::from_secs(15);
/// How often to look where the window is.
const FOLLOWS: Duration = Duration::from_millis(50);
/// It should have its glass by then. If that cannot be drawn, there is a sign instead.
#[cfg(feature = "ambit")]
const TAKES_GLASS: Duration = Duration::from_millis(900);
/// What it says meanwhile.
const ASKS: &str = "見ていい？ いやなら、つついてね";

/// A window that the own mascot is to look at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// What the system calls it.
    pub window: u64,
    /// Where it was when this began.
    pub frame: Frame,
}

pub(super) struct Watch {
    look: Look,
    since: Instant,
    /// The signs, once it is there.
    signs: Option<Signs>,
    /// There is no light to be had. Then it does not look, and whoever wished for it gives up after a while.
    is_dark: bool,
}

struct Signs {
    since: Instant,
    glow: Glow,
    at: Frame,
}

impl Watch {
    fn is_there(&self) -> bool {
        self.signs.is_some()
    }
}

impl Stage {
    /// The window that it visibly looks at now.
    pub fn shows_look(&self) -> Option<u64> {
        let has_sign = self.painted.as_ref().is_some_and(|p| p.marks.iter().any(|mark| mark.sign == Sign::Lens));
        let has_lens = has_sign || self.has_glass();
        self.watch.as_ref().filter(|watch| self.shown && has_lens && watch.is_there()).map(|watch| watch.look.window)
    }

    /// Takes up what is wished for, or gives it up. Says when to call again.
    pub(super) fn watch(&mut self, look: Option<Look>, now: Instant) -> Option<Duration> {
        if self.watch.as_ref().map(|watch| watch.look.window) != look.map(|look| look.window) {
            self.end_watch();
            if let Some(look) = look {
                self.watch = Some(Watch { look, since: now, signs: None, is_dark: false });
                self.sets_out(look, now);
            }
        }
        let watch = self.watch.as_ref()?;
        let Some(frame) = self.frame_of(watch.look) else {
            // It is gone, and so are the signs. Whoever wished for it finds that out as well.
            if let Some(watch) = &mut self.watch {
                watch.signs = None;
            }
            #[cfg(feature = "ambit")]
            self.artist.looks_at_window(None);
            return Some(FOLLOWS);
        };
        if !watch.is_there() && !watch.is_dark && (now >= watch.since + GOES || !self.is_on_its_way()) {
            let signs = glow(frame).map(|glow| Signs { since: now, glow, at: frame });
            if let Some(watch) = &mut self.watch {
                watch.is_dark = signs.is_none();
                watch.signs = signs;
            }
        }
        #[cfg(feature = "ambit")]
        {
            let is_there = self.watch.as_ref().is_some_and(Watch::is_there);
            let at = self.window.frame().x + self.window.units() * self.feet().last().unwrap_or(&0.0);
            let side = if frame.x + frame.width / 2.0 < at { -1.0 } else { 1.0 };
            self.artist.looks_at_window(is_there.then_some(side));
        }
        if let Some(signs) = self.watch.as_mut().and_then(|watch| watch.signs.as_mut())
            && signs.at != frame
        {
            signs.glow.place(frame);
            signs.at = frame;
        }
        Some(FOLLOWS)
    }

    pub(super) fn end_watch(&mut self) {
        if self.watch.take().is_some() {
            #[cfg(feature = "ambit")]
            {
                self.play.stops();
                self.artist.shows(None);
                self.artist.looks_at_window(None);
            }
        }
    }

    #[cfg(feature = "ambit")]
    fn has_glass(&self) -> bool {
        self.artist.has_glass()
    }

    #[cfg(not(feature = "ambit"))]
    fn has_glass(&self) -> bool {
        false
    }

    /// Whether a sign has to stand in for the glass.
    #[cfg(feature = "ambit")]
    pub(super) fn needs_sign(&self) -> bool {
        let is_late = |signs: &Signs| signs.since.elapsed() >= TAKES_GLASS;
        !self.has_glass()
            && (self.artist.has_given_up()
                || self.watch.as_ref().and_then(|watch| watch.signs.as_ref()).is_some_and(is_late))
    }

    /// The simple drawings have no glass.
    #[cfg(not(feature = "ambit"))]
    pub(super) fn needs_sign(&self) -> bool {
        true
    }

    /// The sign of a lens, and what it says.
    pub(super) fn signs_of_look(&self) -> Option<(Mark, Words)> {
        let signs = self.watch.as_ref()?.signs.as_ref()?;
        let place = anone_core::Place::Own;
        let mark = Mark { place, sign: Sign::Lens, frame: Sign::Lens.frame(signs.since.elapsed()), shift: (0, 0) };
        let bubble = self.painter.bubbles(ASKS).swap_remove(0);
        Some((mark, Words { place, bubble, to_person: true }))
    }

    #[cfg(feature = "ambit")]
    fn frame_of(&self, look: Look) -> Option<Frame> {
        self.window.others().into_iter().find(|ledge| ledge.id == look.window).map(|ledge| ledge.frame)
    }

    #[cfg(not(feature = "ambit"))]
    fn frame_of(&self, look: Look) -> Option<Frame> {
        Some(look.frame)
    }

    #[cfg(feature = "ambit")]
    fn sets_out(&mut self, look: Look, now: Instant) {
        if self.artist.may_play() && !self.climb.is_flying() {
            self.goes_to(look.window, now);
        }
    }

    /// The simple drawings do not walk.
    #[cfg(not(feature = "ambit"))]
    fn sets_out(&mut self, _: Look, _: Instant) {}

    #[cfg(feature = "ambit")]
    fn is_on_its_way(&self) -> bool {
        self.climb.is_flying() || self.play.is_moving()
    }

    #[cfg(not(feature = "ambit"))]
    fn is_on_its_way(&self) -> bool {
        false
    }
}

/// None if the system does not let it, and then it must not look.
fn glow(frame: Frame) -> Option<Glow> {
    let glow = Glow::new(Theme::light()).inspect_err(|error| eprintln!("there is no light: {error}")).ok()?;
    glow.place(frame);
    Some(glow)
}
