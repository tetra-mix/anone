use crate::{
    Heed, lines,
    speech::reading,
    trip::{Ground, Roams, Trip},
};
use anone_behavior::{Act, Activity, Around, Feeling, Heard, Room, Topic, Touch};
use anone_core::{Entrance, Place, Scene};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Degrees that a mascot turns to the other one: while they have to do with each other, and when they are just together.
const TALK: f32 = 32.0;
const REST: f32 = 14.0;
/// Degrees that a mascot turns to where it goes, to what it watches, and away from someone it has had enough of.
const AHEAD: f32 = 40.0;
const WATCH: f32 = 34.0;
const AWAY: f32 = 40.0;

/// How long a mascot goes on looking at the person after the last sign of them.
const HEEDS: Duration = Duration::from_secs(20);
/// And after it was touched, or has answered something that was said to everyone.
const GLANCES: Duration = Duration::from_secs(5);
/// The other one turns a little later.
const FOLLOWS: Duration = ms(400);
/// When a guest begins to think of going home, in milliseconds before that.
const LEAVES_SOON: i64 = 3 * 60_000;
/// Nobody was watching for so long that what was going on is over.
const MISSED: Duration = Duration::from_secs(2);
/// The longest that anything played or turned here takes.
const MOVES: Duration = Duration::from_secs(3);

/// From when a mascot turns to someone until it speaks, and between two lines.
const TURNS: Duration = ms(600);
const BREATH: Duration = ms(400);
/// From when one asks the other to play until they do.
const AGREES: Duration = ms(1500);
/// How long they stay out before they chase each other home.
const STAY_IN_GAME: Duration = Duration::from_secs(5);
/// While the person writes, nobody begins to talk. They may just as well have forgotten it.
const TYPES: Duration = Duration::from_secs(5);

/// A new guest is behind the own mascot at first, looks out, and then takes its place.
/// In logical pixels.
const HIDDEN: f64 = 84.0;
const LOOKS_OUT: Duration = ms(600);
const STEPS_OUT: Duration = ms(700);

/// How far a mascot is lifted when it is held, and how long that takes.
const LIFTED: f64 = 14.0;
const LIFTS: Duration = ms(150);

/// How the one who speaks and the one who listens move, by turns.
const SPEAKS: [&str; 3] = ["LeanCloser", "PerkLittleHop", "CuriousTilt"];
const LISTENS: [&str; 2] = ["MeetingListen", "SlowNod"];

/// Shows what the mascots do, which the [`Room`] decides, and keeps the person first: nobody walks away from them, and an
/// arrival is seen before anything else.
#[derive(Default)]
pub struct Director {
    room: Room,
    own: Option<Member>,
    guest: Option<Member>,
    /// Whom the person has to do with, and until when.
    heeded: Option<(Place, Instant)>,
    still: bool,
    /// The person has something to read, or waits for it.
    is_read: bool,
    roams: Roams,
    ground: Option<Ground>,
    /// Gestures that are due later, the next one first.
    beats: Vec<(Instant, Place, &'static str)>,
    gestures: usize,
    /// The guest has said that it leaves soon.
    farewell: bool,
    line: Option<Line>,
    /// Until when an arrival or a game takes.
    busy_until: Option<Instant>,
    trip: Option<Trip>,
    /// When the next trip begins, and whether another one follows it.
    sets_off: Option<(Instant, bool)>,
    trips: usize,
    steps_out: Option<Instant>,
    held: Option<Held>,
    typed: Option<Instant>,
    advanced: Option<Instant>,
    /// When something last began.
    last_beat: Option<Instant>,
}

struct Member {
    mascot: uuid::Uuid,
    cue: Option<u64>,
    has_pin: bool,
    /// Looks at someone for a moment, whatever else it does.
    glance: Option<(Toward, Instant)>,
    /// Since when it has turned to the other one, because they talk or play.
    engaged: Option<Instant>,
}

#[derive(Clone, Copy, PartialEq)]
enum Toward {
    Person,
    Other,
}

struct Line {
    place: Place,
    text: &'static str,
    from: Instant,
    until: Instant,
    has_answer: bool,
}

struct Held {
    place: Place,
    since: Instant,
    let_go: Option<Instant>,
}

const BOTH: [Place; 2] = [Place::Own, Place::Guest];

fn other(place: Place) -> Place {
    match place {
        Place::Own => Place::Guest,
        Place::Guest => Place::Own,
    }
}

/// Which way the other one is. The guest is on the left.
fn inward(place: Place) -> f32 {
    match place {
        Place::Own => -1.0,
        Place::Guest => 1.0,
    }
}

impl Director {
    fn member(&self, place: Place) -> Option<&Member> {
        match place {
            Place::Own => self.own.as_ref(),
            Place::Guest => self.guest.as_ref(),
        }
    }

    fn seat(&mut self, place: Place) -> &mut Option<Member> {
        match place {
            Place::Own => &mut self.own,
            Place::Guest => &mut self.guest,
        }
    }

    /// Takes in what is so at `now`. The same again changes nothing.
    pub fn set(&mut self, scene: &Scene, heed: Option<Heed>, answers: Option<Place>, still: bool, now: Instant) {
        self.still = still;
        let mut entrances = Vec::new();
        let mut changed = false;
        for place in BOTH {
            let actor = scene.actors.iter().find(|a| a.place == place);
            let seat = self.seat(place);
            if seat.as_ref().map(|m| m.mascot) != actor.map(|a| a.mascot_id) {
                *seat = actor.map(|a| Member {
                    mascot: a.mascot_id,
                    cue: None,
                    has_pin: a.pin.is_some(),
                    glance: None,
                    engaged: None,
                });
                changed = true;
            }
            if let (Some(member), Some(cue)) = (seat, actor.and_then(|a| a.cue))
                && member.cue.replace(cue.id) != Some(cue.id)
            {
                entrances.push((place, cue.entrance));
            }
            self.room.set(place, actor.map(|a| a.mascot_id));
        }
        if changed {
            self.stop_moving();
            self.busy_until = None;
            self.beats.clear();
            self.steps_out = None;
            self.line = None;
            self.held = None;
            self.farewell = false;
        }
        self.notice_topics(scene);

        // One that thinks about an answer has the person waiting for it, or reading it.
        let thinks = scene.actors.iter().find(|a| a.thinking).map(|a| a.place).or(answers);
        self.is_read = thinks.is_some();
        let thinks = thinks.map(|place| (place, now + HEEDS));
        let heed = heed.and_then(|heed| {
            let actor = scene.actors.iter().find(|a| a.mascot_id == heed.mascot)?;
            Some((actor.place, heed.at + HEEDS))
        });
        // An answer that has just come is still to be read.
        let read = self.heeded.filter(|(place, _)| heed.is_some_and(|(heeded, _)| heeded == *place));
        let heeded = [thinks, heed, read].into_iter().flatten().filter(|(_, until)| now < *until);
        let heeded = heeded.reduce(|a, b| if a.0 == b.0 && b.1 > a.1 { b } else { a });
        let before = std::mem::replace(&mut self.heeded, heeded).map(|(place, _)| place);
        if let Some((place, _)) = heeded.filter(|(place, _)| before != Some(*place)) {
            // The other one goes on with what it does, as far as that takes only one.
            self.stop_moving();
            self.beats.retain(|(_, whose, _)| *whose != place);
        }

        for (place, entrance) in entrances {
            self.enter(place, entrance, now);
        }
    }

    /// Takes in where the mascots could go. None is nowhere. `near` is when the pointer is about to reach for one.
    pub fn set_ground(&mut self, roams: Roams, ground: Option<Ground>, near: bool) {
        self.roams = roams;
        self.ground = ground.filter(|_| !self.still && !near);
        if (self.trip.is_some() || self.sets_off.is_some()) && (self.ground.is_none() || roams.pause().is_none()) {
            self.stop_moving();
        }
    }

    /// The person is about to say something to everyone.
    pub fn set_typed(&mut self, at: Option<Instant>) {
        self.typed = at;
    }

    /// The person says something to everyone here.
    pub fn hear(&mut self, heard: Heard) {
        self.room.hear(heard);
    }

    pub fn touch(&mut self, place: Place, touch: Touch, now: Instant) {
        let was_offended = self.room.mind(place).is_some_and(|mind| mind.is_offended());
        let Some(Act::Feels(_, _, feeling)) = self.room.touch(place, touch) else { return };
        let motion = match (feeling, touch) {
            (Feeling::Likes, Touch::Stroke) => "EyeSmile",
            (Feeling::Likes, Touch::Grab) => "SquishAndStretch",
            (Feeling::Notices, Touch::Stroke) => "DoubleBlink",
            (Feeling::Notices, Touch::Grab) | (Feeling::Dislikes, _) => "LittleShiver",
        };
        if touch == Touch::Grab {
            self.stop_moving();
            if feeling != Feeling::Dislikes {
                self.held = Some(Held { place, since: now, let_go: None });
            }
        }
        // Once is enough to show it. The longer someone goes on, the less there is to see.
        if !was_offended {
            self.beat(now, place, motion);
        }
        if feeling != Feeling::Dislikes {
            self.glance(place, Toward::Person, now + GLANCES);
        }
    }

    pub fn let_go(&mut self, now: Instant) {
        if let Some(held) = &mut self.held {
            held.let_go.get_or_insert(now);
        }
    }

    fn glance(&mut self, place: Place, toward: Toward, until: Instant) {
        if let Some(member) = self.seat(place) {
            member.glance = Some((toward, until));
        }
    }

    fn beat(&mut self, at: Instant, place: Place, motion: &'static str) {
        self.beats.push((at, place, motion));
        // Those of the same moment stay in the order they were given.
        self.beats.sort_by_key(|(at, ..)| *at);
    }

    /// A walk or a game ends here, with the hop that has begun.
    fn stop_moving(&mut self) {
        if let Some(trip) = &mut self.trip {
            trip.stop();
        }
        self.sets_off = None;
        self.room.stop_play();
    }

    /// Looks for what a guest could talk about.
    fn notice_topics(&mut self, scene: &Scene) {
        let guest = scene.actors.iter().find(|a| a.place == Place::Guest);
        let (Some(actor), Some(member)) = (guest, &mut self.guest) else { return };
        if std::mem::replace(&mut member.has_pin, actor.pin.is_some()) != actor.pin.is_some() && actor.pin.is_some() {
            self.room.happens(Place::Guest, Topic::Pin);
        }
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        if !self.farewell && actor.leaves_at.is_some_and(|at| at - clock <= LEAVES_SOON) {
            self.farewell = true;
            self.room.happens(Place::Guest, Topic::LeavesSoon);
        }
    }

    fn enter(&mut self, place: Place, entrance: Entrance, now: Instant) {
        match entrance {
            Entrance::CameHome => self.beat(now, place, "SlowNod"),
            Entrance::FirstVisit => {
                self.room.happens(place, Topic::FirstVisit);
                self.beat(now, place, "Peek");
                if self.own.is_some() {
                    self.steps_out = (!self.still).then_some(now + LOOKS_OUT);
                    if self.heeded.is_none_or(|(heeded, _)| heeded != Place::Own) {
                        self.beat(now + LOOKS_OUT, Place::Own, "LookAround");
                    }
                }
                self.busy_until = Some(now + LOOKS_OUT + STEPS_OUT);
            }
            Entrance::VisitAgain => {
                self.room.happens(place, Topic::VisitAgain);
                self.beat(now, place, "Wave");
                self.beat(now + ms(1900), place, "EyeSmile");
                self.busy_until = Some(now + ms(2700));
            }
        }
    }

    /// The person moves the window. A walk or a game is over, and a talk goes on.
    pub fn disturb(&mut self) {
        if self.is_moving() {
            self.beats.clear();
            self.busy_until = None;
        }
        self.stop_moving();
        self.trip = None;
    }

    fn is_moving(&self) -> bool {
        self.trip.is_some() || self.sets_off.is_some() || self.busy_until.is_some()
    }

    /// Moves on to `now`, and says who is to play what.
    pub fn advance(&mut self, now: Instant) -> Vec<(Place, &'static str)> {
        if self.advanced.replace(now).is_some_and(|before| now - before > MISSED) {
            self.beats.clear();
            self.line = None;
            self.busy_until = None;
            self.stop_moving();
            self.trip = None;
        }
        self.line.take_if(|line| now >= line.until + BREATH);
        self.busy_until.take_if(|until| now >= *until);
        self.travel(now);
        let around = Around {
            heeded: self.heeded.map(|(place, _)| place),
            is_loud: self.is_read || self.line.is_some(),
            has_answer: self.line.as_ref().is_some_and(|line| line.has_answer),
            is_moving: self.is_moving(),
            is_typing: self.typed.is_some_and(|at| now < at + TYPES),
            roams: self.roams.pause().filter(|_| self.plan(now).is_some()),
            is_away: self.ground.is_some_and(|ground| (ground.x - ground.home).abs() >= 1.0),
            is_still: self.still,
        };
        for act in self.room.advance(now, around) {
            self.show(act, now);
        }
        for place in BOTH {
            let is_engaged = self.room.is_engaged(place);
            let speaks = self.line.as_ref().is_some_and(|line| line.place == place);
            if let Some(member) = self.seat(place) {
                member.glance.take_if(|(_, until)| now >= *until);
                match is_engaged {
                    true => drop(member.engaged.get_or_insert(if speaks { now } else { now + FOLLOWS })),
                    false => member.engaged = None,
                }
            }
        }
        let due = self.beats.partition_point(|(at, ..)| *at <= now);
        let hops = self.trip.iter_mut().flat_map(|trip| trip.hops(now)).map(|place| (place, "LittleHop"));
        let mut plays: Vec<_> = hops.collect();
        let beats: Vec<_> = self.beats.drain(..due).map(|(_, place, motion)| (place, motion)).collect();
        plays.extend(beats.into_iter().filter(|(place, _)| self.member(*place).is_some()));
        if !plays.is_empty() {
            self.last_beat = Some(now);
        }
        plays
    }

    fn show(&mut self, act: Act, now: Instant) {
        self.last_beat = Some(now);
        match act {
            Act::Begins(_, Activity::Wander) => self.sets_off = Some((now, false)),
            Act::Begins(place, Activity::Watch) if !self.still => self.beat(now + TURNS, place, "CuriousTilt"),
            Act::Begins(place, Activity::Daydream) if !self.still => self.beat(now + TURNS, place, "DriftUp"),
            // It is told by where it looks, or by its eyes. A touch is shown when it happens.
            Act::Begins(..) | Act::Feels(..) => {}
            Act::Mutters(place, about) => self.say(place, lines::mutter(about), false, now),
            Act::Says(place, subject, said) => {
                let lines = lines::of(subject);
                self.say(place, lines[said.min(lines.len() - 1)], said + 1 < lines.len(), now);
            }
            Act::Answers(place, heard, count) => {
                self.glance(place, Toward::Person, now + GLANCES);
                self.say(place, lines::answer(heard, count), false, now);
            }
            Act::Nods(place) => {
                if !self.room.is_engaged(place) {
                    self.glance(place, Toward::Person, now + GLANCES);
                }
                self.gestures += 1;
                self.beat(now + TURNS + ms(500), place, LISTENS[self.gestures % LISTENS.len()]);
            }
            Act::Invites(place) => {
                self.glance(place, Toward::Other, now + GLANCES);
                self.beat(now + FOLLOWS, place, "PerkLittleHop");
            }
            Act::Declines(place) => {
                self.glance(place, Toward::Other, now + GLANCES);
                self.beat(now + AGREES, place, "ThinkingDisagreeing");
            }
            Act::Hop(first) => {
                let (from, second) = (now + AGREES, other(first));
                self.beat(from, first, "LittleHop");
                self.beat(from + ms(450), second, "LittleHop");
                self.beat(from + ms(1500), first, "EyeSmile");
                self.beat(from + ms(1800), second, "EyeSmile");
                self.busy_until = Some(from + ms(3300));
            }
            Act::Chase(_) => self.sets_off = Some((now + AGREES, true)),
        }
    }

    fn say(&mut self, place: Place, text: &'static str, has_answer: bool, now: Instant) {
        let from = now + TURNS;
        self.line = Some(Line { place, text, from, until: from + reading(text), has_answer });
        if !self.still {
            self.gestures += 1;
            self.beat(from, place, SPEAKS[self.gestures % SPEAKS.len()]);
        }
    }

    /// What a mascot says to the other one, to itself, or to a person who spoke to everyone.
    pub fn line(&self) -> Option<(Place, &'static str)> {
        let now = self.advanced?;
        let line = self.line.as_ref().filter(|line| (line.from..line.until).contains(&now))?;
        Some((line.place, line.text))
    }

    fn plan(&self, now: Instant) -> Option<Trip> {
        let places: &[Place] = if self.guest.is_some() { &BOTH } else { &[Place::Own] };
        self.own.as_ref()?;
        Trip::plan(self.ground?, places, self.trips, now)
    }

    /// Ends a trip that is over, and begins one that is due.
    fn travel(&mut self, now: Instant) {
        if self.trip.take_if(|trip| trip.is_over(now)).is_some() && self.sets_off.is_none() && self.guest.is_some() {
            for place in BOTH {
                self.beat(now + ms(500), place, "EyeSmile");
            }
        }
        if self.trip.is_none()
            && let Some((_, comes_back)) = self.sets_off.take_if(|(at, _)| *at <= now)
        {
            self.trip = self.plan(now);
            self.trips += usize::from(self.trip.is_some());
            if let Some(trip) = self.trip.as_ref().filter(|_| comes_back) {
                self.sets_off = Some((now + trip.lasts() + STAY_IN_GAME, false));
            }
        }
    }

    /// Where the window is to be, in logical pixels from the left. None while it stays where it is.
    pub fn x(&self, now: Instant) -> Option<f64> {
        self.trip.as_ref().map(|trip| trip.x(now))
    }

    /// Whom a mascot looks at right now, if it is someone.
    fn regards(&self, place: Place) -> Option<Toward> {
        let member = self.member(place)?;
        let now = self.advanced?;
        if self.heeded.is_some_and(|(heeded, _)| heeded == place) {
            return Some(Toward::Person);
        }
        let engaged = member.engaged.filter(|from| *from <= now).map(|_| Toward::Other);
        member.glance.map(|(toward, _)| toward).or(engaged)
    }

    /// Which way a mascot looks, in degrees to the right of the picture and down.
    pub fn face(&self, place: Place) -> (f32, f32) {
        let Some(mind) = self.room.mind(place) else { return (0.0, 0.0) };
        if let Some(trip) = &self.trip {
            return (if trip.goes_right() { AHEAD } else { -AHEAD }, 0.0);
        }
        let is_heeded = self.heeded.is_some_and(|(heeded, _)| heeded == place);
        if mind.is_offended() && !is_heeded {
            return (-AWAY * inward(place), 6.0);
        }
        match (self.regards(place), mind.activity()) {
            (Some(Toward::Person), _) => (0.0, 0.0),
            (Some(Toward::Other), _) => (TALK * inward(place), 0.0),
            (None, Activity::Rest) => (12.0 * mind.side(), 4.0),
            // Never quite to the front, or it would seem to watch the person.
            (None, Activity::Daydream) => ((10.0 + 8.0 * mind.side().abs()).copysign(mind.side()), -8.0),
            (None, Activity::Watch | Activity::Wander) => {
                ((16.0 + (WATCH - 16.0) * mind.side().abs()).copysign(mind.side()), 3.0)
            }
            (None, Activity::Beside) => (REST * inward(place), 0.0),
        }
    }

    /// Whether a mascot has its eyes closed.
    pub fn dozes(&self, place: Place) -> bool {
        self.room.mind(place).is_some_and(|mind| mind.activity() == Activity::Rest && !mind.is_offended())
            && self.regards(place).is_none()
    }

    /// How far a mascot is to the right of its place and above it, in logical pixels.
    pub fn shift(&self, place: Place, now: Instant) -> (f64, f64) {
        let part = |from: Instant, takes: Duration| {
            (now.saturating_duration_since(from).as_secs_f64() / takes.as_secs_f64()).min(1.0)
        };
        let up = self.held.as_ref().filter(|held| held.place == place).map_or(0.0, |held| {
            LIFTED * (part(held.since, LIFTS) - held.let_go.map_or(0.0, |at| part(at, LIFTS))).max(0.0)
        });
        if let Some(trip) = &self.trip {
            return (trip.shift(place, now), up);
        }
        let Some(from) = self.steps_out.filter(|_| place == Place::Guest) else { return (0.0, up) };
        let done = part(from, STEPS_OUT);
        (HIDDEN * (1.0 - done * done * (3.0 - 2.0 * done)), up)
    }

    /// Whether something is moving that needs more pictures than breathing does.
    pub fn is_busy(&self, now: Instant) -> bool {
        self.trip.is_some()
            || self.held.as_ref().is_some_and(|held| held.let_go.is_none_or(|at| now < at + LIFTS))
            || self.beats.first().is_some_and(|(at, ..)| *at <= now + ms(100))
            || self.last_beat.is_some_and(|at| now < at + MOVES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_core::{Actor, Cue, types::Pin};
    use uuid::Uuid;

    struct Play {
        director: Director,
        scene: Scene,
        heed: Option<Heed>,
        still: bool,
        near: bool,
        x: f64,
        start: Instant,
        at: Duration,
        heard: Vec<(Place, &'static str)>,
    }

    fn actor(place: Place, mascot: u128, entrance: Option<Entrance>) -> Actor {
        Actor {
            mascot_id: Uuid::from_u128(mascot),
            place,
            name: "ミモ".into(),
            look: None,
            owner_name: None,
            leaves_at: None,
            pin: None,
            thinking: false,
            says: None,
            cue: entrance.map(|entrance| Cue { id: 1, entrance }),
        }
    }

    impl Play {
        /// At the right end of a wide screen. The window goes along with the mascots.
        fn new(actors: Vec<Actor>) -> Self {
            Self {
                director: Director::default(),
                scene: Scene { actors, ..Scene::default() },
                heed: None,
                still: false,
                near: false,
                x: 1000.0,
                start: Instant::now(),
                at: ms(0),
                heard: Vec::new(),
            }
        }

        fn alone(mascot: u128) -> Self {
            Self::new(vec![actor(Own, mascot, None)])
        }

        fn pair(mascot: u128, entrance: Option<Entrance>) -> Self {
            Self::new(vec![actor(Own, mascot, None), actor(Guest, mascot + 1000, entrance)])
        }

        fn now(&self) -> Instant {
            self.start + self.at
        }

        fn step(&mut self) -> Vec<(Place, &'static str)> {
            let now = self.now();
            let ground = Ground { x: self.x, min: 500.0, max: 1000.0, home: 1000.0 };
            self.director.set(&self.scene, self.heed, None, self.still, now);
            self.director.set_ground(Roams::Often, Some(ground), self.near);
            let plays = self.director.advance(now);
            self.x = self.director.x(now).unwrap_or(self.x);
            let line = self.director.line();
            if line.is_some() && self.heard.last().copied() != line {
                self.heard.extend(line);
            }
            self.at += ms(50);
            plays
        }

        /// Goes on for so many milliseconds, and returns what was played.
        fn goes_on(&mut self, time: u64) -> Vec<(Place, &'static str)> {
            let end = self.at + ms(time);
            let mut plays = Vec::new();
            while self.at < end {
                plays.extend(self.step());
            }
            plays
        }

        /// Goes on until something is so, for an hour at most.
        fn waits_for(&mut self, what: impl Fn(&Self) -> bool) -> bool {
            let end = self.at + Duration::from_secs(3600);
            while self.at < end {
                self.step();
                if what(self) {
                    return true;
                }
            }
            false
        }

        fn heeds(&mut self, place: Place) {
            let mascot = self.scene.actors.iter().find(|a| a.place == place).unwrap().mascot_id;
            self.heed = Some(Heed { mascot, at: self.now() });
        }

        fn yaw(&self, place: Place) -> f32 {
            self.director.face(place).0
        }
    }

    /// Someone for whom it comes to that. Not everyone does everything.
    fn find(make: impl Fn(u128) -> Play, what: impl Fn(&Play) -> bool + Copy) -> Play {
        (1..100)
            .find_map(|mascot| {
                let mut play = make(mascot);
                play.waits_for(what).then_some(play)
            })
            .expect("nobody does it")
    }

    use Place::{Guest, Own};

    #[test]
    fn a_new_guest_steps_out_and_the_host_looks_around() {
        let mut play = Play::pair(1, Some(Entrance::FirstVisit));
        assert_eq!(play.goes_on(100), [(Guest, "Peek")]);
        assert_eq!(play.director.shift(Guest, play.now()).0, HIDDEN);
        assert_eq!(play.goes_on(2000)[0], (Own, "LookAround"));
        assert_eq!(
            (play.director.shift(Guest, play.now()), play.director.shift(Own, play.now())),
            ((0.0, 0.0), (0.0, 0.0))
        );
    }

    #[test]
    fn a_host_in_a_conversation_does_not_look_around() {
        let mut play = Play::alone(1);
        play.heeds(Own);
        play.goes_on(100);
        play.scene.actors.push(actor(Guest, 2, Some(Entrance::FirstVisit)));
        assert_eq!(play.goes_on(3000), [(Guest, "Peek")]);
        assert_eq!(play.yaw(Own), 0.0);
    }

    #[test]
    fn one_who_was_here_before_waves() {
        let mut play = Play::pair(1, Some(Entrance::VisitAgain));
        assert_eq!(play.goes_on(3000)[..2], [(Guest, "Wave"), (Guest, "EyeSmile")]);
        assert_eq!(play.director.shift(Guest, play.now()).0, 0.0);
    }

    #[test]
    fn they_talk_about_what_has_happened() {
        let says = |play: &Play, line| play.heard.contains(&(Guest, line));
        find(|m| Play::pair(m, Some(Entrance::FirstVisit)), |play| says(play, "おじゃまします"));
        let pin = |mascot| {
            let mut play = Play::pair(mascot, None);
            play.goes_on(100);
            play.scene.actors[1].pin = Some(Pin::Star);
            play
        };
        find(pin, |play| says(play, "見て、もらった！"));
        let leaves = |mascot| {
            let mut play = Play::pair(mascot, None);
            play.scene.actors[1].leaves_at = Some(0);
            play
        };
        find(leaves, |play| says(play, "そろそろ帰るね"));
    }

    #[test]
    fn only_the_one_that_is_spoken_to_turns_to_the_person() {
        let mut play = find(|m| Play::pair(m, None), |play| play.director.line().is_some());
        let (speaker, line) = play.director.line().unwrap();
        play.heeds(other(speaker));
        play.step();
        assert_eq!(play.yaw(other(speaker)), 0.0);
        assert_eq!(play.yaw(speaker), TALK * inward(speaker), "it goes on talking");
        assert_eq!(play.director.line(), Some((speaker, line)));
        // Later it has forgotten that, and goes back to what it did.
        play.goes_on(19_000);
        assert_eq!(play.yaw(other(speaker)), 0.0);
        play.goes_on(2_000);
        let watches = play.director.face(other(speaker));
        assert_ne!(watches, (0.0, 0.0));
    }

    #[test]
    fn it_looks_at_the_person_until_the_answer_is_read() {
        let mut play = Play::pair(1, None);
        play.heeds(Guest);
        play.scene.actors[1].thinking = true;
        play.goes_on(60_000);
        assert_eq!((play.yaw(Guest), play.heard.len()), (0.0, 0), "nobody talks into it");
        play.scene.actors[1].thinking = false;
        play.goes_on(15_000);
        assert_eq!(play.yaw(Guest), 0.0);
        // The chat is closed.
        play.heed = None;
        play.step();
        assert_ne!(play.director.face(Guest), (0.0, 0.0));
    }

    #[test]
    fn who_answers_the_person_looks_at_them() {
        let mut both = 0;
        for mascot in 1..40 {
            let mut play = Play::pair(mascot, None);
            play.goes_on(20_000);
            play.heard.clear();
            play.director.hear(Heard { named: None, is_question: true });
            play.goes_on(1000);
            if let Some((place, line)) = play.director.line() {
                assert!(["さあ…", "どうだろ", "なんだろね"].contains(&line));
                assert_eq!(play.yaw(place), 0.0);
                play.goes_on(8000);
                both += usize::from(play.heard.len() > 1);
            }
        }
        assert!(both > 0);
    }

    #[test]
    fn it_walks_somewhere_and_stays_a_while() {
        let mut play = find(Play::alone, |play| play.director.trip.is_some());
        assert_eq!(play.yaw(Own), -AHEAD);
        while play.director.trip.is_some() {
            play.step();
        }
        let there = play.x;
        assert!(there < 1000.0);
        play.goes_on(60_000);
        assert_eq!(play.x, there);
        assert!(play.waits_for(|play| play.x == 1000.0), "home again");
    }

    #[test]
    fn a_guest_and_its_host_chase_each_other_out_and_home() {
        let mut play = find(|m| Play::pair(m, None), |play| play.director.trip.is_some());
        assert!(play.yaw(Guest) < 0.0 && play.yaw(Own) < 0.0, "both look to the left");
        let mut order = Vec::new();
        let mut behind: f64 = 0.0;
        while play.director.trip.is_some() {
            order.extend(play.step());
            behind = behind.max(play.director.shift(Own, play.now()).0);
        }
        let hops: Vec<_> = order.iter().filter(|(_, motion)| *motion == "LittleHop").map(|(place, _)| *place).collect();
        assert_eq!(hops[..4], [Guest, Own, Guest, Own]);
        assert!((5.0..=23.0).contains(&behind), "still in the window: {behind}");
        assert!(play.x < 1000.0);
        play.goes_on(15_000);
        assert_eq!((play.x, play.director.is_moving()), (1000.0, false));
    }

    #[test]
    fn a_walk_stops_for_the_person() {
        for heeded in [false, true] {
            let mut play = find(Play::alone, |play| play.director.trip.is_some());
            play.goes_on(700);
            if heeded {
                play.heeds(Own)
            } else {
                play.near = true
            }
            play.goes_on(3000);
            assert_eq!(play.x, 940.0, "the hop that has begun ends");
            play.goes_on(15_000);
            assert_eq!(play.x, 940.0);
        }
    }

    #[test]
    fn a_grip_on_the_window_ends_a_game_but_not_a_talk() {
        let mut play = find(|m| Play::pair(m, None), |play| play.director.busy_until.is_some());
        play.director.disturb();
        assert_eq!(play.goes_on(3000), []);
        let mut play = find(|m| Play::pair(m, None), |play| play.director.line().is_some());
        let line = play.director.line();
        play.director.disturb();
        play.step();
        assert_eq!(play.director.line(), line);
    }

    #[test]
    fn a_touch_is_felt_and_enough_is_enough() {
        let mut play = Play::alone(1);
        play.step();
        play.director.touch(Own, Touch::Grab, play.now());
        play.goes_on(500);
        assert!(play.director.shift(Own, play.now()).1 > 0.0, "it is lifted");
        assert_eq!(play.yaw(Own), 0.0);
        play.director.let_go(play.now());
        play.goes_on(500);
        assert_eq!(play.director.shift(Own, play.now()).1, 0.0);

        while !play.director.room.mind(Own).unwrap().is_offended() {
            play.director.touch(Own, Touch::Stroke, play.now());
        }
        play.goes_on(100);
        assert_eq!(play.yaw(Own), AWAY, "away from the middle");
        play.director.touch(Own, Touch::Grab, play.now());
        assert_eq!(play.goes_on(1000), [], "nothing more to see");
        assert_eq!(play.director.shift(Own, play.now()).1, 0.0, "and it is not lifted");
        // It can still be spoken to.
        play.heeds(Own);
        play.step();
        assert_eq!(play.yaw(Own), 0.0);
    }

    #[test]
    fn it_dozes_and_wakes_up_for_the_person() {
        let mut play = find(Play::alone, |play| play.director.dozes(Own));
        play.heeds(Own);
        play.step();
        assert!(!play.director.dozes(Own));
        play.heed = None;
        play.step();
        assert!(play.director.dozes(Own), "and dozes off again");
    }

    #[test]
    fn nothing_is_made_up_for_after_a_sleep() {
        let mut play = find(|m| Play::pair(m, None), |play| play.director.is_moving());
        play.at += Duration::from_secs(3600);
        assert_eq!(play.goes_on(5000), []);
        assert_eq!(play.director.line(), None);
    }

    #[test]
    fn with_reduced_motion_nobody_hops() {
        for mascot in 1..5 {
            let mut play = Play::pair(mascot, None);
            play.still = true;
            let plays = play.goes_on(1_800_000);
            assert!(plays.iter().all(|(_, motion)| LISTENS.contains(motion)), "{plays:?}");
            assert_eq!(play.x, 1000.0);
        }
    }
}
