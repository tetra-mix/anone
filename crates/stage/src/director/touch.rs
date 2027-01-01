//! What the hand and the pointer do to a mascot, for as long as it goes on.

use super::*;
use std::f64::consts::TAU;

/// How long it is taken by surprise when it is held, and the sign beside it is to be seen.
const STARTLED: Duration = ms(600);
/// From when it is held until one that likes it does.
const COMES_TO_LIKE: Duration = ms(2500);
/// How long it looks to each side while it is flurried, and while it enjoys the way.
const DARTS: u128 = 420;
const ENJOYS: u128 = 950;
/// Above this it is flurried, and otherwise it has calmed down.
const FLURRIED: f64 = 0.25;
/// From when it is let go until it looks at the person, and takes a breath.
const LANDS: Duration = ms(500);
const BREATHES: Duration = ms(1100);
const DIZZY: Duration = ms(2800);

/// From when it is stroked until it gets drowsy, and falls asleep.
const DROWSY: Duration = Duration::from_secs(12);
const LULLED: Duration = Duration::from_secs(25);
/// From when it is stroked until it shows how much it likes it.
const DELIGHTED: Duration = ms(1200);
/// Whoever has more of a liking for it than this asks for more.
const FOND: f32 = 62.0;
/// And than this smiles.
const GLAD: f32 = 42.0;

/// The middle of a head, in logical pixels of the window.
pub(super) fn head(place: Place) -> (f64, f64) {
    let (left, right) = box_of(place);
    ((left + right) / 2.0, HEAD)
}
/// How near the pointer comes to be noticed, and how far it goes to be new again.
const NEAR: f64 = 130.0;
const GONE: f64 = 240.0;
const OUT_OF_SIGHT: f64 = 340.0;
/// How often one that has not noticed it yet may still do so.
const STILL_THERE: Duration = Duration::from_secs(6);

/// Where the eyes are, below the middle of a head, and how near to them the pointer has to go round.
const EYES: f64 = 23.0;
const AROUND_EYES: (f64, f64) = (38.0, 22.0);
/// How far the pointer goes until it is clear which way, and a turn that is too sharp to tell left from right.
const GOES: f64 = 3.0;
const TURNS_BACK: f64 = 150.0;
/// So many degrees in a row are no stroke any more, and so many make it dizzy. In this time most of them are forgotten.
const WHIRLS: f64 = 400.0;
const MAKES_DIZZY: f64 = 900.0;
const FORGETS: f64 = 3.0;
/// How long one look all around takes while it is dizzy, in seconds.
const REELS: f64 = 0.9;

/// How the pointer goes round.
#[derive(Default)]
pub(super) struct Whirl {
    at: Option<(f64, f64)>,
    way: Option<f64>,
    /// In degrees, below 0 the other way round.
    turned: f64,
    /// Around what, about.
    middle: (f64, f64),
}

impl Whirl {
    /// Moves on to where the pointer is now.
    fn follow(&mut self, at: Option<(f64, f64)>, passed: f64) {
        let Some((x, y)) = at else { return *self = Self::default() };
        self.turned *= (-passed / FORGETS).exp();
        let part = 1.0 - (-passed / 0.5).exp();
        let Some((last_x, last_y)) = self.at else {
            (self.at, self.middle) = (at, (x, y));
            return;
        };
        self.middle = (self.middle.0 + (x - self.middle.0) * part, self.middle.1 + (y - self.middle.1) * part);
        let (right, down) = (x - last_x, y - last_y);
        if right.hypot(down) < GOES {
            return;
        }
        let way = down.atan2(right).to_degrees();
        if let Some(before) = self.way.replace(way) {
            let turn = (way - before + 540.0).rem_euclid(360.0) - 180.0;
            self.turned = if turn.abs() > TURNS_BACK { 0.0 } else { self.turned + turn };
        }
        self.at = at;
    }

    /// How far it has gone round the eyes of that one.
    fn around(&self, place: Place) -> f64 {
        let (x, y) = head(place);
        let is_there = (self.middle.0 - x).abs() <= AROUND_EYES.0 && (self.middle.1 - y - EYES).abs() <= AROUND_EYES.1;
        if is_there { self.turned.abs() } else { 0.0 }
    }
}

pub(super) struct Held {
    pub place: Place,
    since: Instant,
    manner: Manner,
    is_startled: bool,
}

pub(super) struct Petted {
    since: Instant,
    /// It sleeps now, and the hand may go on.
    is_asleep: bool,
}

/// What a mascot makes of the pointer.
#[derive(Default)]
pub(super) struct Eyed {
    is_near: bool,
    /// When it may notice that it is still there.
    again: Option<Instant>,
    pub(super) until: Option<Instant>,
}

impl Director {
    pub fn touch(&mut self, place: Place, touch: Touch, now: Instant) {
        if touch == Touch::Stroke && (self.whirl.around(place) >= WHIRLS || self.is_dizzy(place, now)) {
            return;
        }
        let was_offended = self.room.mind(place).is_some_and(|mind| mind.is_offended());
        let Some(Act::Feels(_, _, feeling)) = self.room.touch(place, touch) else { return };
        if touch == Touch::Grab {
            self.grab(place, now);
            return;
        }
        let petted = self.member(place).and_then(|member| member.petted.as_ref());
        if petted.is_some_and(|petted| petted.is_asleep) {
            return;
        }
        let is_first = petted.is_none();
        let reaction = match feeling {
            Feeling::Likes => Reaction::Enjoy,
            Feeling::Notices => Reaction::Notice,
            Feeling::Dislikes => Reaction::Dislike,
        };
        let is_disliked = feeling == Feeling::Dislikes;
        let freezes = !is_disliked && self.has(place, Habit::Freeze);
        let is_known = self.member(place).is_some_and(|m| m.glances.iter().any(|g| g.toward == Toward::Person));
        // It stiffens once, and not again at each stroke that follows.
        let from = if freezes && !is_known { now + FROZEN } else { now };
        // Once is enough to show it. After that it has its eyes closed, or its back turned.
        if (is_first || is_disliked) && !was_offended && !self.beats.iter().any(|(_, whose, _)| *whose == place) {
            self.react(from, place, reaction);
        }
        if let Some(member) = self.seat(place).as_mut().filter(|_| !is_disliked) {
            let known = member.glances.iter().find(|glance| glance.toward == Toward::Person).map(|g| g.from);
            let from = known.unwrap_or(from);
            member.glances = vec![Glance { toward: Toward::Person, from, until: now + GLANCES }];
        }
    }

    /// Everyone can be held, also those who do not like it: the person decides where they are.
    fn grab(&mut self, place: Place, now: Instant) {
        let Some(mind) = self.room.mind(place) else { return };
        self.held = Some(Held { place, since: now, manner: Manner::of(&mind.traits), is_startled: false });
        self.stop_moving();
        self.trip = None;
        self.air = Air::default();
        self.beats.retain(|(_, whose, _)| *whose != place);
        if let Some(member) = self.seat(place) {
            member.glances.clear();
            (member.petted, member.nods, member.sign) = (None, None, None);
            member.eyed = Eyed::default();
        }
        let witness = place.other();
        if self.is_free(witness) {
            self.glance(witness, Toward::Other, now + FOLLOWS, GLANCES);
        }
    }

    pub fn let_go(&mut self, now: Instant) {
        let Some(Held { place, is_startled, .. }) = self.held.take() else { return };
        self.air.is_let_go = true;
        let is_dizzy = self.member(place).is_some_and(|member| member.body.is_dizzy()) && !self.still;
        let lands = now + if is_dizzy { DIZZY } else { LANDS };
        if is_dizzy {
            self.sign(place, Sign::Dizzy, now, DIZZY);
        }
        self.glance(place, Toward::Person, lands, GLIMPSE);
        if is_startled && !self.still {
            self.react(lands + BREATHES - LANDS, place, Reaction::Relax);
        }
    }

    /// Where the window is, in logical pixels. Whoever is held goes along with it.
    pub fn set_window(&mut self, at: (f64, f64)) {
        let before = self.window.replace(at).unwrap_or(at);
        self.went = (at.0 - before.0, at.1 - before.1);
    }

    /// Where the pointer is in the window, also beside it, and whom it strokes. None when nobody knows.
    pub fn set_pointer(&mut self, at: Option<(f64, f64)>, strokes: Option<Place>) {
        (self.pointer, self.strokes) = (at, strokes);
    }

    /// Whether a mascot has nothing to do with anyone.
    pub(super) fn is_free(&self, place: Place) -> bool {
        self.room.mind(place).is_some_and(|mind| !mind.is_offended())
            && self.member(place).is_some_and(|member| !member.asleep && member.petted.is_none())
            && self.held.as_ref().is_none_or(|held| held.place != place)
            && self.heeded.is_none_or(|(heeded, _)| heeded != place)
            && !self.room.is_cross()
            && !self.room.is_engaged(place)
            && !self.is_moving()
    }

    pub(super) fn feel(&mut self, now: Instant) {
        if let Some(held) = self.held.as_mut().filter(|held| !held.is_startled && now >= held.since + held.manner.delay)
        {
            held.is_startled = true;
            let (place, panic) = (held.place, held.manner.panic);
            self.sign(place, Sign::Alert, now, STARTLED);
            if let Some(member) = self.seat(place) {
                member.body.is_grabbed(panic);
            }
        }
        self.whirl.follow(self.pointer, self.passed.as_secs_f64());
        for place in Place::BOTH {
            self.reel(place, now);
            self.enjoy(place, now);
            self.eye(place, now);
        }
    }

    pub(super) fn is_dizzy(&self, place: Place, now: Instant) -> bool {
        let sign = self.member(place).and_then(|member| member.sign);
        sign.is_some_and(|shown| shown.sign == Sign::Dizzy && now < shown.until)
    }

    /// Follows a pointer that goes round and round before its eyes, until it is dizzy.
    fn reel(&mut self, place: Place, now: Instant) {
        let turned = self.whirl.around(place);
        let sees = !self.still
            && self.held.is_none()
            && !self.is_moving()
            && !self.dozes(place)
            && self.looks_through(place).is_none();
        if turned < WHIRLS || !sees || self.is_dizzy(place, now) {
            return;
        }
        let Some(member) = self.seat(place) else { return };
        (member.petted, member.nods) = (None, None);
        member.glances.clear();
        member.eyed.until = Some(now + ms(600));
        if turned >= MAKES_DIZZY {
            member.eyed.until = None;
            self.whirl = Whirl::default();
            self.beats.retain(|(_, whose, _)| *whose != place);
            self.sign(place, Sign::Dizzy, now, DIZZY);
            self.glance(place, Toward::Person, now + DIZZY, GLIMPSE);
            self.react(now + DIZZY + BREATHES - LANDS, place, Reaction::Relax);
        }
    }

    /// Being stroked.
    fn enjoy(&mut self, place: Place, now: Instant) {
        let held = self.held.as_ref().is_some_and(|held| held.place == place);
        let Some(mind) = self.room.mind(place) else { return };
        let (is_offended, is_fond) = (mind.is_offended(), mind.traits.touch_affinity >= FOND);
        let is_whirled = self.whirl.around(place) >= WHIRLS || self.is_dizzy(place, now);
        let goes_on = self.strokes == Some(place) && !held && !is_offended && !is_whirled;
        let Some(member) = self.seat(place) else { return };
        match &mut member.petted {
            None if goes_on => {
                member.petted = Some(Petted { since: now, is_asleep: false });
                (member.nods, member.eyed.until) = (None, None);
            }
            Some(petted) if goes_on => {
                if !petted.is_asleep && now >= petted.since + LULLED {
                    petted.is_asleep = true;
                    member.glances.clear();
                    self.room.lull(place);
                }
            }
            petted => {
                let Some(Petted { is_asleep: false, .. }) = petted.take() else { return };
                if held || is_offended {
                    return;
                }
                self.glance(place, Toward::Up, now, LOOKS_UP);
                if !self.still {
                    let asks = is_fond || self.has(place, Habit::LookUp);
                    self.react(now + ms(500), place, if asks { Reaction::Ask } else { Reaction::Wonder });
                }
            }
        }
    }

    /// Notices the pointer, or does not.
    fn eye(&mut self, place: Place, now: Instant) {
        let far = self.pointer.map_or(f64::MAX, |(x, y)| (x - head(place).0).hypot(y - head(place).1));
        let is_free = self.is_free(place) && self.regards(place).is_none();
        let Some(member) = self.seat(place) else { return };
        let eyed = &mut member.eyed;
        eyed.until.take_if(|until| now >= *until || far > OUT_OF_SIGHT || !is_free);
        if far > GONE {
            eyed.is_near = false;
        }
        if far > NEAR || !is_free || eyed.until.is_some() {
            return;
        }
        let is_new = !std::mem::replace(&mut eyed.is_near, true);
        if !is_new && eyed.again.is_some_and(|at| now < at) {
            return;
        }
        eyed.again = Some(now + STILL_THERE);
        if !self.room.notices(place, is_new) {
            return;
        }
        let Some(member) = self.seat(place) else { return };
        member.eyed.until = Some(now + Duration::from_secs_f32(3.0 + member.dice.up_to(9.0)));
        if member.dice.up_to(3.0) < 1.0 {
            self.sign(place, Sign::Alert, now, STARTLED);
        }
    }

    /// Where the pointer is from the head, as a part of how far one can look.
    fn toward_pointer(&self, place: Place) -> (f64, f64) {
        let (x, y) = self.pointer.unwrap_or(head(place));
        (((x - head(place).0) / 120.0).clamp(-1.0, 1.0), ((y - head(place).1) / 120.0).clamp(-1.0, 1.0))
    }

    /// Whether it is flurried by being carried. None when it is not held, or does not know it yet.
    fn takes_it(&self, place: Place) -> Option<(&Held, f64, bool)> {
        let held = self.held.as_ref().filter(|held| held.place == place && held.is_startled)?;
        let now = self.advanced?;
        let enjoys = held.manner.enjoys && now >= held.since + held.manner.delay + COMES_TO_LIKE;
        Some((held, (self.member(place)?.body.flurry() * held.manner.panic).min(1.0), enjoys))
    }

    /// Which way it looks because of a hand or the pointer.
    pub(super) fn face_of_touch(&self, place: Place) -> Option<(f32, f32)> {
        let now = self.advanced?;
        if self.held.as_ref().is_some_and(|held| held.place == place) {
            let Some((held, flurry, enjoys)) = self.takes_it(place) else { return Some((0.0, 0.0)) };
            let turn = |takes: u128| ((now - held.since).as_millis() / takes) as usize;
            return Some(if enjoys {
                [(-24.0, -4.0), (16.0, 2.0), (30.0, -6.0), (-10.0, 3.0)][turn(ENJOYS) % 4]
            } else if flurry > FLURRIED {
                [(-26.0, 4.0), (20.0, -3.0), (-12.0, 6.0), (30.0, 2.0), (-30.0, -4.0), (14.0, 5.0)][turn(DARTS) % 6]
            } else {
                (0.0, -12.0)
            });
        }
        let member = self.member(place)?;
        if let Some(shown) = member.sign.filter(|shown| shown.sign == Sign::Dizzy && now < shown.until) {
            let (down, right) = (TAU * (now - shown.from).as_secs_f64() / REELS).sin_cos();
            return Some(((15.0 * right) as f32, (8.0 * down) as f32));
        }
        let (x, y) = self.toward_pointer(place);
        if let Some(petted) = &member.petted {
            // Its head sinks into the hand.
            let sinks = if petted.is_asleep { 8.0 } else { 3.0 };
            return (now >= petted.since + self.freezes_for(place)).then_some((14.0 * x as f32, sinks));
        }
        let watches = member.eyed.until.is_some() && self.regards(place).is_none();
        watches.then_some((36.0 * x as f32, if y < 0.0 { 14.0 } else { 11.0 } * y as f32))
    }

    /// Whether it likes to be stroked, and does not only bear it.
    fn is_glad(&self, place: Place) -> bool {
        self.room.mind(place).is_some_and(|mind| mind.traits.touch_affinity >= GLAD)
    }

    fn freezes_for(&self, place: Place) -> Duration {
        if self.has(place, Habit::Freeze) { FROZEN } else { Duration::ZERO }
    }

    /// What the body comes to because of a hand.
    pub(super) fn pose_of_touch(&self, place: Place, now: Instant) -> Pose {
        let is_held = self.held.as_ref().is_some_and(|held| held.place == place);
        let Some(member) = self.member(place) else { return Pose::default() };
        if is_held {
            let taken = self.takes_it(place);
            return Pose {
                held: true,
                surprise: taken.map_or(
                    0.0,
                    |(held, ..)| {
                        if now < held.since + held.manner.delay + STARTLED { 1.0 } else { 0.0 }
                    },
                ),
                worry: taken.map_or(0.0, |(_, flurry, enjoys)| if enjoys { 0.0 } else { (1.3 * flurry).min(1.0) }),
                face: taken.is_some_and(|(_, _, enjoys)| enjoys).then_some(Face::Sparkle),
                ..Pose::default()
            };
        }
        let mut pose = Pose::default();
        if let Some(shown) = member.sign.filter(|shown| shown.sign == Sign::Dizzy && now < shown.until) {
            pose.worry = 0.7;
            pose.lean = 9.0 * (5.0 * (now - shown.from).as_secs_f64()).sin();
        }
        if let Some(petted) = &member.petted
            && now >= petted.since + self.freezes_for(place)
        {
            pose.lean = 7.0 * self.toward_pointer(place).0;
            let time = now - petted.since;
            pose.blush = if self.is_glad(place) && time >= DELIGHTED { 1.0 } else { 0.0 };
            (pose.smile, pose.lids) = match () {
                () if petted.is_asleep => (0.0, 1.0),
                () if time >= DROWSY => (0.0, 0.8),
                () if self.is_glad(place) => (1.0, 0.0),
                () => {
                    // It only bears it.
                    pose.face = Some(Face::Flat);
                    (0.0, 0.0)
                }
            };
        }
        pose
    }

    /// The sign that goes with what a hand does.
    pub(super) fn sign_of_touch(&self, place: Place, now: Instant) -> Option<Sign> {
        if let Some((_, flurry, enjoys)) = self.takes_it(place) {
            return if enjoys { Some(Sign::Note) } else { (flurry > FLURRIED).then_some(Sign::Sweat) };
        }
        let petted = self.member(place)?.petted.as_ref()?;
        let time = now.saturating_duration_since(petted.since);
        (self.is_glad(place) && (DELIGHTED..DROWSY).contains(&time)).then_some(Sign::Heart)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{Play, with},
        *,
    };
    use Place::{Guest, Own};

    /// The first one that is like this.
    fn one_that(is: impl Fn(&Mind) -> bool) -> Play {
        (1..500)
            .map(|mascot| {
                let mut play = Play::alone(mascot);
                play.step();
                play
            })
            .find(|play| play.director.room.mind(Own).is_some_and(&is))
            .expect("there is one")
    }

    impl Play {
        /// The hand carries it by so many logical pixels in each picture, and looks at it each time.
        fn carry(&mut self, time: u64, went: impl Fn(u64) -> f64, mut sees: impl FnMut(&Self)) {
            let frame = std::mem::replace(&mut self.frame, ms(20));
            for count in 0..time / 20 {
                let (x, y) = self.director.window.unwrap_or_default();
                self.director.set_window((x + went(count), y));
                self.step();
                sees(self);
            }
            self.frame = frame;
        }

        fn strokes(&mut self, time: u64) -> Vec<(Place, &'static str)> {
            let mut plays = Vec::new();
            for count in 0..time / 100 {
                self.director.set_pointer(Some((300.0, 160.0)), Some(Own));
                if count % 15 == 0 {
                    self.director.touch(Own, Touch::Stroke, self.now());
                }
                plays.extend(self.goes_on(100));
            }
            self.director.set_pointer(Some((300.0, 160.0)), None);
            plays
        }

        fn signs(&self) -> Option<Sign> {
            self.director.member(Own).unwrap().mark.map(|(sign, _)| sign)
        }
    }

    /// The pointer goes round this point, so far from it and so often in a second. Says whether that makes the own one dizzy.
    fn whirled(play: &mut Play, (x, y): (f64, f64), far: f64, often: f64, strokes: bool) -> bool {
        let frame = std::mem::replace(&mut play.frame, ms(33));
        let mut is_dizzy = false;
        for count in 0..150 {
            let (down, right) = (TAU * often * 0.033 * f64::from(count)).sin_cos();
            play.director.set_pointer(Some((x + far * right, y + far * down)), strokes.then_some(Own));
            if strokes && count % 30 == 0 {
                play.director.touch(Own, Touch::Stroke, play.now());
            }
            play.step();
            is_dizzy |= play.signs() == Some(Sign::Dizzy);
        }
        play.frame = frame;
        is_dizzy
    }

    #[test]
    fn a_pointer_that_goes_round_before_its_eyes_makes_it_dizzy() {
        let (x, y) = head(Own);
        for mascot in 1..20 {
            for (far, often, strokes) in [(25.0, 1.5, true), (45.0, 2.5, false), (18.0, 3.5, true)] {
                let mut play = Play::alone(mascot);
                play.goes_on(500);
                assert!(whirled(&mut play, (x, y + EYES), far, often, strokes), "{mascot} {far} {often}");
                play.director.set_pointer(None, None);
                play.goes_on(6000);
                assert_eq!(play.signs().filter(|sign| *sign == Sign::Dizzy), None, "it is over");
            }
        }
    }

    #[test]
    fn strokes_and_what_is_far_from_its_eyes_make_nobody_dizzy() {
        let (x, y) = head(Own);
        let calm = |around, far, often, strokes| {
            let mut play = Play::alone(3);
            play.goes_on(500);
            !whirled(&mut play, around, far, often, strokes)
        };
        assert!(calm((x, y - 30.0), 22.0, 1.5, true), "on its hair it is stroked");
        assert!(calm((x - 160.0, y), 40.0, 2.0, false), "beside it");
        assert!(calm((x, y + EYES), 25.0, 0.4, false), "slowly");
        let mut play = Play::alone(3);
        for count in 0..200 {
            let to = if count / 4 % 2 == 0 { count % 4 } else { 4 - count % 4 };
            play.director.set_pointer(Some((x - 20.0 + 10.0 * f64::from(to), y + EYES)), None);
            play.step();
            assert_ne!(play.signs(), Some(Sign::Dizzy), "to and fro");
        }
    }

    #[test]
    fn everyone_is_flurried_when_it_is_carried_and_calms_down_when_the_hand_stops() {
        for mascot in 1..40 {
            let mut play = Play::alone(mascot);
            play.step();
            play.director.touch(Own, Touch::Grab, play.now());
            let (mut surprise, mut signs, mut ways) = (0.0, Vec::new(), Vec::new());
            play.carry(
                2400,
                |_| 9.0,
                |play| {
                    surprise = play.director.body(Own).surprise().max(surprise);
                    signs.push(play.signs());
                    ways.push(play.yaw(Own));
                },
            );
            assert!(surprise > 0.8, "{mascot}");
            assert!(signs.contains(&Some(Sign::Alert)) && signs.contains(&Some(Sign::Sweat)), "{mascot}");
            assert!(ways.iter().any(|way| *way < 0.0) && ways.iter().any(|way| *way > 0.0));
            assert!(play.director.body(Own).worry() > 0.5, "{mascot}");
            assert!(play.director.shift(Own, play.now()).1 > 10.0, "it is lifted");
            let enjoys = play.director.held.as_ref().unwrap().manner.enjoys;
            play.carry(6000, |_| 9.0, |_| {});
            assert_eq!(play.signs(), Some(if enjoys { Sign::Note } else { Sign::Sweat }));
            play.carry(6000, |_| 0.0, |_| {});
            assert!(play.director.body(Own).worry() < 0.1);
            if !enjoys {
                assert_eq!((play.signs(), play.director.face(Own)), (None, (0.0, -12.0)), "it looks up");
                play.carry(400, |_| 14.0, |_| {});
                assert_eq!(play.signs(), Some(Sign::Sweat), "and is flurried again");
            }
            play.director.let_go(play.now());
            let plays = play.goes_on(2500);
            assert!(plays.contains(&(Own, "Relax")), "it takes a breath");
            assert_eq!((play.director.shift(Own, play.now()).1, play.yaw(Own)), (0.0, 0.0));
        }
    }

    #[test]
    fn the_first_stroke_says_what_it_feels_and_how_openly_it_shows_that() {
        let mut felt = Vec::new();
        for mascot in 1..200 {
            let mut play = Play::alone(mascot);
            play.step();
            let mind = play.director.room.mind(Own).unwrap();
            let (openly, freezes) = (mind.traits.expressiveness / 100.0, mind.has(Habit::Freeze));
            let mut twin = Play::alone(mascot);
            twin.step();
            let Some(Act::Feels(_, _, feeling)) = twin.director.room.touch(Own, Touch::Stroke) else {
                panic!("{mascot}")
            };
            let reaction = match feeling {
                Feeling::Likes => Reaction::Enjoy,
                Feeling::Notices => Reaction::Notice,
                Feeling::Dislikes => Reaction::Dislike,
            };
            play.director.touch(Own, Touch::Stroke, play.now());
            let late = if freezes && feeling != Feeling::Dislikes { FROZEN } else { Duration::ZERO };
            assert_eq!(play.director.beats, [(play.now() + late, Own, Gesture::Reacts(reaction, openly))]);
            felt.push(feeling);
        }
        assert!(felt.contains(&Feeling::Likes) && felt.contains(&Feeling::Notices));
    }

    #[test]
    fn a_calm_one_finds_out_later() {
        let mut play = one_that(|mind| mind.traits.temper() == Temper::Sleepy);
        play.director.touch(Own, Touch::Grab, play.now());
        play.goes_on(600);
        assert_eq!((play.signs(), play.director.body(Own).surprise()), (None, 0.0));
        play.goes_on(400);
        assert_eq!(play.signs(), Some(Sign::Alert));
    }

    #[test]
    fn whoever_was_shaken_is_dizzy_for_a_moment() {
        let mut play = Play::alone(1);
        play.step();
        play.director.touch(Own, Touch::Grab, play.now());
        play.carry(2000, |count| if count / 7 % 2 == 0 { 22.0 } else { -22.0 }, |_| {});
        play.director.let_go(play.now());
        play.goes_on(500);
        assert_eq!(play.signs(), Some(Sign::Dizzy));
        play.goes_on(3000);
        assert_eq!(play.signs(), None);
    }

    #[test]
    fn the_other_one_looks_and_nobody_is_held_where_nobody_sees_it() {
        let mut play = Play::pair(1, None);
        play.step();
        play.director.touch(Guest, Touch::Grab, play.now());
        play.goes_on(1000);
        assert_eq!(play.yaw(Own), TALK * inward(Own));
        play.director.set_seen(false, play.now());
        play.goes_on(1000);
        assert_eq!(play.director.shift(Guest, play.now()).1, 0.0);
    }

    #[test]
    fn it_closes_its_eyes_and_falls_asleep_under_the_hand() {
        let mut play = one_that(|mind| mind.traits.touch_affinity > 50.0 && !mind.has(Habit::Freeze));
        let plays = play.strokes(3000);
        assert_eq!(plays.len(), 1, "{plays:?}");
        assert!(play.director.body(Own).smile() > 0.9 && play.director.body(Own).roll() > 1.0);
        assert!(play.yaw(Own) > 0.0, "towards the hand");
        assert_eq!(play.signs(), Some(Sign::Heart));
        play.strokes(12_000);
        assert!(play.director.body(Own).lids() > 0.7 && !play.director.dozes(Own));
        play.strokes(12_000);
        assert!(play.director.dozes(Own) && !play.director.room.mind(Own).unwrap().is_offended());
        assert_eq!(play.goes_on(5000), [], "it sleeps on when the hand goes");
        assert!(play.director.dozes(Own) && play.signs() == Some(Sign::Sleep));
    }

    #[test]
    fn it_looks_up_when_the_hand_stops_and_some_ask_for_more() {
        for is_fond in [true, false] {
            let mut play = one_that(|mind| {
                let affinity = mind.traits.touch_affinity;
                affinity >= 45.0 && (affinity >= FOND || mind.has(Habit::LookUp)) == is_fond
            });
            play.strokes(4000);
            play.step();
            assert_eq!(play.director.face(Own).1, -12.0);
            assert_eq!(play.goes_on(1000), [(Own, if is_fond { "Ask" } else { "Wonder" })]);
        }
    }

    #[test]
    fn one_that_does_not_like_it_turns_away_at_some_point() {
        let mut play = one_that(|mind| mind.traits.touch_affinity < 30.0);
        let mut shows = Vec::new();
        while !play.director.room.mind(Own).unwrap().is_offended() {
            shows.extend(play.strokes(1500));
        }
        assert!(shows.contains(&(Own, "Dislike")) && !shows.contains(&(Own, "Enjoy")), "{shows:?}");
        play.strokes(500);
        assert_eq!((play.yaw(Own), play.signs()), (AWAY, Some(Sign::Anger)), "away from the middle");
        let body = play.director.body(Own);
        assert!(body.lids() < 0.3 && body.faces().iter().any(|weight| *weight > 0.8) && body.size() > 1.05, "it pouts");
        // It can still be moved, and spoken to.
        play.director.touch(Own, Touch::Grab, play.now());
        play.goes_on(500);
        assert!(play.director.shift(Own, play.now()).1 > 0.0);
        play.director.let_go(play.now());
        play.heeds(Own);
        play.goes_on(500);
        assert_eq!(play.yaw(Own), 0.0);
    }

    #[test]
    fn it_follows_the_pointer_when_it_feels_like_it() {
        let mut noticed = 0;
        for mascot in 1..100 {
            let looks = {
                let mut play = Play::alone(mascot);
                play.step();
                play.director.set_pointer(Some((330.0, 120.0)), None);
                play.step();
                let is_noticed = play.director.member(Own).unwrap().eyed.until.is_some();
                if is_noticed {
                    assert!(play.yaw(Own) > 20.0 && play.director.face(Own).1 < 0.0);
                    play.director.set_pointer(Some((200.0, 250.0)), None);
                    play.step();
                    assert!(play.yaw(Own) < 0.0 && play.director.face(Own).1 > 0.0);
                    play.director.set_pointer(Some((-400.0, 250.0)), None);
                    play.step();
                    assert!(play.director.member(Own).unwrap().eyed.until.is_none(), "it is gone");
                }
                is_noticed
            };
            noticed += usize::from(looks);
        }
        assert!((25..75).contains(&noticed), "{noticed}");
    }

    #[test]
    fn one_that_freezes_shows_what_it_thinks_of_it_later() {
        let mut play = with(Habit::Freeze, true, Play::alone);
        play.goes_on(1000);
        play.strokes(1000);
        let closed = |play: &Play| {
            let body = play.director.body(Own);
            body.lids() + body.smile() + body.faces().iter().sum::<f64>()
        };
        assert_eq!(closed(&play), 0.0);
        play.strokes(1000);
        let is_averse = play.director.room.mind(Own).unwrap().is_offended();
        assert!(is_averse || closed(&play) > 0.2);
    }
}
