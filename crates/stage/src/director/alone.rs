//! What a mascot does for itself, so that it is alive also when nothing happens.

use super::*;
use crate::antics::{self, Look};
use anone_behavior::Traits;
use anone_core::types::Pastime;

/// From one small turn of the eyes to the next.
const GAZES: (f32, f32) = (10.0, 30.0);

/// How one that sits down to rest falls asleep, after a yawn: until when, how far its lids are closed, how low its head hangs, and which way
/// it looks. In the middle it starts up.
const NODS: [(u64, f64, f32, f32); 6] = [
    (1500, 0.0, -4.0, 0.0),
    (3600, 0.95, 13.0, 0.0),
    (4300, 0.0, -5.0, 0.0),
    (5200, 0.0, 0.0, 18.0),
    (6000, 0.1, 0.0, -14.0),
    (7600, 0.6, 6.0, 0.0),
];
const STARTS_UP: std::ops::Range<Duration> = ms(3600)..ms(4300);
/// Out of 100 times.
const NODS_OFF: f32 = 60.0;
const HUMS: f32 = 25.0;
const THINKS: f32 = 45.0;
const WONDERS: f32 = 30.0;
const BUMPS: f32 = 80.0;

/// What it does now and then for no reason, and what of that is small enough while the person is at work. In seconds.
const QUIRKS: [&str; 9] = [
    "EyesClosed",
    "Squint",
    "OneEyeAtATime",
    "PulseTwoTicksAndAHold",
    "Shimmy",
    "BusyAugerWalk",
    "TraceATriangle",
    "LowSweep",
    "BlossieLookAround",
];
const SMALL: usize = 4;
const QUIRKS_AFTER: (f32, f32) = (40.0, 100.0);

/// How far a mascot goes behind the edge of the screen, how far it still does when the pointer comes for it, and how long.
const HIDES: f64 = 62.0;
const PEEKS: f64 = 22.0;
const HIDES_FOR: (f32, f32) = (40.0, 90.0);
/// In minutes: until the first time, and from one to the next.
const HIDES_FIRST: (f32, f32) = (20.0, 60.0);
const HIDES_AGAIN: (f32, f32) = (90.0, 200.0);
/// This near to the edge is at the edge, in logical pixels.
const AT_EDGE: f64 = 2.0;

/// How the eyes wander off from where a mascot looks, in degrees.
#[derive(Default)]
pub(super) struct Gaze {
    pub at: (f32, f32),
    next: Option<Instant>,
    /// So many steps are left of the way of a fly.
    follows: u32,
}

/// Behind the edge of the screen.
#[derive(Default)]
pub(super) struct Hiding {
    until: Option<Instant>,
    next: Option<Instant>,
    /// Logical pixels to the right.
    pub out: f64,
}

/// What it does with the desktop, of which only the stage knows.
#[derive(Default)]
pub(super) struct Playing {
    pub is_on: bool,
    /// It walks although the pointer is near: that is why.
    pub flees: bool,
    pub show: Option<Show>,
    /// Where it could go if no pointer was near.
    pub ground: Option<Ground>,
    times: u64,
}

fn between(dice: &mut Dice, (from, to): (f32, f32)) -> f32 {
    from + dice.up_to(to - from)
}

impl Director {
    pub(super) fn pass_time(&mut self, now: Instant) {
        for place in Place::BOTH {
            let is_free = self.regards(place).is_none();
            let Some(member) = self.seat(place) else { continue };
            member.nods.take_if(|from| !is_free || now >= *from + ms(NODS[NODS.len() - 1].0));
            let (gaze, dice) = (&mut member.gaze, &mut member.dice);
            let pause = |dice: &mut Dice| Duration::from_secs_f32(between(dice, GAZES));
            let next = *gaze.next.get_or_insert_with(|| now + pause(dice));
            if now < next {
                continue;
            }
            if gaze.follows == 0 && dice.up_to(10.0) < 3.0 {
                gaze.follows = 4 + dice.up_to(4.0) as u32;
            }
            if gaze.follows > 0 {
                gaze.follows -= 1;
                let near = |dice: &mut Dice, at: f32, far: f32, most: f32| {
                    (at + between(dice, (-far, far))).clamp(-most, most)
                };
                gaze.at = (near(dice, gaze.at.0, 14.0, 20.0), near(dice, gaze.at.1, 7.0, 9.0));
                gaze.next = Some(now + Duration::from_secs_f32(between(dice, (0.3, 0.7))));
            } else {
                gaze.at = (between(dice, (-13.0, 13.0)), between(dice, (-5.0, 5.0)));
                gaze.next = Some(now + pause(dice));
            }
        }
        for place in Place::BOTH {
            self.has_quirks(place, now);
        }
        self.hide(now);
    }

    fn has_quirks(&mut self, place: Place, now: Instant) {
        let is_idle = self.is_free(place)
            && !self.still
            && !self.playing.is_on
            && !self.near
            && self.regards(place).is_none()
            && self.looks_through(place).is_none()
            && self.own_thing(place).is_none()
            && self.line.is_none()
            && self.hiding.until.is_none()
            && self
                .room
                .mind(place)
                .is_some_and(|mind| matches!(mind.activity(), Activity::Watch | Activity::Daydream));
        let Some(member) = self.seat(place) else { return };
        let next = *member
            .quirk_at
            .get_or_insert_with(|| now + Duration::from_secs_f32(between(&mut member.whims, QUIRKS_AFTER)));
        if now < next || !is_idle || member.eyed.until.is_some() {
            return;
        }
        member.quirk_at = None;
        let motion = self.one_of(place, if self.hushed { &QUIRKS[..SMALL] } else { &QUIRKS });
        self.beat(now, place, motion);
    }

    /// What it shows when it begins something.
    pub(super) fn turns_to(&mut self, place: Place, activity: Activity, now: Instant) {
        if self.unseen || self.playing.is_on {
            return;
        }
        let Some(member) = self.seat(place) else { return };
        let has_slept = member.nods.is_none() && member.body.lids() > 0.5;
        let chance = member.dice.up_to(100.0);
        if has_slept && activity != Activity::Rest {
            return self.wakes_up(place, now);
        }
        match activity {
            Activity::Rest if chance < NODS_OFF => member.nods = Some(now),
            Activity::Daydream if chance < HUMS => self.sign(place, Sign::Note, now + ms(1200), ms(4400)),
            Activity::Daydream if chance < HUMS + THINKS => self.thinks(place, now),
            Activity::Watch if chance < WONDERS => self.sign(place, Sign::Question, now + TURNS, ms(1800)),
            _ => {}
        }
    }

    /// Whether nobody wants anything of the own mascot, nor of its guest.
    pub fn may_play(&self) -> bool {
        let is_up = |member: &Member| !member.asleep;
        self.own.as_ref().is_some_and(is_up)
            && self.guest.as_ref().is_none_or(is_up)
            && !self.room.is_cross()
            && self.heeded.is_none()
            && self.held.is_none()
            && !self.is_read
            && !self.still
            && self.roams.pause().is_some()
            && self.walkers().iter().all(|place| self.room.mind(*place).is_some_and(|mind| !mind.is_offended()))
    }

    pub fn taken_with(&self) -> &[Pastime] {
        self.room.mind(Place::Own).map_or(&[], |mind| mind.taken_with())
    }

    pub fn has_fun(&mut self, what: Pastime) {
        for place in self.walkers() {
            self.room.has_fun(*place, what);
        }
    }

    /// Whether they talk or play. What they do on the desktop goes on after that.
    pub fn is_engrossed(&self) -> bool {
        self.line.is_some() || self.round.is_some() || Place::BOTH.into_iter().any(|place| self.room.is_engaged(place))
    }

    /// Whether it is awake too, and has nothing else to do.
    pub fn wants_to_play(&self) -> bool {
        self.may_play()
            && !self.is_engrossed()
            && !self.is_moving()
            && !self.goes_home
            && self.hiding.out == 0.0
            && self.walkers().iter().all(|place| {
                self.member(*place).is_some_and(|member| member.petted.is_none())
                    && self.room.mind(*place).is_some_and(|mind| mind.activity() != Activity::Rest)
            })
    }

    pub fn roams(&self) -> Roams {
        self.roams
    }

    pub fn is_seen(&self) -> bool {
        !self.unseen
    }

    /// What the own mascot is like, and chance for one time. It is not the same after each start.
    pub fn temper(&mut self) -> Option<(Traits, Dice)> {
        let own = self.own.as_ref()?.mascot;
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        self.playing.times += 1;
        Some((self.room.mind(Place::Own)?.traits, Dice::new(own, clock ^ (self.playing.times << 40))))
    }

    pub fn plays(&mut self, plays: bool, flees: bool) {
        (self.playing.is_on, self.playing.flees) = (plays, flees);
    }

    pub fn shows(&mut self, show: Option<Show>, now: Instant) {
        if std::mem::replace(&mut self.playing.show, show) == show {
            return;
        }
        self.last_beat = Some(now);
        if show.is_some() {
            for member in [&mut self.own, &mut self.guest].into_iter().flatten() {
                (member.nods, member.sign) = (None, None);
            }
        }
    }

    /// Whether it sets off to there. It does not run from a hand that reaches for it, except when that is the point.
    pub fn walks_to(&mut self, x: f64, now: Instant) -> bool {
        let ground = if self.near && !self.playing.flees { None } else { self.playing.ground };
        self.trip = ground.and_then(|ground| Trip::to(x, ground, self.walkers(), now));
        self.trip.is_some()
    }

    pub fn walks(&self) -> bool {
        self.trip.is_some()
    }

    /// What someone shows of what they do on the desktop. Two who talk up there look at each other.
    pub(super) fn show_of(&self, place: Place) -> Option<Show> {
        self.playing.show.filter(|_| self.guest.is_none() || self.regards(place).is_none())
    }

    fn looks(&self, look: Look, place: Place) -> (f32, f32) {
        match look {
            Look::Person => (0.0, 0.0),
            Look::Down => (0.0, 14.0),
            Look::Up => (0.0, -14.0),
            Look::Left => (-WATCH, 0.0),
            Look::Right => (WATCH, 0.0),
            Look::Other => (TALK * inward(place), 0.0),
            Look::Pointer => {
                self.pointer.map_or((0.0, 0.0), |(x, y)| antics::toward(touch::head(place), (x, y), FARTHEST))
            }
        }
    }

    /// Where it is while it nods off.
    fn nodding(&self, place: Place) -> Option<(u64, f64, f32, f32)> {
        let time = self.advanced?.checked_duration_since(self.member(place)?.nods?)?;
        NODS.into_iter().find(|(until, ..)| time < ms(*until))
    }

    pub(super) fn is_nodding(&self, place: Place) -> bool {
        self.nodding(place).is_some()
    }

    pub(super) fn face_alone(&self, place: Place) -> Option<(f32, f32)> {
        if let Some(show) = self.show_of(place) {
            return Some(self.looks(show.look, place));
        }
        if let Some((_, _, down, side)) = self.nodding(place).filter(|_| self.regards(place).is_none()) {
            return Some((side, down));
        }
        let hides = place == Place::Own && self.hiding.until.is_some() && self.regards(place).is_none();
        hides.then_some((-24.0, 0.0))
    }

    pub(super) fn pose_alone(&self, place: Place, now: Instant) -> Pose {
        let mut pose = Pose::default();
        if let Some((until, lids, ..)) = self.nodding(place) {
            pose.lids = lids;
            pose.face = Some(if until == NODS[0].0 { Face::Yawn } else { Face::Drowsy });
            let since = self.member(place).and_then(|member| member.nods).unwrap_or(now);
            pose.surprise = if STARTS_UP.contains(&(now - since)) { 0.7 } else { 0.0 };
        }
        if place == Place::Own && self.hiding.until.is_some() {
            pose.lean = -12.0;
        }
        if let Some(show) = self.show_of(place) {
            let Show { lean, lids, worry, face, stretch, shivers, munch, .. } = show;
            pose = Pose { lean, lids, worry, face, stretch, shivers, munch, ..Pose::default() };
        }
        pose
    }

    pub(super) fn sign_alone(&self, place: Place, now: Instant) -> Option<Sign> {
        if let Some(show) = self.show_of(place) {
            return show.sign;
        }
        let since = self.member(place)?.nods?;
        STARTS_UP.contains(&now.saturating_duration_since(since)).then_some(Sign::Alert)
    }

    /// It has come so far that it runs into the edge of the screen.
    pub(super) fn arrive(&mut self, right: bool, x: f64, now: Instant) {
        // The guest is at the left of the window, and the own one at its right.
        let place = if right { Place::Own } else { Place::Guest };
        let at_edge = self.ground.is_some_and(|ground| {
            let end = if right { ground.ends.1 } else { ground.ends.0 };
            (x - end).abs() <= AT_EDGE
        });
        if !at_edge || self.still {
            return;
        }
        // Half of the time it stops just in time.
        if self.seat(place).as_mut().is_some_and(|member| member.whims.up_to(2.0) < 1.0) {
            return self.beat(now, place, "BankAtTheEdge");
        }
        if self.unseen {
            return;
        }
        let Some(member) = self.seat(place).as_mut().filter(|member| !member.asleep) else { return };
        if member.dice.up_to(100.0) >= BUMPS {
            return;
        }
        member.body.bumps(right);
        self.sign(place, Sign::Alert, now, ms(700));
        // Has someone seen that?
        self.glance(place, Toward::Person, now + ms(900), ms(1800));
    }

    /// Goes behind the edge of the screen a few times in a day, and looks out.
    fn hide(&mut self, now: Instant) {
        let is_edge = self.ground.is_some_and(|ground| (ground.x - ground.ends.1).abs() <= AT_EDGE);
        let can = is_edge
            && self.guest.is_none()
            && !self.still
            && !self.playing.is_on
            && !self.unseen
            && self.roams.pause().is_some()
            && self.is_free(Place::Own)
            && self.line.is_none()
            && !self.is_nodding(Place::Own)
            && self.room.mind(Place::Own).is_some_and(|mind| mind.activity() != Activity::Rest);
        let is_known = self.regards(Place::Own).is_some();
        let is_near = self.near;
        let hiding = &mut self.hiding;
        if hiding.until.take_if(|until| now >= *until || !can && !is_near).is_some() {
            self.last_beat = Some(now);
        }
        if let Some(member) = &mut self.own {
            let minutes = |dice: &mut Dice, span| Duration::from_secs_f32(60.0 * between(dice, span));
            let next = *hiding.next.get_or_insert_with(|| now + minutes(&mut member.dice, HIDES_FIRST));
            if can && !is_known && now >= next {
                hiding.next = Some(now + minutes(&mut member.dice, HIDES_AGAIN));
                hiding.until = Some(now + Duration::from_secs_f32(between(&mut member.dice, HIDES_FOR)));
                self.last_beat = Some(now);
            }
        }
        let to = match hiding.until {
            Some(_) if is_near => PEEKS,
            Some(_) => HIDES,
            None => 0.0,
        };
        let part = (-self.passed.as_secs_f64() / 0.4).exp();
        hiding.out = to + (hiding.out - to) * part;
        if (hiding.out - to).abs() < 0.3 {
            hiding.out = to;
        } else {
            self.last_beat = Some(now);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{Play, find},
        *,
    };
    use Place::Own;

    #[test]
    fn its_eyes_wander() {
        let mut turns = 0;
        for mascot in 1..20 {
            let mut play = Play::alone(mascot);
            let mut last = (0.0, 0.0);
            for _ in 0..6000 {
                play.step();
                let gaze = play.director.member(Own).unwrap().gaze.at;
                let face = play.director.face(Own);
                assert!(face.0.abs() <= FARTHEST.0 && face.1.abs() <= FARTHEST.1, "{face:?}");
                turns += usize::from(std::mem::replace(&mut last, gaze) != gaze);
            }
        }
        assert!((20..80).contains(&(turns / 19)), "{turns} in 19 times five minutes");
    }

    #[test]
    fn some_nod_off_and_start_up_once() {
        let mut play = find(Play::alone, |play| play.director.is_nodding(Own));
        assert!(!play.director.dozes(Own));
        play.goes_on(3000);
        assert!(play.director.body(Own).lids() > 0.8 && play.director.face(Own).1 > 10.0, "its head hangs");
        play.goes_on(800);
        assert!(play.director.body(Own).lids() < 0.3 && play.director.face(Own).1 < 0.0, "it starts up");
        assert_eq!(play.director.marks(play.now())[0].sign, Sign::Alert);
        play.goes_on(8000);
        assert!(play.director.dozes(Own));
        assert_eq!(play.director.marks(play.now())[0].sign, Sign::Sleep);
    }

    #[test]
    fn it_hides_at_the_edge_of_the_screen_a_few_times_in_a_day() {
        for mascot in 1..6 {
            let mut play = Play::alone(mascot);
            play.frame = ms(200);
            let (mut times, mut is_out) = (0, false);
            for _ in 0..8 * 3600 * 5 {
                play.step();
                let hides = play.director.hiding.until.is_some();
                times += usize::from(hides && !is_out);
                is_out = hides;
                assert!(!hides || play.x == 1000.0);
            }
            assert!((1..=6).contains(&times), "{times}");
        }
        let mut play = find(Play::alone, |play| play.director.hiding.out == HIDES);
        assert!(play.director.face(Own).0 < 0.0, "it looks out");
        // It comes for the pointer, so that it can be touched.
        play.near = true;
        play.goes_on(3000);
        assert_eq!(play.director.hiding.out, PEEKS);
        play.near = false;
        play.heeds(Own);
        play.goes_on(3000);
        assert_eq!(play.director.hiding.out, 0.0);
    }

    #[test]
    fn it_runs_into_the_edge_of_the_screen() {
        find(Play::alone, |play| {
            play.x == 1000.0 && play.director.member(Own).is_some_and(|m| m.sign.is_some_and(|s| s.sign == Sign::Alert))
        });
    }

    #[test]
    fn it_does_something_small_for_no_reason_now_and_then() {
        let plays = |hushed: bool| {
            let mut all = std::collections::BTreeSet::new();
            for mascot in 1..12 {
                let mut play = Play::alone(mascot);
                play.step();
                play.director.set_hushed(hushed, play.now());
                all.extend(play.goes_on(20 * 60_000).into_iter().map(|(_, motion)| motion));
            }
            all
        };
        let (free, hushed) = (plays(false), plays(true));
        assert!(QUIRKS.iter().all(|motion| free.contains(motion)), "{free:?}");
        assert!(hushed.contains("OneEyeAtATime") && !hushed.contains("TraceATriangle"), "{hushed:?}");
    }
}
