//! The upper edges of other windows, which the mascots can stand on, and the way there. All that is known of a window is where
//! it is and what is in front of it.

use crate::{Frame, SIZE, overlay::HEAD_TOP};
use std::time::{Duration, Instant};

/// The feet of a mascot, from the top of its window in logical pixels, and how much room its head needs above them.
pub const FEET: f64 = 231.0;
const TALL: f64 = FEET - HEAD_TOP;
/// How far from the end of an edge someone can still stand.
const SAFE: f64 = 22.0;
/// An edge this far below the feet is where someone who is let go lands, and one that they already reach over.
const DROPS: f64 = 110.0;
const REACHES_OVER: f64 = 45.0;
/// How far one can leap, to the side and up, and from where on that is worth it.
/// Most windows begin near the top of the screen.
const LEAPS: (f64, f64) = (420.0, 1000.0);
const WORTH_IT: f64 = 70.0;

/// In logical pixels and seconds.
const GRAVITY: f64 = 2400.0;
/// How far above the higher end a leap goes.
const ABOVE: f64 = 46.0;
/// From when one gets ready until it leaps.
const CROUCHES: Duration = Duration::from_millis(260);

/// Another window on the desktop.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ledge {
    /// Only tells it apart from others, for as long as it is there.
    pub id: u64,
    pub frame: Frame,
}

/// All that there is to stand on.
pub struct Desk<'a> {
    /// The front one first.
    pub ledges: &'a [Ledge],
    /// What is free on each screen.
    pub areas: &'a [Frame],
    /// How much of a [`Frame`] a logical pixel is.
    pub units: f64,
    /// How large the mascots are. They can leap as high whatever that is, as windows are no lower for small ones.
    pub size: f64,
    /// Where each mascot stands, from the left of its window in logical pixels.
    pub feet: &'a [f64],
}

impl Desk<'_> {
    /// Whether all of them can stand on a ledge when their window is at `x`.
    pub fn holds(&self, ledge: &Ledge, x: f64) -> bool {
        let Frame { x: left, y: top, width, .. } = ledge.frame;
        let safe = SAFE * self.units;
        self.feet.iter().all(|foot| {
            let foot = x + foot * self.units;
            let is_covered = self.ledges.iter().take_while(|front| front.id != ledge.id).any(|front| {
                let front = front.frame;
                (front.x..front.x + front.width).contains(&foot) && (front.y..front.y + front.height).contains(&top)
            });
            // The head has to be on the screen too.
            let has_room = self.areas.iter().any(|area| {
                (area.x..area.x + area.width).contains(&foot)
                    && (area.y + TALL * self.units..area.y + area.height).contains(&top)
            });
            (left + safe..=left + width - safe).contains(&foot) && !is_covered && has_room
        })
    }

    /// Where the window of someone who stands on a ledge is, from the top.
    pub fn y_on(&self, ledge: &Ledge) -> f64 {
        ledge.frame.y - FEET * self.units
    }

    /// Where someone lands who is let go at a place, if there is something close below.
    pub fn catches(&self, (x, y): (f64, f64)) -> Option<Ledge> {
        let feet = y + FEET * self.units;
        self.ledges
            .iter()
            .filter(|ledge| self.holds(ledge, x))
            .filter(|ledge| (-REACHES_OVER * self.units..DROPS * self.units).contains(&(ledge.frame.y - feet)))
            .min_by(|a, b| (a.frame.y - feet).abs().total_cmp(&(b.frame.y - feet).abs()))
            .copied()
    }

    /// Where someone comes down who has nothing below them any more: on another ledge, or at the bottom of the screen.
    pub fn below(&self, (x, y): (f64, f64)) -> (Option<Ledge>, f64) {
        let feet = y + FEET * self.units;
        let next = self
            .ledges
            .iter()
            .filter(|ledge| ledge.frame.y > feet + self.units && self.holds(ledge, x))
            .min_by(|a, b| a.frame.y.total_cmp(&b.frame.y));
        if let Some(ledge) = next {
            return (Some(*ledge), self.y_on(ledge));
        }
        let foot = x + self.feet.first().unwrap_or(&0.0) * self.units;
        let area = self.areas.iter().find(|area| {
            (area.x..area.x + area.width).contains(&foot) && (area.y..area.y + area.height).contains(&feet)
        });
        (None, area.map_or(y, |area| (area.y + area.height - SIZE.1 * self.units).max(y)))
    }

    /// Where someone could leap up to, and where on it: as near as it goes.
    pub fn invites(&self, at: (f64, f64)) -> Option<(Ledge, f64)> {
        self.invites_to(at, |_| true)
    }

    /// The same, but only to some of them.
    pub fn invites_to(&self, (x, y): (f64, f64), which: impl Fn(&Ledge) -> bool) -> Option<(Ledge, f64)> {
        let units = self.units;
        let (first, last) = (self.feet.first()?, self.feet.last()?);
        let mut ways: Vec<_> = self
            .ledges
            .iter()
            .filter(|ledge| which(ledge))
            .filter(|ledge| ((y - self.y_on(ledge)) / units).max(0.0) <= LEAPS.1 / self.size)
            .filter(|ledge| (y - self.y_on(ledge)) / units >= WORTH_IT)
            .filter_map(|ledge| {
                // Not at the very end of it.
                let inside = 2.0 * SAFE * units;
                let from = ledge.frame.x + inside - first * units;
                let to = ledge.frame.x + ledge.frame.width - inside - last * units;
                (from <= to).then(|| (*ledge, x.clamp(from, to)))
            })
            .filter(|(ledge, to)| (to - x).abs() / units <= LEAPS.0 && self.holds(ledge, *to))
            .collect();
        ways.sort_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()));
        ways.first().copied()
    }

    /// Another window that one can leap to from the one it stands on: up, down or across, as near as it goes.
    pub fn reaches(&self, (x, y): (f64, f64), from: &Ledge) -> Option<(Ledge, f64)> {
        let units = self.units;
        let ways = self.ledges.iter().filter(|ledge| ledge.id != from.id).filter_map(|ledge| {
            let up = (y - self.y_on(ledge)) / units;
            let (left, right) = self.span(ledge);
            let (left, right) = (left + SAFE * units, right - SAFE * units);
            let to = (left <= right).then(|| x.clamp(left, right))?;
            let is_near = (up.abs() <= LEAPS.1 / self.size) && (to - x).abs() / units <= LEAPS.0;
            (is_near && self.holds(ledge, to)).then_some((*ledge, to))
        });
        ways.min_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()))
    }

    /// From where to where the window may go so that everyone stays on a ledge.
    pub fn span(&self, ledge: &Ledge) -> (f64, f64) {
        let safe = SAFE * self.units;
        let first = self.feet.first().unwrap_or(&0.0) * self.units;
        let last = self.feet.last().unwrap_or(&0.0) * self.units;
        let from = ledge.frame.x + safe - first;
        (from, (ledge.frame.x + ledge.frame.width - safe - last).max(from))
    }
}

/// A way through the air.
#[derive(Clone, Copy, Debug)]
pub struct Flight {
    from: (f64, f64),
    to: (f64, f64),
    /// Downwards, when it begins.
    speed: f64,
    gravity: f64,
    since: Instant,
    takes: f64,
}

impl Flight {
    /// Straight down, or up a little onto what someone reaches over.
    pub fn fall(from: (f64, f64), to_y: f64, units: f64, now: Instant) -> Self {
        let way = to_y - from.1;
        if way <= 0.0 {
            return Self { from, to: (from.0, to_y), speed: way / 0.12, gravity: 0.0, since: now, takes: 0.12 };
        }
        let gravity = GRAVITY * units;
        Self { from, to: (from.0, to_y), speed: 0.0, gravity, since: now, takes: (2.0 * way / gravity).sqrt() }
    }

    pub fn leap(from: (f64, f64), to: (f64, f64), units: f64, now: Instant) -> Self {
        let gravity = GRAVITY * units;
        let top = from.1.min(to.1) - ABOVE * units;
        let (up, down) = ((2.0 * (from.1 - top) / gravity).sqrt(), (2.0 * (to.1 - top) / gravity).sqrt());
        Self { from, to, speed: -gravity * up, gravity, since: now + CROUCHES, takes: up + down }
    }

    pub fn at(&self, now: Instant) -> (f64, f64) {
        if self.is_over(now) {
            return self.to;
        }
        let time = now.saturating_duration_since(self.since).as_secs_f64();
        let part = time / self.takes;
        (
            self.from.0 + (self.to.0 - self.from.0) * part,
            self.from.1 + self.speed * time + 0.5 * self.gravity * time * time,
        )
    }

    pub fn has_begun(&self, now: Instant) -> bool {
        now >= self.since
    }

    pub fn is_over(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.since).as_secs_f64() >= self.takes
    }

    /// How fast it is at the end, in logical pixels in a second.
    pub fn lands_with(&self, units: f64) -> f64 {
        (self.speed + self.gravity * self.takes).max(0.0) / units
    }

    pub fn goes_right(&self) -> Option<bool> {
        let way = self.to.0 - self.from.0;
        (way.abs() >= 1.0).then_some(way > 0.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Frame = Frame { x: 0.0, y: 0.0, width: 1600.0, height: 900.0 };

    fn ledge(id: u64, x: f64, y: f64, width: f64, height: f64) -> Ledge {
        Ledge { id, frame: Frame { x, y, width, height } }
    }

    fn desk<'a>(ledges: &'a [Ledge], units: f64) -> Desk<'a> {
        Desk { ledges, areas: std::slice::from_ref(&SCREEN), units, size: 1.0, feet: &[247.0] }
    }

    #[test]
    fn it_lands_on_what_is_close_below_and_in_front() {
        let ledges = [ledge(1, 300.0, 300.0, 200.0, 200.0), ledge(2, 200.0, 400.0, 800.0, 300.0)];
        let desk = desk(&ledges, 1.0);
        let lands = |foot: f64, feet: f64| desk.catches((foot - 247.0, feet - FEET)).map(|ledge| ledge.id);
        assert_eq!(lands(400.0, 250.0), Some(1));
        assert_eq!(lands(400.0, 330.0), Some(1), "it already reaches over it");
        assert_eq!(lands(400.0, 380.0), None, "the other one is behind it there");
        assert_eq!(lands(700.0, 380.0), Some(2));
        assert_eq!(lands(700.0, 200.0), None, "too far down");
        assert_eq!(lands(205.0, 380.0), None, "nobody can stand on the very end");
        // A window that fills the screen leaves no room for the head.
        let full = [ledge(1, 0.0, 0.0, 1600.0, 900.0)];
        assert_eq!(super::tests::desk(&full, 1.0).catches((300.0, 10.0 - FEET)), None);
    }

    #[test]
    fn whoever_loses_the_ground_falls_on_the_next_one_or_all_the_way() {
        let ledges = [ledge(1, 300.0, 300.0, 200.0, 100.0), ledge(2, 200.0, 600.0, 800.0, 200.0)];
        let desk = desk(&ledges[1..], 1.0);
        let at = |foot: f64| (foot - 247.0, 300.0 - FEET);
        assert_eq!(desk.below(at(400.0)), (Some(ledges[1]), 600.0 - FEET));
        assert_eq!(desk.below(at(1200.0)), (None, 900.0 - SIZE.1));
    }

    #[test]
    fn it_leaps_as_near_as_it_can() {
        let ledges = [ledge(1, 300.0, 500.0, 400.0, 300.0), ledge(2, 1000.0, 100.0, 400.0, 300.0)];
        let desk = desk(&ledges, 1.0);
        let floor = 900.0 - SIZE.1;
        let (to, x) = desk.invites((900.0 - 247.0, floor)).unwrap();
        assert_eq!((to.id, x + 247.0), (1, 700.0 - 2.0 * SAFE));
        assert!(desk.holds(&to, x));
        assert_eq!(desk.invites((1300.0, floor)), None, "too far, and too high");
        assert_eq!(desk.span(&to), (300.0 + SAFE - 247.0, 700.0 - SAFE - 247.0));
    }

    #[test]
    fn a_small_one_leaps_as_high_as_a_large_one() {
        let ledges = [ledge(1, 300.0, 200.0, 1000.0, 300.0)];
        for size in [0.6, 1.0, 1.6] {
            let desk = Desk { size, ..desk(&ledges, size) };
            let floor = 900.0 - SIZE.1 * size;
            let (to, x) = desk.invites((800.0 - 247.0 * size, floor)).unwrap();
            assert!(desk.holds(&to, x));
            assert_eq!(desk.y_on(&to) + FEET * size, 200.0);
        }
    }

    #[test]
    fn a_flight_ends_where_it_should_on_every_scale() {
        let now = Instant::now();
        for units in [1.0, 1.5, 2.0] {
            let fall = Flight::fall((10.0, 0.0), 600.0 * units, units, now);
            let leap = Flight::leap((0.0, 600.0 * units), (200.0 * units, 200.0 * units), units, now);
            assert!(!leap.has_begun(now) && leap.at(now) == (0.0, 600.0 * units), "it crouches first");
            for flight in [fall, leap] {
                let mut last = flight.at(now);
                let mut millis = 0;
                while !flight.is_over(now + Duration::from_millis(millis)) {
                    millis += 5;
                    let next = flight.at(now + Duration::from_millis(millis));
                    assert!((next.1 - last.1).abs() < 12.0 * units, "without a jump: {last:?} {next:?}");
                    last = next;
                }
                assert_eq!(last, flight.to);
                assert!((300..1500).contains(&millis), "{millis}");
            }
            assert!((fall.lands_with(units) - (2.0 * GRAVITY * 600.0f64).sqrt()).abs() < 1.0);
        }
    }
}
