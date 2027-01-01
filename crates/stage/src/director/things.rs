//! What they have to do with: the ball that they keep in the air, and the book, the computer or the glass before them.

use super::*;
use anone_behavior::{Game, Thing};
use std::f64::consts::{PI, TAU};

/// Where the ball is when a head meets it, from the middle of the head towards the other one and up.
const MEETS: (f64, f64) = (17.0, 69.0);
/// From one head to the other, and how high above both.
const FLIES: Duration = ms(660);
const HIGH: f64 = 62.0;
/// LittleHop is at its highest so long after it has begun.
const LEAPS: Duration = ms(390);
/// Before that it lies between them, and is tossed up.
const LIES: (f64, f64) = (SIZE.0 / 2.0, 226.0);
const TOSSED: Duration = ms(420);
/// One that is alone lets it drop in front of itself, and it stays where it has rolled to: so far from it.
const DROPS_AT: f64 = 30.0;
const STAYS_AT: f64 = 64.0;
/// How often it is met, by turns, before someone misses it.
const RALLIES: [u32; 6] = [6, 4, 8, 5, 9, 7];
/// Then it drops, bounces, and rolls to the front of the window.
const DROPS: Duration = ms(420);
const ROLLS: Duration = ms(1300);
const FLOOR: f64 = 238.0;
/// How long they look at the same thing before they talk about it.
const LOOKS: Duration = Duration::from_secs(5);
/// Through the glass at the other one, who finds out a moment later.
const PEERS: Duration = ms(4200);
const FINDS_OUT: Duration = ms(1300);

/// The middle between them, and what is there.
const BETWEEN: (f64, f64) = (SIZE.0 / 2.0, 226.0);
/// Below the eyes of one that has it for itself.
const BEFORE: f64 = 50.0;
/// A computer stands beside it instead, and is turned to it, so that the person sees the screen and the keys as well.
const BESIDE: (f64, f64) = (40.0, 51.0);
const TURNED: f32 = 42.0;
/// One between them is turned a little to whoever has brought it.
const TURNED_BETWEEN: f32 = 22.0;
/// Before one of its eyes, to the side that it looks to.
const AT_EYE: (f64, f64) = (15.0, 17.0);

/// How long something takes to come and to go.
const COMES: f64 = 0.26;
const GOES: f64 = 0.16;
/// How soon it is where it belongs.
const FOLLOWS_IN: f64 = 0.18;
/// How often one that has something moves with it, by turns.
const FIDGETS: [u64; 4] = [7000, 11_000, 9000, 13_000];

/// A thing as it is to be drawn: its middle in the window and the side of its square in logical pixels, which way it is turned
/// in degrees to the right and down, how it leans, and how it gives way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub thing: Thing,
    /// There is one in each of these at most: before the own mascot, before the guest, and between them.
    pub seat: usize,
    pub at: (f64, f64),
    pub side: f64,
    pub face: (f32, f32),
    pub roll: f64,
    pub stretch: f64,
}

pub const SEATS: usize = 3;
const SHARED: usize = 2;

fn side(thing: Thing) -> f64 {
    match thing {
        Thing::Ball => 44.0,
        Thing::Book => 86.0,
        Thing::Computer => 90.0,
        Thing::Magnifier => 74.0,
    }
}

/// What is in a seat. It grows when it comes, and shrinks when it goes.
#[derive(Clone, Copy, Default)]
pub(super) struct Held {
    thing: Option<Thing>,
    /// From 0 to 1.
    size: f64,
    at: (f64, f64),
}

/// One game with a thing.
pub(super) struct Round {
    thing: Thing,
    first: Place,
    /// Nobody else plays.
    is_alone: bool,
    from: Instant,
    /// How often the ball is met, and how often they have leapt for it.
    hits: u32,
    leapt: u32,
}

impl Round {
    fn is_over(&self, now: Instant) -> bool {
        now >= self.from + self.lasts()
    }

    fn lasts(&self) -> Duration {
        match self.thing {
            Thing::Ball => FLIES * self.hits + DROPS + ROLLS,
            Thing::Magnifier => PEERS,
            Thing::Book | Thing::Computer => LOOKS,
        }
    }

    /// Who meets the ball for that time, from 0.
    fn whose(&self, hit: u32) -> Place {
        if self.is_alone || hit.is_multiple_of(2) { self.first } else { self.first.other() }
    }

    /// Who leaps for the ball now. Each time is told once.
    fn leaps(&mut self, now: Instant) -> Option<Place> {
        let is_due =
            self.thing == Thing::Ball && self.leapt < self.hits && now + LEAPS >= self.from + FLIES * self.leapt;
        is_due.then(|| {
            self.leapt += 1;
            self.whose(self.leapt - 1)
        })
    }

    /// Where the ball is, how it is turned, and how flat it is.
    fn ball(&self, now: Instant) -> ((f64, f64), f64, f64) {
        let meets = |hit| meets(self.whose(hit));
        let Some(time) = now.checked_duration_since(self.from) else {
            // It lies between them, and is tossed up in time.
            let part = 1.0 - ((self.from - now).as_secs_f64() / TOSSED.as_secs_f64()).min(1.0);
            let to = meets(0);
            let (x, y) = if self.is_alone { stays(self.first) } else { LIES };
            return ((x + (to.0 - x) * part, y + (to.1 - y) * (1.0 - (1.0 - part).powi(2))), 0.0, 1.0);
        };
        let flights = time.as_secs_f64() / FLIES.as_secs_f64();
        let hit = flights.floor() as u32;
        let way = f64::from(inward(self.first));
        let spin = 200.0 * way;
        if hit + 1 < self.hits {
            let (from, to, part) = (meets(hit), meets(hit + 1), flights.fract());
            let at = (from.0 + (to.0 - from.0) * part, from.1 - 4.0 * HIGH * part * (1.0 - part));
            // It turns the way that it flies.
            let turned = if hit.is_multiple_of(2) { part } else { 1.0 - part };
            let near = part.min(1.0 - part) * FLIES.as_secs_f64();
            return (at, spin * turned, 1.0 - 0.22 * (1.0 - near / 0.07).max(0.0));
        }
        // The last one sends it too high, and the other one misses it.
        let last = self.hits - 1;
        let (from, way) = (meets(last), f64::from(inward(self.whose(last))));
        let time = (time - FLIES * last).as_secs_f64();
        let up = FLIES.as_secs_f64();
        let ground = up + DROPS.as_secs_f64();
        let start = if last.is_multiple_of(2) { 0.0 } else { spin };
        let middle = if self.is_alone { from.0 + (DROPS_AT - MEETS.0) * way } else { BETWEEN.0 + 10.0 * way };
        if time < ground {
            // Up to its highest in the middle, and down past both of them.
            let top = from.1 - 1.15 * HIGH;
            let rises = 0.5 * up;
            let y = if time < rises {
                top + (from.1 - top) * (1.0 - time / rises).powi(2)
            } else {
                top + (FLOOR - top) * ((time - rises) / (ground - rises)).powi(2)
            };
            return ((from.0 + (middle - from.0) * time / ground, y), start + 160.0 * way * time, 1.0);
        }
        let rolls = time - ground;
        let bounce = |from: f64, takes: f64, high: f64| {
            let part = (rolls - from) / takes;
            if (0.0..1.0).contains(&part) { 4.0 * high * part * (1.0 - part) } else { 0.0 }
        };
        let y = FLOOR - bounce(0.0, 0.42, 34.0) - bounce(0.42, 0.28, 11.0);
        let flat = 0.2 * (1.0 - rolls / 0.08).max(0.0);
        ((middle + 26.0 * way * rolls, y), start + 160.0 * way * time, 1.0 - flat)
    }

    /// They look at each other until it is about to begin.
    fn is_near(&self, now: Instant) -> bool {
        now + LEAPS >= self.from
    }
}

/// Where a head meets the ball.
fn meets(place: Place) -> (f64, f64) {
    let (x, y) = touch::head(place);
    (x + MEETS.0 * f64::from(inward(place)), y - MEETS.1)
}

/// Where the ball lies that one has for itself.
fn stays(place: Place) -> (f64, f64) {
    (touch::head(place).0 + STAYS_AT * f64::from(inward(place)), FLOOR)
}

/// The ball looks the same after each quarter of a turn, and more than half of one cannot be asked for.
fn quarter(degrees: f64) -> f64 {
    (degrees + 45.0).rem_euclid(90.0) - 45.0
}

impl Director {
    /// Someone would like to play, and has brought what that takes.
    pub(super) fn offer(&mut self, place: Place, game: Game, until: Instant) {
        self.offers = match game {
            Game::With(thing) => Some((place, thing, until)),
            Game::Hop | Game::Chase => None,
        };
    }

    pub(super) fn begin_round(&mut self, first: Place, thing: Thing, from: Instant) {
        self.rounds += 1;
        let hits = RALLIES[self.rounds % RALLIES.len()];
        let round = Round { thing, first, is_alone: false, from, hits, leapt: 0 };
        let (over, second) = (from + round.lasts(), first.other());
        match thing {
            Thing::Ball => {
                // One laughs, and the other one looks after it.
                let last = round.whose(hits - 1);
                self.beat(from + FLIES * hits + DROPS, last, "EyeSmile");
                self.beat(from + FLIES * hits + DROPS + FOLLOWS, last.other(), "SquishAndStretch");
            }
            Thing::Magnifier => {
                self.beat(from, first, "ThinkingInspecting");
                self.sign(second, Sign::Alert, from + FINDS_OUT, ms(900));
                self.beat(from + FINDS_OUT, second, "DoubleTake");
                self.beat(over - ms(900), first, "EyeSmile");
            }
            Thing::Book | Thing::Computer => {
                self.beat(from + ms(600), first, fidgets(thing)[0]);
                self.beat(from + ms(1800), second, "LeanInToRead");
            }
        }
        self.round = Some(round);
    }

    /// It keeps the ball in the air by itself, until it misses it.
    fn juggles(&mut self, place: Place, now: Instant) {
        self.rounds += 1;
        let (from, hits) = (now + LEAPS + TOSSED, RALLIES[self.rounds % RALLIES.len()]);
        let drops = from + FLIES * hits + DROPS;
        self.beat(drops, place, if self.rounds.is_multiple_of(2) { "EyeSmile" } else { "SquishAndStretch" });
        self.round = Some(Round { thing: Thing::Ball, first: place, is_alone: true, from, hits, leapt: 0 });
    }

    /// Moves on what they play, and says who leaps.
    pub(super) fn play_on(&mut self, now: Instant) -> Option<Place> {
        self.round.take_if(|round| round.is_over(now));
        self.offers.take_if(|(.., until)| now >= *until);
        if self.round.as_ref().is_some_and(|round| round.thing == Thing::Ball) {
            self.last_beat = Some(now);
        }
        self.round.as_mut().and_then(|round| round.leaps(now))
    }

    /// What it has for itself, unless there is someone or something else to look at.
    pub(super) fn own_thing(&self, place: Place) -> Option<Thing> {
        let mind = self.room.mind(place).filter(|mind| !mind.is_offended())?;
        let Activity::With(thing) = mind.activity() else { return None };
        let member = self.member(place)?;
        let is_free = !self.room.is_cross()
            && self.held.is_none()
            && member.petted.is_none()
            && self.trip.is_none()
            && !self.air.is_up()
            && !self.playing.is_on
            && self.heeded.is_none_or(|(heeded, _)| heeded != place)
            && self.steps_out.is_none_or(|from| self.advanced.is_none_or(|now| now >= from + STEPS_OUT));
        let may_toss = thing != Thing::Ball || !self.hushed && !self.still;
        (is_free && may_toss).then_some(thing)
    }

    /// What they both have to do with, and who has brought it.
    fn common(&self) -> Option<(Place, Thing)> {
        let round = self.round.as_ref().filter(|round| !round.is_alone).map(|round| (round.first, round.thing));
        let offer = self.offers.map(|(place, thing, _)| (place, thing));
        round.or(offer).or_else(|| self.room.shares()).filter(|_| self.held.is_none() && !self.air.is_up())
    }

    /// The own mascot takes its glass to look at a window on that side, or puts it away.
    pub fn looks_at_window(&mut self, side: Option<f32>) {
        self.looks = side;
    }

    /// Which side that window is on, for whoever looks at it.
    pub(super) fn looks_through(&self, place: Place) -> Option<f32> {
        self.looks.filter(|_| place == Place::Own)
    }

    /// Whether this is the glass that says so, and is not still coming or going.
    pub fn tells_of_look(&self, prop: &Prop) -> bool {
        let is_it = prop.seat == Place::Own as usize && prop.thing == Thing::Magnifier;
        self.looks.is_some() && is_it && self.things[prop.seat].size == 1.0
    }

    fn wanted(&self, seat: usize) -> Option<Thing> {
        // That one looks at a window has to be seen, whatever else it has.
        if self.looks.is_some() && seat == Place::Own as usize {
            return Some(Thing::Magnifier);
        }
        match self.common() {
            // The glass stays with whoever has brought it.
            Some((first, Thing::Magnifier)) => (seat == first as usize).then_some(Thing::Magnifier),
            Some((_, thing)) => (seat == SHARED).then_some(thing),
            None => {
                Place::BOTH.into_iter().find(|place| *place as usize == seat).and_then(|place| self.own_thing(place))
            }
        }
    }

    /// Where something belongs.
    fn spot(&self, seat: usize, thing: Thing, now: Instant) -> (f64, f64) {
        if let (Thing::Ball, Some(round)) = (thing, &self.round) {
            return round.ball(now).0;
        }
        let Some(place) = Place::BOTH.into_iter().find(|place| *place as usize == seat) else {
            return if thing == Thing::Ball { LIES } else { BETWEEN };
        };
        if thing == Thing::Ball {
            return stays(place);
        }
        let ((x, y), (right, up)) = (touch::head(place), self.shift(place, now));
        let (x, y) = (x + right, y - up);
        if thing == Thing::Computer {
            return (x + BESIDE.0 * f64::from(inward(place)), y + BESIDE.1);
        }
        if thing == Thing::Book {
            return (x + 4.0 * f64::from(inward(place)), y + BEFORE);
        }
        let (yaw, pitch) = self.face(place);
        (x + AT_EYE.0 * f64::from(yaw.signum()) + 0.62 * f64::from(yaw), y + AT_EYE.1 + 0.5 * f64::from(pitch))
    }

    /// Moves everything to where it belongs.
    pub(super) fn carry(&mut self, now: Instant) {
        let time = self.passed.as_secs_f64();
        for seat in 0..SEATS {
            let wanted = self.wanted(seat);
            let mut held = self.things[seat];
            let was = held;
            let is_it = held.thing == wanted;
            let step = if self.still { 1.0 } else { time / if is_it { COMES } else { GOES } };
            if is_it {
                held.size = (held.size + step).min(1.0);
            } else {
                held.size = (held.size - step).max(0.0);
                if held.size == 0.0 {
                    held.thing = wanted;
                }
            }
            if let Some(thing) = held.thing.filter(|_| is_it || held.size == 0.0) {
                let to = self.spot(seat, thing, now);
                // It comes where it belongs, and nothing flies as slowly as that.
                let part = if held.size == 0.0 || thing == Thing::Ball || self.still {
                    0.0
                } else {
                    (-time / FOLLOWS_IN).exp()
                };
                held.at = (to.0 + (held.at.0 - to.0) * part, to.1 + (held.at.1 - to.1) * part);
            }
            let moves = (held.at.0 - was.at.0).hypot(held.at.1 - was.at.1) > 0.4;
            if held.size != was.size || held.thing != was.thing || moves && held.thing.is_some() {
                self.last_beat = Some(now);
            }
            self.things[seat] = held;
        }
        self.fidget(now);
    }

    /// Turns a page, types, or looks closer, now and then.
    fn fidget(&mut self, now: Instant) {
        for place in Place::BOTH {
            let own = self.own_thing(place).filter(|_| self.common().is_none() && self.regards(place).is_none());
            let thing = self.looks_through(place).map(|_| Thing::Magnifier).or(own);
            let still = self.still;
            let Some(member) = self.seat(place) else { continue };
            let Some(thing) = thing else {
                member.fidgets_at = None;
                continue;
            };
            let pause = ms(FIDGETS[member.fidgets % FIDGETS.len()]);
            // The first time soon after it has begun.
            let at = *member.fidgets_at.get_or_insert(now + ms(1500));
            if now >= at {
                member.fidgets += 1;
                member.fidgets_at = Some(now + pause);
                if thing == Thing::Ball {
                    self.juggles(place, now);
                } else if !still {
                    let motion = self.one_of(place, fidgets(thing));
                    self.beat(now, place, motion);
                }
            }
        }
    }

    /// Which way it looks because of a thing.
    pub(super) fn face_of_thing(&self, place: Place) -> Option<(f32, f32)> {
        if self.heeded.is_some_and(|(heeded, _)| heeded == place) {
            return None;
        }
        let Some((first, thing)) = self.common() else {
            // It looks up from it to talk.
            self.regards(place).is_none().then_some(())?;
            let down = match self.own_thing(place)? {
                Thing::Magnifier => return None,
                Thing::Ball => return Some(self.face_of_ball(place)),
                Thing::Book => 9.0,
                Thing::Computer => return Some((24.0 * inward(place), 8.0)),
            };
            return Some((6.0 * inward(place), down));
        };
        let now = self.advanced?;
        let round = self.round.as_ref().filter(|round| round.is_near(now));
        let talks = round.is_none() && self.regards(place) == Some(Toward::Other);
        match thing {
            Thing::Ball if round.is_none() => Some((TALK * inward(place), 0.0)),
            Thing::Ball => Some(self.face_of_ball(place)),
            Thing::Book | Thing::Computer => {
                // While they talk about it they look at each other, and it stays there.
                Some((if talks { TALK } else { 30.0 } * inward(place), if talks { 2.0 } else { 11.0 }))
            }
            Thing::Magnifier => {
                let knows = self.round.as_ref().is_none_or(|round| now >= round.from + FINDS_OUT);
                (place == first || knows).then_some((TALK * inward(place), 0.0))
            }
        }
    }

    /// It looks after the ball wherever that goes.
    fn face_of_ball(&self, place: Place) -> (f32, f32) {
        let ball =
            self.advanced.zip(self.round.as_ref()).map_or_else(|| stays(place), |(now, round)| round.ball(now).0);
        let ((x, y), (left, top)) = (ball, touch::head(place));
        let (right, down) = (((x - left) / 3.6) as f32, ((y - top) / 7.0) as f32);
        (right.clamp(-40.0, 40.0), down.clamp(-FARTHEST.1, 11.0))
    }

    /// Everything that is to be seen now, from the back to the front.
    pub fn props(&self, now: Instant) -> Vec<Prop> {
        let prop = |(seat, held): (usize, &Held)| {
            let thing = held.thing?;
            // A little too large before it settles.
            let part = held.size;
            let grown = 1.0 + 2.2 * (part - 1.0).powi(3) + 1.2 * (part - 1.0).powi(2);
            let side = side(thing) * grown;
            let sways = if self.still { 0.0 } else { (TAU * self.age(now) / 5.0 + seat as f64 * PI / 2.0).sin() };
            let mut prop = Prop { thing, seat, at: held.at, side, face: (0.0, 0.0), roll: 1.6 * sways, stretch: 1.0 };
            match thing {
                Thing::Ball => {
                    let (_, turned, stretch) =
                        self.round.as_ref().map_or(((0.0, 0.0), 0.0, 1.0), |round| round.ball(now));
                    (prop.roll, prop.stretch) = (quarter(turned), stretch);
                }
                Thing::Book => {}
                Thing::Computer => {
                    (prop.face, prop.roll) = ((self.turned(seat), 0.0), 0.0);
                }
                Thing::Magnifier => prop.roll *= 2.0,
            }
            (side >= 4.0).then_some(prop)
        };
        self.things.iter().enumerate().filter_map(prop).collect()
    }

    /// Which way the computer in a seat is turned: to whoever uses it.
    fn turned(&self, seat: usize) -> f32 {
        match Place::BOTH.into_iter().find(|place| *place as usize == seat) {
            Some(place) => -TURNED * inward(place),
            None => self.common().map_or(0.0, |(first, _)| -TURNED_BETWEEN * inward(first)),
        }
    }

    fn age(&self, now: Instant) -> f64 {
        self.began.map_or(0.0, |began| now.saturating_duration_since(began).as_secs_f64())
    }

    /// Whether the ball flies, for which there are never enough pictures.
    pub(super) fn is_ball_up(&self) -> bool {
        self.round.as_ref().is_some_and(|round| round.thing == Thing::Ball)
    }
}

/// What one does with it. The first is what tells most.
fn fidgets(thing: Thing) -> &'static [&'static str] {
    match thing {
        Thing::Ball => &["LittleHop"],
        Thing::Book => &["ReadBelow", "WorkUnderline", "StudyFactorDown", "WorkProofTwoColumns"],
        Thing::Computer => &["KeyPress", "WorkCountThrough", "WorkWorkTheEraser", "PulseTwoTicksAndAHold"],
        Thing::Magnifier => &["ThinkingInspecting", "StudyOddOneLeft", "WorkProofTwoColumns"],
    }
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{Play, find},
        *,
    };
    use Place::{Guest, Own};

    fn plays(play: &Play, thing: Thing) -> bool {
        let now = play.now();
        play.director.round.as_ref().is_some_and(|round| round.thing == thing && now >= round.from)
    }

    fn seen(play: &Play) -> Vec<Thing> {
        play.director.props(play.now()).iter().map(|prop| prop.thing).collect()
    }

    #[test]
    fn the_ball_goes_from_head_to_head_and_then_one_misses_it() {
        let mut play = find(|m| Play::pair(m, None), |play| plays(play, Thing::Ball));
        play.frame = ms(20);
        let mut last = play.director.props(play.now())[0].at;
        let (mut leaps, mut turned) = (Vec::new(), Vec::new());
        while play.director.round.is_some() {
            leaps.extend(play.step().into_iter().filter(|(_, motion)| *motion == "LittleHop").map(|(place, _)| place));
            let Some(prop) = play.director.props(play.now()).first().copied() else { continue };
            let (x, y) = prop.at;
            assert!((0.0..SIZE.0).contains(&x) && (0.0..SIZE.1).contains(&y), "{:?}", prop.at);
            assert!((x - last.0).hypot(y - last.1) < 24.0, "it does not jump: {last:?} {:?}", prop.at);
            assert!(prop.roll.abs() <= 45.0);
            last = prop.at;
            turned.push(play.yaw(Own));
            for place in Place::BOTH {
                let (yaw, pitch) = play.director.face(place);
                assert!(yaw.abs() <= FARTHEST.0 && pitch.abs() <= FARTHEST.1);
            }
        }
        // The first one may have leapt already.
        assert!((3..=9).contains(&leaps.len()), "{leaps:?}");
        assert!(leaps.windows(2).all(|two| two[0] != two[1]), "by turns");
        assert!(turned.iter().any(|yaw| *yaw < -30.0) && turned.iter().any(|yaw| *yaw > -10.0), "it follows it");
        play.goes_on(1000);
        assert_eq!(seen(&play), []);
    }

    #[test]
    fn they_look_at_the_same_thing_and_then_talk_about_it() {
        for thing in [Thing::Book, Thing::Computer] {
            let mut play = find(|m| Play::pair(m, None), |play| plays(play, thing));
            play.goes_on(1500);
            assert_eq!(seen(&play), [thing]);
            assert!(play.yaw(Own) < 0.0 && play.yaw(Guest) > 0.0);
            assert!(play.director.face(Own).1 > 5.0 && play.director.face(Guest).1 > 5.0);
            assert!(play.waits_for(|play| play.director.round.is_none()));
            play.goes_on(1500);
            assert!(play.director.line().is_some());
            assert_eq!(seen(&play), [thing], "it is still there");
        }
    }

    #[test]
    fn one_looks_at_the_other_one_through_the_glass() {
        let mut play = find(|m| Play::pair(m, None), |play| plays(play, Thing::Magnifier));
        let first = play.director.round.as_ref().unwrap().first;
        let plays = play.goes_on(2500);
        assert!(plays.contains(&(first.other(), "DoubleTake")), "{plays:?}");
        assert_eq!(play.director.props(play.now())[0].seat, first as usize);
        assert_eq!(play.yaw(first), TALK * inward(first));
    }

    #[test]
    fn it_takes_its_glass_to_look_at_a_window() {
        for make in [Play::alone as fn(u128) -> Play, |mascot| Play::pair(mascot, None)] {
            let mut play = make(7);
            play.goes_on(500);
            for side in [-1.0, 1.0] {
                play.director.looks_at_window(Some(side));
                play.goes_on(1500);
                let props = play.director.props(play.now());
                let glass = props.iter().find(|prop| play.director.tells_of_look(prop)).unwrap();
                let (yaw, pitch) = play.director.face(Own);
                assert!(yaw * side > 0.0 && pitch > 0.0);
                assert!((glass.at.0 - touch::head(Own).0) * f64::from(side) > 0.0, "{:?}", glass.at);
                assert!(glass.at.0 + glass.side / 2.0 <= SIZE.0);
            }
            play.director.looks_at_window(None);
            assert!(!play.director.props(play.now()).iter().any(|prop| play.director.tells_of_look(prop)));
            play.goes_on(600);
            assert!(!seen(&play).contains(&Thing::Magnifier));
        }
    }

    #[test]
    fn what_one_has_goes_when_the_person_turns_to_it() {
        let has = |play: &Play| play.director.own_thing(Own).is_some() && play.director.common().is_none();
        for make in [Play::alone as fn(u128) -> Play, |mascot| Play::pair(mascot, None)] {
            let mut play = find(make, has);
            play.goes_on(800);
            assert!(play.director.props(play.now()).iter().any(|prop| prop.seat == Own as usize));
            play.heeds(Own);
            play.goes_on(400);
            assert!(play.director.props(play.now()).iter().all(|prop| prop.seat != Own as usize));
            assert_eq!(play.yaw(Own), 0.0);
        }
    }

    #[test]
    fn one_that_is_alone_keeps_the_ball_up_by_itself() {
        let mut play = find(Play::alone, |play| plays(play, Thing::Ball));
        play.frame = ms(20);
        play.goes_on(400);
        let mut last = play.director.props(play.now())[0].at;
        let (mut leaps, mut highest) = (0, f64::MAX);
        while play.director.round.is_some() {
            leaps += play.step().iter().filter(|(_, motion)| *motion == "LittleHop").count();
            let props = play.director.props(play.now());
            assert_eq!((props.len(), props[0].thing), (1, Thing::Ball));
            let (x, y) = props[0].at;
            assert!((0.0..SIZE.0).contains(&x) && (0.0..SIZE.1).contains(&y), "{:?}", props[0].at);
            assert!((x - last.0).hypot(y - last.1) < 24.0, "it does not jump: {last:?} {:?}", props[0].at);
            (last, highest) = (props[0].at, highest.min(y));
        }
        assert!((2..=9).contains(&leaps) && highest < touch::head(Own).1 - MEETS.1, "{leaps} {highest}");
        play.heeds(Own);
        play.goes_on(1000);
        assert_eq!(seen(&play), []);
    }

    #[test]
    fn a_game_ends_for_the_person_and_the_ball_goes() {
        let mut play = find(|m| Play::pair(m, None), |play| plays(play, Thing::Ball));
        play.heeds(Guest);
        play.goes_on(1000);
        assert_eq!((seen(&play), play.director.is_moving()), (vec![], false));
    }

    #[test]
    fn while_the_person_works_they_play_and_say_nothing() {
        let (mut had, mut played) = (0, 0);
        for mascot in 1..10 {
            let mut play = Play::pair(mascot, None);
            play.goes_on(1000);
            play.director.set_hushed(true, play.now());
            play.goes_on(20_000);
            for _ in 0..600 {
                play.goes_on(1000);
                assert_eq!(play.director.line(), None);
                played += usize::from(play.director.common().is_some());
                had += usize::from(!seen(&play).is_empty());
            }
        }
        assert!(had > 500 && played > 50, "{had} and {played}");
    }
}
