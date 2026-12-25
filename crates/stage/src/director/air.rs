//! Falling, leaping, and standing on something that moves. Where that is, only the stage knows.

use super::*;

/// How long it takes a fall for what it is with wide eyes, before it panics.
const STARTLED: Duration = ms(260);
/// How long it still feels what has just moved below it.
const RIDES: Duration = ms(160);
/// Above this it is flurried by that.
const FLURRIED: f64 = 0.4;
/// From when it has come down until it looks whether someone has seen that, and catches its breath.
const GETS_UP: Duration = ms(700);
const BREATHES: Duration = ms(1500);
/// Out of 100 walks.
const LEAPS: f32 = 35.0;
/// How long it waits for an answer to whether there is something to leap on.
const ASKS: Duration = ms(1500);

#[derive(Clone, Copy, PartialEq)]
enum Flies {
    Falls,
    /// And which way.
    Leaps(Option<bool>),
    /// Someone has let it go right above something.
    Drops,
}

#[derive(Default)]
pub(super) struct Air {
    flies: Option<(Flies, Instant)>,
    wants_up: bool,
    pub is_let_go: bool,
    /// How far that has moved which it stands on, since the picture before.
    went: (f64, f64),
    rides_until: Option<Instant>,
}

impl Air {
    pub fn is_up(&self) -> bool {
        self.flies.is_some()
    }

    pub fn went(&mut self) -> (f64, f64) {
        std::mem::take(&mut self.went)
    }

    pub fn face(&self) -> Option<(f32, f32)> {
        match self.flies?.0 {
            Flies::Falls => Some((0.0, 6.0)),
            Flies::Leaps(Some(right)) => Some((if right { AHEAD } else { -AHEAD }, -6.0)),
            Flies::Leaps(None) => Some((0.0, -10.0)),
            Flies::Drops => None,
        }
    }

    pub fn pose(&self, now: Instant, flurry: f64) -> Pose {
        let rides = self.rides_until.is_some_and(|until| now < until);
        let (surprise, worry) = match self.flies {
            Some((Flies::Falls, since)) if now < since + STARTLED => (1.0, 0.0),
            Some((Flies::Falls, _)) => (0.0, 1.0),
            _ if flurry > FLURRIED => (0.0, flurry),
            _ => (0.0, 0.0),
        };
        Pose { rides, surprise, worry, ..Pose::default() }
    }

    pub fn sign(&self, now: Instant, flurry: f64) -> Option<Sign> {
        match self.flies {
            Some((Flies::Falls, since)) => Some(if now < since + STARTLED { Sign::Alert } else { Sign::Sweat }),
            _ => (flurry > FLURRIED).then_some(Sign::Sweat),
        }
    }
}

impl Director {
    /// Whether it asks for something to leap on, instead of going for a walk.
    pub(super) fn looks_up(&mut self, now: Instant) -> bool {
        let is_down = self.ground.is_some_and(|ground| ground.ends.0.is_finite());
        if !is_down || self.guest.is_some() || self.hushed || self.unseen || self.still || self.hiding.out > 0.0 {
            return false;
        }
        let Some(own) = &mut self.own else { return false };
        self.air.wants_up = own.dice.up_to(100.0) < LEAPS;
        if self.air.wants_up {
            self.busy_until = Some(now + ASKS);
        }
        self.air.wants_up
    }

    pub fn wants_up(&mut self, now: Instant) -> bool {
        // By now it has forgotten.
        std::mem::take(&mut self.air.wants_up) && self.busy_until.is_some_and(|until| now < until)
    }

    pub fn stays_down(&mut self, now: Instant) {
        self.busy_until = None;
        self.trip = self.plan(now);
        self.trips += usize::from(self.trip.is_some());
    }

    pub fn is_held(&self) -> bool {
        self.held.is_some()
    }

    pub fn was_let_go(&mut self) -> bool {
        std::mem::take(&mut self.air.is_let_go)
    }

    /// Whether everyone is only by themselves.
    pub fn is_idle(&self) -> bool {
        self.heeded.is_none() && self.line.is_none() && self.held.is_none() && !self.is_moving()
    }

    pub fn takes_off(&mut self, falls: bool, leaps: Option<Option<bool>>, now: Instant) {
        let flies = match leaps {
            Some(right) => Flies::Leaps(right),
            None if falls => Flies::Falls,
            None => Flies::Drops,
        };
        self.trip = None;
        self.sets_off = None;
        self.errand = None;
        self.beats.clear();
        self.air = Air { flies: Some((flies, now)), ..Air::default() };
        for place in BOTH {
            let Some(member) = self.seat(place) else { continue };
            if flies != Flies::Drops {
                (member.petted, member.nods, member.sign) = (None, None, None);
                member.glances.clear();
            }
            if matches!(flies, Flies::Leaps(_)) {
                member.body.crouches();
            }
        }
        self.busy_until = None;
    }

    pub fn lands(&mut self, speed: f64, was_fall: bool, now: Instant) {
        self.air = Air::default();
        self.last_beat = Some(now);
        for place in BOTH {
            let Some(member) = self.seat(place) else { continue };
            member.body.lands(speed);
            if was_fall {
                self.sign(place, Sign::Sweat, now, BREATHES);
                self.glance(place, Toward::Person, now + GETS_UP, GLIMPSE);
                if !self.still {
                    self.beat(now + BREATHES, place, "SquishAndStretch");
                }
            }
        }
    }

    pub fn rides(&mut self, went: (f64, f64), now: Instant) {
        self.trip = None;
        self.sets_off = None;
        self.air.went.0 += went.0;
        self.air.went.1 += went.1;
        self.air.rides_until = Some(now + RIDES);
        self.last_beat = Some(now);
    }
}

#[cfg(test)]
mod tests {
    use super::{super::tests::Play, *};
    use Place::Own;

    #[test]
    fn it_leaps_up_now_and_then_and_never_at_work() {
        let (mut asks, mut works) = (0, 0);
        for mascot in 1..30 {
            for hushed in [false, true] {
                let mut play = Play::alone(mascot);
                play.frame = ms(100);
                play.director.hushed = hushed;
                for _ in 0..36_000 {
                    play.step();
                    if play.director.wants_up(play.now()) {
                        *(if hushed { &mut works } else { &mut asks }) += 1;
                        play.director.stays_down(play.now());
                        assert!(play.director.trip.is_some(), "it walks instead");
                    }
                }
            }
        }
        assert!(asks > 29 && works == 0, "{asks} and {works} in an hour each");
    }

    #[test]
    fn a_fall_is_a_fright() {
        let mut play = Play::alone(1);
        play.step();
        play.director.takes_off(true, None, play.now());
        play.goes_on(150);
        assert_eq!(play.director.marks(play.now())[0].sign, Sign::Alert);
        play.goes_on(400);
        assert_eq!(play.director.marks(play.now())[0].sign, Sign::Sweat);
        assert!(play.director.body(Own).worry() > 0.5);
        play.director.lands(1500.0, true, play.now());
        play.frame = ms(20);
        let mut flattest = 1.0;
        for _ in 0..15 {
            play.step();
            flattest = play.director.body(Own).stretch().min(flattest);
        }
        assert!(flattest < 0.85, "{flattest}");
        assert!(play.goes_on(3000).contains(&(Own, "SquishAndStretch")));
        assert_eq!((play.yaw(Own), play.director.shift(Own, play.now()).1), (0.0, 0.0));
    }

    #[test]
    fn it_sways_on_a_window_that_moves() {
        let mut play = Play::alone(1);
        play.frame = ms(20);
        play.step();
        for _ in 0..30 {
            play.director.rides((20.0, 0.0), play.now());
            play.step();
        }
        assert!(play.director.body(Own).roll() > 5.0 && play.director.shift(Own, play.now()).1 == 0.0);
        assert_eq!(play.director.marks(play.now())[0].sign, Sign::Sweat);
        play.goes_on(5000);
        assert!(play.director.body(Own).roll().abs() < 1.0);
    }
}
