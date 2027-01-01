//! Standing on the windows of other apps. The mascots never move those, and only look where they are while it matters: when
//! someone is let go, stands on one, or could do something with them.

use super::*;
use crate::ledge::{Desk, Flight, Ledge};

/// From when someone is let go until the system has told where that is.
const LET_GO: Duration = Duration::from_millis(90);
/// How often to look whether a window is still there, and while it moves.
const LOOKS: Duration = Duration::from_millis(120);
const FOLLOWS: Duration = Duration::from_millis(16);
/// How long a window that has just moved is likely to go on.
const GOES_ON: Duration = Duration::from_millis(600);
/// From when it has fallen until it goes home.
const GETS_UP: Duration = Duration::from_secs(4);
/// After so many falls in a day, one has had enough of leaping up.
const FALLS: usize = 3;
const DAY: Duration = Duration::from_secs(16 * 60 * 60);

#[derive(Default)]
pub(super) struct Climb {
    perch: Option<Perch>,
    air: Option<Air>,
    /// When to look for something below someone that is let go, and whether it comes down in any case.
    drops: Option<(Instant, bool)>,
    /// When to go home after a fall.
    returns: Option<Instant>,
    fell: Vec<Instant>,
    /// On its way home from the window that it has come out of. Its home may be on top of another one.
    pub comes_home: bool,
}

struct Perch {
    ledge: Ledge,
    looks_at: Instant,
    moved: Option<Instant>,
    /// It has come by itself.
    is_visit: bool,
}

struct Air {
    flight: Flight,
    /// What is there to stand on.
    ledge: Option<Ledge>,
    /// The person has put it there, so that is its home now.
    is_home: bool,
    is_fall: bool,
}

impl Climb {
    /// They may have been left on a window the last time.
    pub fn settling() -> Self {
        Self { drops: Some((Instant::now(), false)), ..Self::default() }
    }

    /// They are in the air, and fall.
    pub fn coming_down() -> Self {
        Self { drops: Some((Instant::now(), true)), ..Self::default() }
    }

    pub fn is_flying(&self) -> bool {
        self.air.is_some() || self.drops.is_some()
    }

    pub fn is_in_the_air(&self) -> bool {
        self.air.is_some()
    }

    pub fn is_up(&self) -> bool {
        self.perch.is_some()
    }

    pub fn stands_on(&self) -> Option<Ledge> {
        self.perch.as_ref().map(|perch| perch.ledge)
    }

    pub fn is_wary(&self, now: Instant) -> bool {
        self.fell.iter().filter(|at| now.saturating_duration_since(**at) < DAY).count() >= FALLS
    }

    /// Soon looks for something to stand on at the place where it is.
    pub(super) fn settles(&mut self, now: Instant) {
        self.drops = Some((now + LET_GO, false));
    }

    /// Nobody sees them any more. Says whether they have to go home, because they had only come up by themselves.
    pub fn is_put_away(&mut self) -> bool {
        let air = self.air.take();
        let perch = self.perch.take();
        let is_visit = perch.as_ref().is_some_and(|perch| perch.is_visit)
            || air.as_ref().is_some_and(|air| !air.is_home)
            || self.returns.take().is_some();
        if perch.is_some() || air.is_some() {
            // The window may be gone when they come back.
            self.drops = Some((Instant::now(), !is_visit));
        }
        is_visit
    }
}

impl Stage {
    /// Where the mascots stand, from the left of the window.
    pub(super) fn feet(&self) -> Vec<f64> {
        let mut places: Vec<_> = self.scene.actors.iter().map(|actor| box_of(actor.place)).collect();
        places.sort_by(|a, b| a.0.total_cmp(&b.0));
        places.into_iter().map(|(left, right)| (left + right) / 2.0).collect()
    }

    pub(super) fn on_desk<T>(&self, look: impl FnOnce(Desk) -> T) -> T {
        let (ledges, areas, feet) = (self.window.others(), self.window.areas(), self.feet());
        look(Desk {
            ledges: &ledges,
            areas: &areas,
            units: self.window.units(),
            size: self.painter.size.get(),
            feet: &feet,
        })
    }

    /// From where to where they may go up there, and nothing when they are not on a window.
    pub(super) fn span(&self) -> Option<(f64, f64)> {
        let perch = self.climb.perch.as_ref()?;
        let feet = self.feet();
        Some(
            Desk { ledges: &[], areas: &[], units: self.window.units(), size: self.painter.size.get(), feet: &feet }
                .span(&perch.ledge),
        )
    }

    /// Whether they are where the person has put them, or have only gone there.
    pub(super) fn is_visiting(&self) -> bool {
        self.climb.perch.as_ref().is_some_and(|perch| perch.is_visit)
    }

    /// Climbs, stands and falls. Says when to look again.
    pub(super) fn climb(&mut self) -> Option<Duration> {
        let now = Instant::now();
        let was_let_go = self.artist.was_let_go();
        if self.artist.is_held() {
            self.climb = Climb { fell: std::mem::take(&mut self.climb.fell), ..Climb::default() };
            self.play.is_over();
            self.artist.shows(None);
            return None;
        }
        if self.cushion.is_some() || self.scene.actors.is_empty() {
            // The place of the window is the one of the guest then.
            (self.climb.perch, self.climb.drops, self.climb.returns) = (None, None, None);
        } else if was_let_go {
            self.climb.settles(now);
        }
        if let Some((_, falls)) = self.climb.drops.take_if(|(at, _)| now >= *at) {
            self.drop(falls, now);
        }
        if self.climb.air.is_some() {
            return Some(self.fly(now));
        }
        self.stand(now);
        // One that has fallen sits there for a moment, and then goes home.
        let gets_up = self.climb.returns.take_if(|at| now >= *at).is_some();
        let plays = if self.climb.returns.is_none() || gets_up { self.play(now) } else { None };
        if self.climb.air.is_some() {
            return Some(FOLLOWS);
        }
        let perch = self.climb.perch.as_ref().map(|perch| perch.looks_at.saturating_duration_since(now));
        let drops = self.climb.drops.map(|(at, _)| at.saturating_duration_since(now));
        let returns = self.climb.returns.map(|at| at.saturating_duration_since(now));
        [perch, drops, returns, plays].into_iter().flatten().min()
    }

    /// Where they are, or are about to be.
    pub(super) fn spot(&self) -> (f64, f64) {
        self.way.as_ref().filter(|way| Instant::now() < way.until).map_or(self.place, |way| way.to)
    }

    fn drop(&mut self, falls: bool, now: Instant) {
        let at = self.spot();
        let (ledge, y) = self.on_desk(|desk| match desk.catches(at) {
            Some(ledge) => (Some(ledge), Some(desk.y_on(&ledge))),
            None if falls => {
                let (ledge, y) = desk.below(at);
                (ledge, Some(y))
            }
            None => (None, None),
        });
        let Some(y) = y else { return };
        let flight = Flight::fall(at, y, self.window.units(), now);
        // One that has come out of its house goes home from there.
        self.climb.air = Some(Air { flight, ledge, is_home: !self.play.is_out, is_fall: false });
        self.artist.is_in_the_air(false, None);
    }

    fn fly(&mut self, now: Instant) -> Duration {
        let Some(air) = &self.climb.air else { return FOLLOWS };
        let (at, is_over) = (air.flight.at(now), air.flight.is_over(now));
        if air.flight.has_begun(now) {
            self.move_to(at);
        }
        if is_over && let Some(air) = self.climb.air.take() {
            self.artist.lands(air.flight.lands_with(self.window.units()), air.is_fall);
            if air.is_home {
                self.home = at;
                // Which is to be kept like any other place.
                self.moved = self.moved.map(|_| now);
            }
            self.climb.perch =
                air.ledge.map(|ledge| Perch { ledge, looks_at: now, moved: None, is_visit: !air.is_home });
            if air.is_fall && !air.is_home && self.climb.perch.is_none() {
                self.climb.returns = Some(now + GETS_UP);
            }
        }
        FOLLOWS
    }

    /// Goes along with the window below, or loses it.
    fn stand(&mut self, now: Instant) {
        let Some(perch) = &self.climb.perch else { return };
        if now < perch.looks_at {
            return;
        }
        let (before, spot) = (perch.ledge, self.spot());
        let found = self.on_desk(|desk| {
            let ledge = *desk.ledges.iter().find(|ledge| ledge.id == before.id)?;
            let went = (ledge.frame.x - before.frame.x, ledge.frame.y - before.frame.y);
            let to = (spot.0 + went.0, spot.1 + went.1);
            desk.holds(&ledge, to.0).then_some((ledge, went, to))
        });
        let Some((ledge, went, to)) = found else {
            self.fall(now);
            return;
        };
        let has_moved = went != (0.0, 0.0);
        let Some(perch) = &mut self.climb.perch else { return };
        perch.ledge = ledge;
        if has_moved {
            perch.moved = Some(now);
        }
        let goes_on = perch.moved.is_some_and(|at| now < at + GOES_ON);
        perch.looks_at = now + if goes_on { FOLLOWS } else { LOOKS };
        if has_moved {
            if !perch.is_visit {
                self.home = (self.home.0 + went.0, self.home.1 + went.1);
            }
            let units = self.window.units();
            self.artist.rides((went.0 / units, went.1 / units));
            self.move_to(to);
        }
    }

    /// There is nothing below them any more.
    fn fall(&mut self, now: Instant) {
        let Some(perch) = self.climb.perch.take() else { return };
        let at = self.spot();
        let (ledge, y) = self.on_desk(|desk| desk.below(at));
        let flight = Flight::fall(at, y, self.window.units(), now);
        self.climb.fell.retain(|at| now.saturating_duration_since(*at) < DAY);
        self.climb.fell.push(now);
        self.climb.air = Some(Air { flight, ledge, is_home: !perch.is_visit, is_fall: true });
        self.play.stops();
        self.artist.shows(None);
        self.artist.is_in_the_air(true, None);
    }

    /// Whether one could still stand on a window as it was seen before.
    pub(super) fn is_still_there(&self, ledge: &Ledge, x: f64) -> bool {
        self.on_desk(|desk| desk.ledges.contains(ledge) && desk.holds(ledge, x))
    }

    pub(super) fn leap(&mut self, to: (f64, f64), ledge: Option<Ledge>, now: Instant) {
        let flight = Flight::leap(self.spot(), to, self.window.units(), now);
        self.climb.perch = None;
        self.artist.is_in_the_air(false, Some(flight.goes_right()));
        self.climb.air = Some(Air { flight, ledge, is_home: false, is_fall: false });
    }
}
