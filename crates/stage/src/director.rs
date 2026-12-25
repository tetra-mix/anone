use crate::{
    Heed,
    trip::{Ground, Roams, Trip},
};
use anone_core::{Entrance, Place, Scene};
use std::time::{Duration, Instant};

const fn ms(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

/// Degrees that a mascot turns to the other one: while they have to do with each other, and when they are just together.
const TALK: f32 = 32.0;
const REST: f32 = 14.0;

/// How long a mascot goes on looking at the person after the last sign of them.
const HEEDS: Duration = Duration::from_secs(20);
/// The other one looks up a little later.
const FOLLOWS: Duration = ms(400);
/// From when two are together until they first do something.
const FIRST_ACT: Duration = Duration::from_secs(30);
/// Between the acts. They take turns, so that it does not look like a clock.
const PAUSES: [Duration; 3] = [Duration::from_secs(48), Duration::from_secs(75), Duration::from_secs(61)];
/// How long they stay turned to each other after an act.
const LINGER: Duration = Duration::from_secs(12);
/// Nobody was watching for so long that what was going on is over.
const MISSED: Duration = Duration::from_secs(2);

/// The longest that anything played or turned here takes.
const MOVES: Duration = Duration::from_secs(3);

/// A new guest is behind the own mascot at first, looks out, and then takes its place.
/// In logical pixels.
const HIDDEN: f64 = 84.0;
const LOOKS_OUT: Duration = ms(600);
const STEPS_OUT: Duration = ms(700);

/// Degrees that a mascot turns to where it goes.
const AHEAD: f32 = 40.0;
/// How long the mascots stay where they went before they go home. With a guest it is a game, and quicker.
const STAY: Duration = Duration::from_secs(25);
const STAY_IN_GAME: Duration = Duration::from_secs(5);
/// When something is in the way of a trip.
const LATER: Duration = Duration::from_secs(10);

/// How the one who speaks and the one who listens move, by turns.
const SPEAKS: [&str; 3] = ["LeanCloser", "PerkLittleHop", "CuriousTilt"];
const LISTENS: [&str; 2] = ["MeetingListen", "SlowNod"];

#[derive(Clone, Copy, Debug, PartialEq)]
enum Act {
    /// Degrees towards the other mascot.
    Turn(f32),
    Play(&'static str),
}

struct Beat {
    at: Instant,
    place: Place,
    act: Act,
}

/// Decides how the mascots move, and when. What comes first: the person, then an arrival, then the two among themselves.
#[derive(Default)]
pub struct Director {
    /// Who is here, and the last cue of each.
    own: Option<Member>,
    guest: Option<Member>,
    /// Whom the person has to do with, and until when.
    heeded: Option<(Place, Instant)>,
    still: bool,
    roams: Roams,
    ground: Option<Ground>,
    /// The pointer is about to reach for a mascot.
    near: bool,
    beats: Vec<Beat>,
    /// When the next act of the two begins. None unless they are together and left alone.
    next_act: Option<Instant>,
    acts: usize,
    /// Until when the act takes.
    busy_until: Option<Instant>,
    trip: Option<Trip>,
    next_trip: Option<Instant>,
    trips: usize,
    steps_out: Option<Instant>,
    advanced: Option<Instant>,
    /// When something last began.
    last_beat: Option<Instant>,
}

struct Member {
    mascot: uuid::Uuid,
    cue: Option<u64>,
    /// Towards the other one.
    turned: f32,
}

fn other(place: Place) -> Place {
    match place {
        Place::Own => Place::Guest,
        Place::Guest => Place::Own,
    }
}

impl Director {
    fn member(&mut self, place: Place) -> &mut Option<Member> {
        match place {
            Place::Own => &mut self.own,
            Place::Guest => &mut self.guest,
        }
    }

    /// Takes in what is so at `now`. The same again changes nothing.
    pub fn set(&mut self, scene: &Scene, heed: Option<Heed>, still: bool, now: Instant) {
        self.still = still;
        let mut entrances = Vec::new();
        let mut changed = false;
        for place in [Place::Own, Place::Guest] {
            let actor = scene.actors.iter().find(|a| a.place == place);
            let member = self.member(place);
            if member.as_ref().map(|m| m.mascot) != actor.map(|a| a.mascot_id) {
                *member = actor.map(|a| Member { mascot: a.mascot_id, cue: None, turned: 0.0 });
                changed = true;
            }
            if let (Some(member), Some(cue)) = (member, actor.and_then(|a| a.cue))
                && member.cue.replace(cue.id) != Some(cue.id)
            {
                entrances.push((place, cue.entrance));
            }
        }
        if changed {
            if let Some(trip) = &mut self.trip {
                trip.stop();
            }
            self.busy_until = None;
            self.beats.clear();
            self.next_act = None;
            self.steps_out = None;
        }

        // One that thinks about an answer has the person waiting for it.
        let thinks = scene.actors.iter().find(|a| a.thinking).map(|a| (a.place, now + HEEDS));
        let heed = heed.and_then(|heed| {
            let actor = scene.actors.iter().find(|a| a.mascot_id == heed.mascot)?;
            Some((actor.place, heed.at + HEEDS))
        });
        // An answer that has just come is still to be read.
        let read = self.heeded.filter(|(place, _)| heed.is_some_and(|(heeded, _)| heeded == *place));
        let heeded = [thinks, heed, read].into_iter().flatten().filter(|(_, until)| now < *until);
        let heeded = heeded.reduce(|a, b| if a.0 == b.0 && b.1 > a.1 { b } else { a });
        let before = std::mem::replace(&mut self.heeded, heeded).map(|(place, _)| place);
        let after = heeded.map(|(place, _)| place);

        for (place, entrance) in entrances {
            self.enter(place, entrance, now);
        }
        if before != after && !changed {
            self.beats.clear();
        }
        if before != after || changed {
            self.settle(now);
        }
    }

    /// Takes in where the mascots could go. None is nowhere.
    pub fn set_ground(&mut self, roams: Roams, ground: Option<Ground>, near: bool, now: Instant) {
        if self.roams != roams || self.next_trip.is_none() {
            self.roams = roams;
            self.next_trip = roams.pause().map(|pause| now + pause);
        }
        self.ground = ground.filter(|_| !self.still);
        self.near = near;
        if (near || self.ground.is_none() || self.next_trip.is_none())
            && let Some(trip) = &mut self.trip
        {
            trip.stop();
        }
    }

    fn together(&self) -> bool {
        self.own.is_some() && self.guest.is_some()
    }

    fn beat(&mut self, at: Instant, place: Place, act: Act) {
        self.beats.push(Beat { at, place, act });
        // Beats of the same moment stay in the order they were given.
        self.beats.sort_by_key(|beat| beat.at);
    }

    /// Turns everyone to whom they have to do with now.
    fn settle(&mut self, now: Instant) {
        if let Some((place, _)) = self.heeded {
            if let Some(trip) = &mut self.trip {
                trip.stop();
            }
            self.busy_until = None;
            // An arrival goes on, but nobody turns away from the person for it.
            self.beats.retain(|beat| beat.place != place && !matches!(beat.act, Act::Turn(_)));
            self.next_act = None;
            self.beat(now, place, Act::Turn(0.0));
            self.beat(now + FOLLOWS, other(place), Act::Turn(0.0));
        } else if self.together() {
            self.rest(now);
            self.next_act = Some(now + FIRST_ACT);
        } else {
            self.beat(now, Place::Own, Act::Turn(0.0));
            self.beat(now, Place::Guest, Act::Turn(0.0));
        }
    }

    /// Half turned to each other for a while, and then to the front.
    fn rest(&mut self, from: Instant) {
        for (place, later) in [(Place::Own, Duration::ZERO), (Place::Guest, FOLLOWS)] {
            self.beat(from + later, place, Act::Turn(REST));
            if !self.still {
                self.beat(from + LINGER + later * 3, place, Act::Turn(0.0));
            }
        }
    }

    fn enter(&mut self, place: Place, entrance: Entrance, now: Instant) {
        match entrance {
            Entrance::CameHome => self.beat(now, place, Act::Play("SlowNod")),
            Entrance::FirstVisit => {
                self.beat(now, place, Act::Play("Peek"));
                if self.own.is_some() {
                    self.steps_out = (!self.still).then_some(now + LOOKS_OUT);
                    self.beat(now + LOOKS_OUT, Place::Own, Act::Play("LookAround"));
                }
            }
            Entrance::VisitAgain => {
                self.beat(now, place, Act::Play("Wave"));
                self.beat(now + ms(1900), place, Act::Play("EyeSmile"));
            }
        }
    }

    /// The person moves the window. The two stop what they were doing among themselves.
    pub fn disturb(&mut self, now: Instant) {
        self.trip = None;
        self.next_trip = self.roams.pause().map(|pause| now + pause);
        if self.next_act.is_some() {
            self.busy_until = None;
            self.beats.clear();
            self.settle(now);
        }
    }

    /// Moves on to `now`, and says who is to play what.
    pub fn advance(&mut self, now: Instant) -> Vec<(Place, &'static str)> {
        if self.advanced.replace(now).is_some_and(|before| now - before > MISSED) {
            // Only where they look is still true.
            self.beats.retain(|beat| matches!(beat.act, Act::Turn(_)));
            self.next_act = self.next_act.map(|at| at.max(now + FIRST_ACT));
            self.next_trip = self.next_trip.map(|at| at.max(now + FIRST_ACT));
            self.busy_until = None;
        }
        self.travel(now);
        if let Some(at) = self.next_act.filter(|at| *at <= now && self.trip.is_none()) {
            let lasts = if self.still { Duration::ZERO } else { self.begin(at) };
            self.busy_until = Some(at + lasts);
            self.next_act = Some(at + lasts + PAUSES[self.acts % PAUSES.len()]);
            self.acts += 1;
        }
        let due = self.beats.partition_point(|beat| beat.at <= now);
        if due > 0 {
            self.last_beat = Some(now);
        }
        let mut plays: Vec<_> =
            self.trip.iter_mut().flat_map(|trip| trip.hops(now)).map(|p| (p, "LittleHop")).collect();
        for Beat { place, act, .. } in self.beats.drain(..due).collect::<Vec<_>>() {
            match (act, self.member(place)) {
                (Act::Turn(degrees), Some(member)) => member.turned = degrees,
                (Act::Play(motion), Some(_)) => plays.push((place, motion)),
                (_, None) => {}
            }
        }
        plays
    }

    /// Ends a trip that is over, and begins one that is due.
    fn travel(&mut self, now: Instant) {
        if self.trip.as_ref().is_some_and(|trip| trip.is_over(now)) {
            self.trip = None;
            if self.heeded.is_none() {
                self.beats.clear();
                if self.together() {
                    for place in [Place::Own, Place::Guest] {
                        self.beat(now, place, Act::Turn(TALK));
                        self.beat(now + ms(500), place, Act::Play("EyeSmile"));
                    }
                    self.rest(now + ms(2500));
                    self.next_act = self.next_act.map(|at| at.max(now + FIRST_ACT));
                } else {
                    self.beat(now, Place::Own, Act::Turn(0.0));
                    self.beat(now, Place::Guest, Act::Turn(0.0));
                }
            }
        }
        if self.next_trip.is_none_or(|at| now < at) || self.trip.is_some() {
            return;
        }
        let busy = self.near
            || self.heeded.is_some()
            || self.own.is_none()
            || self.busy_until.is_some_and(|until| now < until)
            || self.beats.iter().any(|beat| matches!(beat.act, Act::Play(_)));
        let places: &[Place] = if self.guest.is_some() { &[Place::Own, Place::Guest] } else { &[Place::Own] };
        let trip = self.ground.filter(|_| !busy).and_then(|ground| {
            let trip = Trip::plan(ground, places, self.trips, now)?;
            Some((trip, (ground.x - ground.home).abs() < 1.0))
        });
        let Some((trip, leaves)) = trip else {
            self.next_trip = Some(now + LATER);
            return;
        };
        let ahead = if trip.goes_right() { AHEAD } else { -AHEAD };
        self.beats.clear();
        self.beat(now, Place::Own, Act::Turn(-ahead));
        self.beat(now, Place::Guest, Act::Turn(ahead));
        self.trips += usize::from(leaves);
        let stay = if self.guest.is_some() { STAY_IN_GAME } else { STAY };
        let pause = if leaves { Some(trip.lasts() + stay) } else { self.roams.pause() };
        self.next_trip = pause.map(|pause| now + pause);
        self.trip = Some(trip);
    }

    /// Where the window is to be, in logical pixels from the left. None while it stays where it is.
    pub fn x(&self, now: Instant) -> Option<f64> {
        self.trip.as_ref().map(|trip| trip.x(now))
    }

    /// Begins an act of the two, and says how long it takes. Play is first, and then every third time.
    fn begin(&mut self, at: Instant) -> Duration {
        let first = if self.acts.is_multiple_of(2) { Place::Guest } else { Place::Own };
        let second = other(first);
        self.beats.clear();
        self.beat(at, first, Act::Turn(TALK));
        self.beat(at + ms(350), second, Act::Turn(TALK));
        let lasts = if self.acts.is_multiple_of(3) {
            self.beat(at + ms(1200), first, Act::Play("LittleHop"));
            self.beat(at + ms(1650), second, Act::Play("LittleHop"));
            self.beat(at + ms(2700), first, Act::Play("EyeSmile"));
            self.beat(at + ms(3000), second, Act::Play("EyeSmile"));
            ms(5000)
        } else {
            // One speaks and the other listens, and then the other way round.
            for (turn, speaker) in [(0, first), (1, second)] {
                let (from, count) = (at + ms(1200) + ms(3600) * turn, self.acts + turn as usize);
                self.beat(from, speaker, Act::Play(SPEAKS[count % SPEAKS.len()]));
                self.beat(from + ms(500), other(speaker), Act::Play(LISTENS[count % LISTENS.len()]));
            }
            ms(9000)
        };
        self.rest(at + lasts);
        lasts
    }

    /// Which way a mascot looks, in degrees to the right of the picture. The guest is on the left.
    pub fn yaw(&self, place: Place) -> f32 {
        let turned = |member: &Option<Member>| member.as_ref().map_or(0.0, |m| m.turned);
        match place {
            Place::Own => -turned(&self.own),
            Place::Guest => turned(&self.guest),
        }
    }

    /// How far a mascot is to the right of its place, in logical pixels.
    pub fn shift(&self, place: Place, now: Instant) -> f64 {
        if let Some(trip) = &self.trip {
            return trip.shift(place, now);
        }
        let Some(from) = self.steps_out.filter(|_| place == Place::Guest) else { return 0.0 };
        let done = (now.saturating_duration_since(from).as_secs_f64() / STEPS_OUT.as_secs_f64()).min(1.0);
        HIDDEN * (1.0 - done * done * (3.0 - 2.0 * done))
    }

    /// Whether something is moving that needs more pictures than breathing does.
    pub fn is_busy(&self, now: Instant) -> bool {
        self.trip.is_some()
            || self.beats.first().is_some_and(|beat| beat.at <= now + ms(100))
            || self.last_beat.is_some_and(|at| now < at + MOVES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_core::{Actor, Cue};
    use uuid::Uuid;

    struct Play {
        director: Director,
        scene: Scene,
        heed: Option<Heed>,
        still: bool,
        start: Instant,
        at: Duration,
    }

    fn actor(place: Place, entrance: Option<Entrance>) -> Actor {
        Actor {
            mascot_id: Uuid::from_u128(place as u128 + 1),
            place,
            name: "ミモ".into(),
            owner_name: None,
            pin: None,
            thinking: false,
            cue: entrance.map(|entrance| Cue { id: 1, entrance }),
        }
    }

    impl Play {
        fn new(actors: Vec<Actor>) -> Self {
            let scene = Scene { actors, ..Scene::default() };
            Self { director: Director::default(), scene, heed: None, still: false, start: Instant::now(), at: ms(0) }
        }

        fn pair(entrance: Option<Entrance>) -> Self {
            Self::new(vec![actor(Place::Own, None), actor(Place::Guest, entrance)])
        }

        fn now(&self) -> Instant {
            self.start + self.at
        }

        /// Goes on until so many milliseconds after the start, and returns what was played.
        fn until(&mut self, end: u64) -> Vec<(Place, &'static str)> {
            let mut plays = Vec::new();
            while self.at <= ms(end) {
                let now = self.now();
                self.director.set(&self.scene, self.heed, self.still, now);
                plays.extend(self.director.advance(now));
                self.at += ms(50);
            }
            plays
        }

        fn heeds(&mut self, place: Place) {
            self.heed = Some(Heed { mascot: Uuid::from_u128(place as u128 + 1), at: self.now() });
        }

        fn yaws(&self) -> (f32, f32) {
            (self.director.yaw(Place::Guest), self.director.yaw(Place::Own))
        }
    }

    use Place::{Guest, Own};

    #[test]
    fn a_new_guest_steps_out_and_the_host_looks_around() {
        let mut play = Play::pair(Some(Entrance::FirstVisit));
        assert_eq!(play.until(100), [(Guest, "Peek")]);
        assert_eq!(play.director.shift(Guest, play.now()), HIDDEN);
        assert_eq!(play.until(3000), [(Own, "LookAround")]);
        assert_eq!((play.director.shift(Guest, play.now()), play.director.shift(Own, play.now())), (0.0, 0.0));
        assert_eq!(play.yaws(), (REST, -REST));
    }

    #[test]
    fn a_host_in_a_conversation_does_not_look_around() {
        let mut play = Play::new(vec![actor(Own, None)]);
        play.heeds(Own);
        play.until(100);
        play.scene.actors.push(actor(Guest, Some(Entrance::FirstVisit)));
        assert_eq!(play.until(3000), [(Guest, "Peek")]);
        assert_eq!(play.yaws(), (0.0, 0.0));
    }

    #[test]
    fn one_who_was_here_before_waves() {
        let mut play = Play::pair(Some(Entrance::VisitAgain));
        assert_eq!(play.until(3000), [(Guest, "Wave"), (Guest, "EyeSmile")]);
        assert_eq!(play.director.shift(Guest, play.now()), 0.0);
    }

    #[test]
    fn they_play_after_half_a_minute_and_talk_later() {
        let mut play = Play::pair(None);
        assert_eq!(play.until(29_900), []);
        assert_eq!(play.yaws(), (0.0, 0.0), "to the front once in a while");
        assert_eq!(play.until(32_000), [(Guest, "LittleHop"), (Own, "LittleHop")]);
        assert_eq!(play.yaws(), (TALK, -TALK));
        assert_eq!(play.until(80_000).len(), 2, "they smile");
        let talk = play.until(100_000);
        assert_eq!(talk.iter().map(|(place, _)| *place).collect::<Vec<_>>(), [Own, Guest, Guest, Own]);
    }

    #[test]
    fn both_turn_to_the_person_and_back() {
        let mut play = Play::pair(None);
        play.until(31_300);
        play.heeds(Own);
        play.until(31_500);
        assert_eq!(play.yaws(), (TALK, 0.0));
        assert_eq!(play.until(50_000), []);
        assert_eq!(play.yaws(), (0.0, 0.0));
        play.until(52_000);
        assert_eq!(play.yaws(), (REST, -REST));
        assert_eq!(play.until(80_000), [], "it takes a while until they play again");

        // The answer took longer than a look lasts, and is still to be read.
        play.heeds(Guest);
        play.scene.actors[1].thinking = true;
        play.until(140_000);
        play.scene.actors[1].thinking = false;
        play.until(155_000);
        assert_eq!(play.yaws(), (0.0, 0.0));
        // The chat is closed.
        play.heed = None;
        play.until(156_000);
        assert_eq!(play.yaws(), (REST, -REST));
    }

    impl Play {
        /// Like `until`, at the right end of a wide screen. The window goes along.
        fn roams(&mut self, end: u64, x: &mut f64, near: bool) -> Vec<(Place, &'static str)> {
            let mut plays = Vec::new();
            while self.at <= ms(end) {
                let now = self.now();
                let ground = Ground { x: *x, min: 500.0, max: 1000.0, home: 1000.0 };
                self.director.set(&self.scene, self.heed, self.still, now);
                self.director.set_ground(Roams::Often, Some(ground), near, now);
                plays.extend(self.director.advance(now));
                *x = self.director.x(now).unwrap_or(*x);
                self.at += ms(50);
            }
            plays
        }

        /// One step of the above.
        fn roams_on(&mut self, x: &mut f64) -> Vec<(Place, &'static str)> {
            self.roams(self.at.as_millis() as u64, x, false)
        }
    }

    #[test]
    fn it_hops_out_and_home_again() {
        let mut play = Play::new(vec![actor(Own, None)]);
        let mut x = 1000.0;
        assert_eq!(play.roams(74_000, &mut x, false), []);
        assert_eq!(play.roams(76_000, &mut x, false), [(Own, "LittleHop")]);
        assert_eq!(play.yaws().1, -AHEAD);
        play.roams(85_000, &mut x, false);
        assert_eq!((x, play.yaws().1), (820.0, 0.0));
        assert_eq!(play.roams(115_000, &mut x, false).len(), 3);
        assert_eq!(x, 1000.0);
    }

    #[test]
    fn a_guest_runs_ahead_and_is_chased_back() {
        let mut play = Play::pair(None);
        let mut x = 1000.0;
        while play.director.trip.is_none() {
            play.roams_on(&mut x);
        }
        assert!(play.yaws().0 < 0.0 && play.yaws().1 < 0.0, "both look to the left");
        let mut order = Vec::new();
        let mut behind: f64 = 0.0;
        while play.director.trip.is_some() {
            order.extend(play.roams_on(&mut x));
            behind = behind.max(play.director.shift(Own, play.now()));
        }
        assert_eq!(order.iter().map(|(place, _)| *place).take(4).collect::<Vec<_>>(), [Guest, Own, Guest, Own]);
        assert!((5.0..=23.0).contains(&behind), "still in the window: {behind}");
        assert_eq!(x, 820.0);
        while play.director.trip.is_none() {
            play.roams_on(&mut x);
        }
        order.clear();
        while play.director.trip.is_some() {
            order.extend(play.roams_on(&mut x));
        }
        assert_eq!(order.first(), Some(&(Own, "LittleHop")));
        assert_eq!(x, 1000.0);
    }

    #[test]
    fn it_stops_for_the_person() {
        let mut play = Play::new(vec![actor(Own, None)]);
        let mut x = 1000.0;
        assert_eq!(play.roams(76_000, &mut x, false).len(), 1);
        assert_eq!(play.roams(100_000, &mut x, true), [], "the hop that has begun ends");
        assert_eq!(x, 940.0);
        // Talked to, it stays. Later it goes home.
        play.heeds(Own);
        assert_eq!(play.roams(119_000, &mut x, false), []);
        play.roams(160_000, &mut x, false);
        assert_eq!(x, 1000.0);
    }

    #[test]
    fn it_does_not_roam_with_reduced_motion() {
        let mut play = Play::new(vec![actor(Own, None)]);
        play.still = true;
        let mut x = 1000.0;
        assert_eq!(play.roams(300_000, &mut x, false), []);
        assert_eq!(x, 1000.0);
    }

    #[test]
    fn a_grip_on_the_window_ends_the_play() {
        let mut play = Play::pair(None);
        play.until(31_000);
        play.director.disturb(play.now());
        assert_eq!(play.until(60_000), []);
    }

    #[test]
    fn nothing_is_made_up_for_after_a_sleep() {
        let mut play = Play::pair(None);
        play.until(31_000);
        play.at += Duration::from_secs(3600);
        let woke = play.at.as_millis() as u64;
        assert_eq!(play.until(woke + 20_000), []);
    }

    #[test]
    fn with_reduced_motion_they_only_look_at_each_other() {
        let mut play = Play::pair(None);
        play.still = true;
        assert_eq!(play.until(200_000), []);
        assert_eq!(play.yaws(), (REST, -REST));
    }

    #[test]
    fn alone_it_looks_ahead() {
        let mut play = Play::pair(None);
        play.until(2000);
        play.scene.actors.pop();
        assert_eq!(play.until(100_000), []);
        assert_eq!(play.yaws(), (0.0, 0.0));
    }
}
