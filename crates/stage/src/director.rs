mod air;
mod alone;
mod arrives;
mod feels;
mod shows;
mod tells;
pub mod things;
mod touch;

use self::{
    air::Air,
    alone::{Gaze, Hiding, Playing},
    feels::Posed,
    things::{Round, SEATS},
    touch::{Eyed, Held, Petted},
};
use crate::{
    Heed, SIZE,
    antics::Show,
    body::{Body, Face, Manner, Pose},
    gesture::{Gesture, Reaction},
    lines,
    marks::{Mark, Sign},
    overlay::{HEAD, box_of},
    speech::reading,
    trip::{Ground, Roams, Trip},
};
use anone_behavior::{
    Act, Activity, Around, Dice, Feeling, Game, Heard, MISSED, Mind, Room, Temper, Thing, Topic, Touch, Without,
};
use anone_core::{
    Entrance, Place, Scene,
    types::{Deed, ErrandDone, Fondness, Habit, Look, Mood, Tale, TaleKind},
};
use std::{
    borrow::Cow,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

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
/// To the window that it stands on, when it looks at that through its glass.
const LOOKS_DOWN: (f32, f32) = (27.0, 13.0);
/// Degrees to the side and up or down that Ambit can turn a mascot. It refuses to draw one that is turned further.
const FARTHEST: (f32, f32) = (45.0, 15.0);

/// How long a mascot goes on looking at the person after the last sign of them.
const HEEDS: Duration = Duration::from_secs(20);
/// And after it was touched, or has answered something that was said to everyone.
const GLANCES: Duration = Duration::from_secs(5);
/// And when it only looks up for a moment.
const GLIMPSE: Duration = Duration::from_secs(3);
/// The other one turns a little later.
const FOLLOWS: Duration = ms(400);
/// A gesture that is this late no longer fits what happened.
const STALE: Duration = Duration::from_secs(2);
/// How long something that the person has said to everyone waits for the mascots to be seen again.
const HEARD: Duration = Duration::from_secs(60);
/// The longest that anything played or turned here takes.
const MOVES: Duration = Duration::from_secs(3);

/// One that freezes when it is touched turns this much later.
const FROZEN: Duration = ms(1300);
/// How long a mascot looks up for more once the hand has gone.
const LOOKS_UP: Duration = Duration::from_secs(3);
/// From when the window was last moved until a mascot looks round there.
const PUT_DOWN: Duration = ms(800);
/// How long a mascot goes on looking at someone who has turned to something else, or has left.
const LINGERS: Duration = Duration::from_secs(12);
/// How long one that is asleep opens its eyes when it gets others. Nobody could choose them otherwise.
const STIRS: Duration = ms(2500);

/// From when a mascot turns to someone until it speaks, and between two lines.
const TURNS: Duration = ms(600);
const BREATH: Duration = ms(400);
/// From when one has asked the other to play until they do, or until the other one says that it would rather not.
const AGREES: Duration = ms(500);
/// How long they stay out before they chase each other home.
const STAY_IN_GAME: Duration = Duration::from_secs(5);
/// While the person writes, nobody begins to talk. They may just as well have forgotten it.
const TYPES: Duration = Duration::from_secs(5);

/// How long a mascot that goes out is still here, at most.
const GOES: Duration = Duration::from_secs(6);

const STEPS_OUT: Duration = ms(700);

/// How far each of two who like each other sits from its place, towards the other one, and the others away from it.
const NEARER: f64 = 14.0;
/// Logical pixels in a second, when that changes.
const SHUFFLES: f64 = 20.0;

/// From when it has come home, or the app has started, until it begins to tell.
const SETTLES: Duration = Duration::from_secs(8);
/// From when the person turns to it until it tells what it has kept for them.
const RECALLS: Duration = ms(1200);
/// From when a guest is here for the first time until it says what it is like, if it has to.
const OWNS_UP: Duration = Duration::from_secs(12);
/// How often one that is attached to the person looks at them, at most.
const GLIMPSES: Duration = Duration::from_secs(4 * 60);

/// How long it is to be seen that they have had a quarrel.
const CROSS: Duration = Duration::from_secs(8);

/// How the one who speaks and the one who listens move, by turns.
const SPEAKS: [&str; 3] = ["LeanCloser", "PerkLittleHop", "CuriousTilt"];
const LISTENS: [&str; 2] = ["MeetingListen", "SlowNod"];

/// What it does when it begins to watch something, and when its thoughts wander off.
const WATCHES: [&str; 6] =
    ["CuriousTilt", "BlossieLookAround", "StudyFindTheMiddle", "TurnToProfile", "Squint", "RaiseABrow"];
const DREAMS: [&str; 4] = ["DriftUp", "EyesClosed", "OneEyeAtATime", "Shimmy"];
/// What one shows the other when they hop for fun.
const TRICKS: [&str; 3] = ["Pirouette", "Backflip", "BarrelRoll"];

/// Shows what the mascots do, which the [`Room`] decides, and keeps the person first: nobody walks away from them, and an
/// arrival is seen before anything else. It goes on when nothing of that is to be seen. Then only what is for the person
/// waits for them.
#[derive(Default)]
pub struct Director {
    room: Room,
    own: Option<Member>,
    guest: Option<Member>,
    /// Whom the person has to do with, and until when.
    heeded: Option<(Place, Instant)>,
    still: bool,
    /// Nobody can see the mascots right now.
    unseen: bool,
    /// Who opens its eyes for the first time once it is seen.
    wakes: Option<Place>,
    /// What the person has said to everyone meanwhile, and until when it can be answered.
    heard: Option<(Heard, Instant)>,
    /// The person has something to read, or waits for it.
    is_read: bool,
    roams: Roams,
    ground: Option<Ground>,
    /// Gestures that are due later, the next one first.
    beats: Vec<(Instant, Place, Gesture)>,
    gestures: usize,
    /// The guest has said that it leaves soon.
    farewell: bool,
    line: Option<Line>,
    /// What is said next, because it answers that.
    reply: Option<(Place, &'static str)>,
    /// The line before that has one that answers it.
    has_answer: bool,
    /// Until when an arrival or a game takes.
    busy_until: Option<Instant>,
    trip: Option<Trip>,
    /// When the next trip begins, and whether another one follows it.
    sets_off: Option<(Instant, bool)>,
    trips: usize,
    /// What they play with, or would like to and until when.
    round: Option<Round>,
    rounds: usize,
    offers: Option<(Place, Thing, Instant)>,
    /// The own mascot looks at a window on this side of it, 1 for the right, through its glass.
    looks: Option<f32>,
    /// What is before each of them, and between them.
    things: [things::Held; SEATS],
    steps_out: Option<Instant>,
    held: Option<Held>,
    /// Where the window is, and how far it has gone since the picture before.
    window: Option<(f64, f64)>,
    went: (f64, f64),
    /// Where the pointer is in the window, and whom it strokes.
    pointer: Option<(f64, f64)>,
    whirl: touch::Whirl,
    strokes: Option<Place>,
    /// It is about to reach for someone.
    near: bool,
    hiding: Hiding,
    air: Air,
    playing: Playing,
    typed: Option<Instant>,
    /// The person is at work.
    hushed: bool,
    without: Without,
    /// They go back as soon as they can.
    goes_home: bool,
    /// When the person last moved the window, until the mascots have looked round.
    put_down: Option<Instant>,
    began: Option<Instant>,
    advanced: Option<Instant>,
    /// Since the picture before.
    passed: Duration,
    /// How near to each other they are right now, in logical pixels from their places.
    nearer: f64,
    /// When a new guest with a loose tongue says that it has one.
    owns_up: Option<Instant>,
    /// What there is to tell, and when it may go on with that.
    tales: Vec<Tale>,
    tells_at: Option<Instant>,
    /// What was told since the last call of [`Self::told`].
    told: Vec<(uuid::Uuid, TaleKind)>,
    /// What it has told, or has begun to: whoever keeps the tales hears it a little later.
    known: Vec<(uuid::Uuid, TaleKind)>,
    fondness: Fondness,
    glimpses_at: Option<Instant>,
    /// When something last began.
    last_beat: Option<Instant>,
}

struct Member {
    mascot: uuid::Uuid,
    cue: Option<u64>,
    /// It has not been called yet, and only sleeps.
    asleep: bool,
    /// The eyes that someone has given it in its sleep, and until when it opens them to show that.
    eyes: Option<Eyes>,
    stirs: Option<Instant>,
    /// Looks at someone for a moment, whatever else it does. One after the other.
    glances: Vec<Glance>,
    petted: Option<Petted>,
    eyed: Eyed,
    /// Since when it falls asleep.
    nods: Option<Instant>,
    gaze: Gaze,
    body: Body,
    sign: Option<Shown>,
    posed: Option<Posed>,
    /// What is beside its head right now, and since when.
    mark: Option<(Sign, Instant)>,
    /// For what makes no difference to anyone else.
    dice: Dice,
    /// Since when it has turned to the other one, because they talk or play.
    engaged: Option<Instant>,
    /// When it next does something with what it has, and how often it has.
    fidgets_at: Option<Instant>,
    fidgets: usize,
    /// When it next does something for no reason.
    quirk_at: Option<Instant>,
    /// Which motion it is, the same whether someone sees it or not.
    whims: Dice,
    /// It has rested until now.
    rested: bool,
}

/// The part and the color.
type Eyes = (Option<String>, Option<String>);

fn eyes(look: &Look) -> Eyes {
    (look.parts.get("eyes").cloned().flatten(), look.materials.get("iris").map(|iris| iris.color.clone()))
}

/// A sign for a moment, whatever the mascot does.
#[derive(Clone, Copy)]
struct Shown {
    sign: Sign,
    from: Instant,
    until: Instant,
}

#[derive(Clone, Copy, PartialEq)]
enum Toward {
    Person,
    /// At the hand that has just gone.
    Up,
    Other,
    Away,
}

/// Where a mascot looks, one after the other, and for how many milliseconds.
type Ways = &'static [(Toward, u64)];

#[derive(Clone, Copy)]
struct Glance {
    toward: Toward,
    from: Instant,
    until: Instant,
}

struct Line {
    place: Place,
    text: Cow<'static, str>,
    from: Instant,
    until: Instant,
    has_answer: bool,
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

    /// What they talk about first, by its number.
    pub fn begins_with(&mut self, count: usize) {
        self.room.begins_with(count);
        self.rounds = count;
    }

    /// Takes in what is so at `now`. The same again changes nothing.
    pub fn set(&mut self, scene: &Scene, heed: Option<Heed>, answers: Option<Place>, still: bool, now: Instant) {
        self.still = still;
        let mut entrances = Vec::new();
        let mut changed = false;
        let had_guest = self.guest.is_some();
        let own = scene.actors.iter().find(|a| a.place == Place::Own);
        let own_changed = self.own.as_ref().map(|m| m.mascot) != own.map(|a| a.mascot_id);
        for place in Place::BOTH {
            let actor = scene.actors.iter().find(|a| a.place == place);
            let seat = self.seat(place);
            if seat.as_ref().map(|m| m.mascot) != actor.map(|a| a.mascot_id) {
                *seat = actor.map(|a| Member {
                    mascot: a.mascot_id,
                    cue: None,
                    asleep: a.asleep,
                    eyes: a.look.as_ref().map(eyes),
                    stirs: None,
                    glances: Vec::new(),
                    petted: None,
                    eyed: Eyed::default(),
                    nods: None,
                    gaze: Gaze::default(),
                    body: Body::default(),
                    sign: None,
                    posed: None,
                    mark: None,
                    dice: Dice::new(a.mascot_id, 7),
                    engaged: None,
                    fidgets_at: None,
                    fidgets: 0,
                    quirk_at: None,
                    whims: Dice::new(a.mascot_id, 11),
                    rested: false,
                });
                changed = true;
            }
            if let (Some(member), Some(actor)) = (seat.as_mut(), actor) {
                member.asleep = actor.asleep;
                let eyes = actor.look.as_ref().map(eyes);
                if member.eyes != eyes {
                    member.eyes = eyes;
                    member.stirs = Some(now + STIRS);
                }
            }
            if let (Some(member), Some(cue)) = (seat, actor.and_then(|a| a.cue))
                && member.cue.replace(cue.id) != Some(cue.id)
            {
                entrances.push((place, cue.entrance));
            }
            // One that nobody has called has no wishes yet.
            let is_new = self.room.set(place, actor.filter(|a| !a.asleep).map(|a| (a.mascot_id, &a.nature)));
            if let Some(mood) = actor.and_then(|a| a.mood).filter(|_| is_new) {
                self.room.recalls(place, mood);
            }
            self.room.set_errand(place, actor.and_then(|a| a.errand));
        }
        if changed {
            self.stop_moving();
            self.busy_until = None;
            self.beats.clear();
            self.steps_out = None;
            (self.line, self.reply) = (None, None);
            self.held = None;
            self.hiding = Hiding::default();
            self.farewell = false;
            self.owns_up = None;
            self.wakes = None;
        }
        if changed && self.own.is_some() && self.guest.is_some() {
            // The guest may have gone for a walk when it was alone here.
            self.goes_home = true;
        }
        if had_guest && self.guest.is_none() && self.has(Place::Own, Habit::LookAfter) {
            self.glance(Place::Own, Toward::Other, now, LINGERS);
        }
        let guest = scene.actors.iter().find(|a| a.place == Place::Guest);
        self.fondness = own.map_or(Fondness::Plain, |own| own.fondness);
        self.room.set_ties(guest.map_or_else(Default::default, |guest| guest.bond), self.fondness);
        self.tales.clone_from(&scene.tales);
        if entrances.contains(&(Place::Guest, Entrance::FirstVisit)) {
            self.owns_up = guest.filter(|guest| guest.loose).map(|_| now + OWNS_UP);
        }
        if own_changed {
            self.tells_at = self.own.is_some().then_some(now + SETTLES);
            self.glimpses_at = Some(now + GLIMPSES);
        }
        self.notice_topics(scene, now);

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
            if place == Place::Own {
                self.tells_at = Some(now + RECALLS);
            } else if let Some(at) = &mut self.owns_up {
                // The person is about to say something to it.
                *at = now;
            }
        }

        if let Some(place) = before.filter(|_| self.heeded.is_none())
            && self.has(place, Habit::Linger)
        {
            self.glance(place, Toward::Person, now, LINGERS);
        }

        for (place, entrance) in entrances {
            if entrance == Entrance::Born && self.unseen {
                self.wakes = Some(place);
            } else {
                self.enter(place, entrance, now);
            }
        }
    }

    /// Whether the mascots are to be seen. They live on when they are not.
    pub fn set_seen(&mut self, seen: bool, now: Instant) {
        let was_unseen = std::mem::replace(&mut self.unseen, !seen);
        if !seen {
            // Nobody knows what the hand does meanwhile.
            self.held = None;
            for place in Place::BOTH {
                if let Some(member) = self.seat(place) {
                    (member.petted, member.nods, member.sign) = (None, None, None);
                }
            }
        }
        if !(was_unseen && seen) {
            return;
        }
        // The person looks at them first, and then hears what there is to tell.
        if let Some(at) = &mut self.tells_at {
            *at = (*at).max(now + SETTLES);
        }
        if let Some(at) = &mut self.owns_up {
            *at = (*at).max(now + SETTLES);
        }
        if let Some(place) = self.wakes.take() {
            self.enter(place, Entrance::Born, now);
        }
        if let Some((heard, _)) = self.heard.take().filter(|(_, until)| now < *until) {
            self.room.hear(heard);
        }
    }

    /// Takes in where the mascots could go. None is nowhere. `near` is when the pointer is about to reach for one.
    pub fn set_ground(&mut self, roams: Roams, ground: Option<Ground>, near: bool) {
        (self.roams, self.near) = (roams, near);
        let ground = ground.filter(|_| !self.still && self.held.is_none());
        self.ground = ground.filter(|_| !near || self.hiding.out > 0.0 || self.playing.flees);
        self.playing.ground = ground;
        if (self.trip.is_some() || self.sets_off.is_some()) && (self.ground.is_none() || roams.pause().is_none()) {
            self.stop_moving();
        }
    }

    /// What there is not to play with here.
    pub fn set_without(&mut self, without: Without) {
        self.without = without;
    }

    /// The person is about to say something to everyone.
    pub fn set_typed(&mut self, at: Option<Instant>) {
        self.typed = at;
    }

    /// The person has begun to work, or has their hands free again. At work nobody talks to them or to anyone else.
    pub fn set_hushed(&mut self, hushed: bool, now: Instant) {
        if std::mem::replace(&mut self.hushed, hushed) == hushed {
            return;
        }
        if hushed {
            return;
        }
        for place in Place::BOTH {
            let is_up = self.room.mind(place).is_some_and(|mind| !mind.is_offended());
            if is_up && !self.still && self.heeded.is_none_or(|(heeded, _)| heeded != place) {
                self.beat(now, place, "SquishAndStretch");
            }
        }
    }

    /// The person says something to everyone here.
    pub fn hear(&mut self, heard: Heard, now: Instant) {
        if self.unseen {
            self.heard = Some((heard, now + HEARD));
        } else {
            self.room.hear(heard);
        }
    }

    fn has(&self, place: Place, habit: Habit) -> bool {
        self.room.mind(place).is_some_and(|mind| mind.has(habit))
    }

    fn glance(&mut self, place: Place, toward: Toward, from: Instant, time: Duration) {
        if let Some(member) = self.seat(place) {
            member.glances = vec![Glance { toward, from, until: from + time }];
        }
    }

    /// Looks here and there, one after the other, for so many milliseconds each.
    fn glances(&mut self, place: Place, mut from: Instant, ways: Ways) {
        let Some(member) = self.seat(place) else { return };
        member.glances.clear();
        for (toward, time) in ways {
            let until = from + ms(*time);
            member.glances.push(Glance { toward: *toward, from, until });
            from = until;
        }
    }

    /// What has happened to whom since the last call, as far as it may leave a trace.
    pub fn deeds(&mut self) -> Vec<(uuid::Uuid, Deed)> {
        self.room.deeds()
    }

    /// How they feel by now, once in a while.
    pub fn moods(&mut self) -> Vec<(uuid::Uuid, Mood)> {
        self.room.moods()
    }

    /// Who has done what it had in mind since the last call, or could not.
    pub fn errands_done(&mut self) -> Vec<(uuid::Uuid, ErrandDone)> {
        self.room.errands_done()
    }

    /// How it feels about a hand, as openly as it shows such things.
    fn react(&mut self, at: Instant, place: Place, reaction: Reaction) {
        let Some(mind) = self.room.mind(place) else { return };
        let strength = (mind.traits.expressiveness / 100.0).clamp(0.0, 1.0);
        self.beat(at, place, Gesture::Reacts(reaction, strength));
    }

    fn beat(&mut self, at: Instant, place: Place, gesture: impl Into<Gesture>) {
        self.beats.push((at, place, gesture.into()));
        // Those of the same moment stay in the order they were given.
        self.beats.sort_by_key(|(at, ..)| *at);
    }

    /// Any of them, by chance.
    fn one_of(&mut self, place: Place, motions: &[&'static str]) -> &'static str {
        let chance = self.seat(place).as_mut().map_or(0.0, |member| member.whims.up_to(motions.len() as f32));
        motions[(chance as usize).min(motions.len() - 1)]
    }

    /// A walk or a game ends here, with the hop that has begun.
    fn stop_moving(&mut self) {
        if let Some(trip) = &mut self.trip {
            trip.stop();
        }
        self.sets_off = None;
        self.round = None;
        self.offers = None;
        self.room.stop_play();
    }

    /// The person moves the window. A walk or a game is over, and a talk goes on.
    pub fn disturb(&mut self, now: Instant) {
        self.put_down = Some(now);
        // They stay where the person wants them.
        self.goes_home = false;
        if self.is_moving() {
            self.beats.clear();
            self.busy_until = None;
        }
        self.stop_moving();
        self.trip = None;
    }

    fn is_moving(&self) -> bool {
        self.trip.is_some()
            || self.sets_off.is_some()
            || self.busy_until.is_some()
            || self.round.is_some()
            || self.air.is_up()
    }

    /// Moves on to `now`, and says who is to play what.
    pub fn advance(&mut self, now: Instant) -> Vec<(Place, Gesture)> {
        let before = self.advanced.replace(now);
        self.began.get_or_insert(now);
        self.passed = before.map_or(Duration::ZERO, |before| now - before);
        if self.passed > MISSED {
            self.beats.clear();
            (self.line, self.reply) = (None, None);
            self.busy_until = None;
            self.stop_moving();
            self.trip = None;
            for member in [&mut self.own, &mut self.guest].into_iter().flatten() {
                member.quirk_at = None;
            }
        }
        if let Some(line) = self.line.take_if(|line| now >= line.until + BREATH) {
            self.has_answer = line.has_answer;
            if let Some((place, text)) = self.reply.take() {
                self.say(place, text.into(), false, now);
            }
        }
        self.busy_until.take_if(|until| now >= *until);
        self.travel(now);
        let leaps = self.play_on(now);
        self.follow_habits(now);
        self.return_home(now);
        self.own_up(now);
        self.tell(now);
        self.glimpse(now);
        self.shuffle(now);
        let around = Around {
            heeded: self.heeded.map(|(place, _)| place),
            is_loud: self.is_read || self.line.is_some(),
            has_answer: self.has_answer,
            is_moving: self.is_moving(),
            is_typing: self.typed.is_some_and(|at| now < at + TYPES),
            roams: self.roams.pause().filter(|_| !self.playing.is_on && self.plan(now).is_some()),
            is_away: self.ground.is_some_and(|ground| (ground.x - ground.home).abs() >= 1.0),
            is_still: self.still,
            is_hushed: self.hushed,
            without: self.without,
        };
        let was_cross = self.room.is_cross();
        for act in self.room.advance(now, around) {
            self.show(act, now);
        }
        if self.room.is_cross() && !was_cross {
            for place in Place::BOTH {
                self.sign(place, Sign::Anger, now, CROSS);
            }
        }
        self.feel(now);
        self.pass_time(now);
        for place in Place::BOTH {
            let is_engaged = self.room.is_engaged(place);
            let speaks = self.line.as_ref().is_some_and(|line| line.place == place);
            if let Some(member) = self.seat(place) {
                member.glances.retain(|glance| now < glance.until);
                match is_engaged {
                    true => drop(member.engaged.get_or_insert(if speaks { now } else { now + FOLLOWS })),
                    false => member.engaged = None,
                }
            }
        }
        self.give_way(now);
        self.carry(now);
        let due = self.beats.partition_point(|(at, ..)| *at <= now);
        let hops = self.trip.iter_mut().flat_map(|trip| trip.hops(now)).map(|place| (place, "LittleHop".into()));
        let mut plays: Vec<_> = hops.chain(leaps.map(|place| (place, "LittleHop".into()))).collect();
        let beats = self.beats.drain(..due).filter(|(at, ..)| now - *at <= STALE);
        let beats: Vec<_> = beats.map(|(_, place, gesture)| (place, gesture)).collect();
        plays.extend(beats.into_iter().filter(|(place, _)| self.member(*place).is_some()));
        if !plays.is_empty() {
            self.last_beat = Some(now);
        }
        plays
    }

    /// Goes home, but not away from someone who talks or listens.
    fn return_home(&mut self, now: Instant) {
        self.goes_home &= !self.still && self.roams.pause().is_some();
        let waits = self.is_moving() || self.is_read || self.line.is_some() || self.heeded.is_some();
        let Some(ground) = self.ground.filter(|_| self.goes_home && !waits) else { return };
        self.trip = Trip::to(ground.home, ground, self.walkers(), now);
        self.goes_home = self.trip.is_some();
    }

    /// Two who like each other sit closer, and those who do not sit at both ends.
    fn shuffle(&mut self, now: Instant) {
        let wanted = match self.room.is_close() {
            Some(true) => NEARER,
            Some(false) => -NEARER,
            None => 0.0,
        };
        let most = SHUFFLES * self.passed.as_secs_f64();
        let step = (wanted - self.nearer).clamp(-most, most);
        if step != 0.0 {
            self.nearer += step;
            self.last_beat = Some(now);
        }
    }

    fn walkers(&self) -> &'static [Place] {
        match (&self.own, &self.guest) {
            (Some(_), Some(_)) => &Place::BOTH,
            (None, Some(_)) => &[Place::Guest],
            _ => &[Place::Own],
        }
    }

    /// What comes a moment after something else.
    fn follow_habits(&mut self, now: Instant) {
        if self.held.is_none() && self.put_down.take_if(|at| now >= *at + PUT_DOWN).is_some() && !self.still {
            for place in Place::BOTH {
                if self.has(place, Habit::LookRound) && self.heeded.is_none_or(|(heeded, _)| heeded != place) {
                    self.beat(now, place, "LookAround");
                }
            }
        }
    }

    fn show(&mut self, act: Act, now: Instant) {
        self.last_beat = Some(now);
        if let Act::Begins(place, activity) = act {
            self.turns_to(place, activity, now);
            let rests = activity == Activity::Rest;
            let has_rested =
                self.seat(place).as_mut().is_some_and(|member| std::mem::replace(&mut member.rested, rests));
            if has_rested && !rests && !self.still {
                self.beat(now + feels::STRETCHES, place, "Unfold");
            }
        }
        match act {
            Act::Begins(_, Activity::Wander) => self.sets_off = Some((now, false)),
            Act::Begins(place, Activity::Watch) if !self.still => {
                let motion = self.one_of(place, &WATCHES);
                self.beat(now + TURNS, place, motion);
            }
            Act::Begins(place, Activity::Daydream) if !self.still => {
                let motion = self.one_of(place, &DREAMS);
                self.beat(now + TURNS, place, motion);
            }
            // It is told by where it looks, or by its eyes. A touch is shown when it happens.
            Act::Begins(..) | Act::Feels(..) => {}
            Act::Mutters(place, about) => self.say(place, lines::mutter(about).into(), false, now),
            Act::Says(place, subject, said) => {
                let lines = lines::of(subject);
                self.say(place, lines[said.min(lines.len() - 1)].into(), said + 1 < lines.len(), now);
            }
            Act::Answers(place, heard, count) => {
                self.glance(place, Toward::Person, now, GLANCES);
                self.say(place, lines::answer(heard, count).into(), false, now);
            }
            Act::Nods(place) => {
                if !self.room.is_engaged(place) {
                    self.glance(place, Toward::Person, now, GLANCES);
                }
                self.gestures += 1;
                self.beat(now + TURNS + ms(500), place, LISTENS[self.gestures % LISTENS.len()]);
            }
            Act::Invites(place, game) => {
                self.glance(place, Toward::Other, now, GLANCES);
                self.gestures += 1;
                if game == Game::Chase && !self.still {
                    // It cannot wait.
                    self.beat(now + TURNS, place, "BusyTwoLaneDash");
                }
                // At work the thing in its hands has to do.
                if !self.hushed {
                    self.say(place, lines::invite(game, self.gestures).into(), true, now);
                }
                self.offer(place, game, self.is_said(now) + AGREES);
            }
            Act::Declines(place) => {
                self.glance(place, Toward::Other, now, GLANCES);
                self.beat(self.is_said(now) + BREATH + TURNS, place, "ThinkingDisagreeing");
                self.gestures += 1;
                self.reply = (!self.hushed).then(|| (place, lines::decline(self.gestures)));
            }
            Act::Plays(first, game) => {
                let from = self.is_said(now) + AGREES;
                match game {
                    Game::Hop => {
                        let second = first.other();
                        self.beat(from, first, "LittleHop");
                        self.beat(from + ms(450), second, "LittleHop");
                        let trick = self.one_of(first, &TRICKS);
                        self.beat(from + ms(1500), first, trick);
                        self.beat(from + ms(3200), first, "EyeSmile");
                        self.beat(from + ms(3200), second, "EyeSmile");
                        self.busy_until = Some(from + ms(4700));
                    }
                    Game::Chase => self.sets_off = Some((from, true)),
                    Game::With(thing) => self.begin_round(first, thing, from),
                }
            }
        }
    }

    /// When what is being said has been said.
    fn is_said(&self, now: Instant) -> Instant {
        self.line.as_ref().map_or(now, |line| line.until)
    }

    fn say(&mut self, place: Place, text: Cow<'static, str>, has_answer: bool, now: Instant) {
        let from = now + TURNS;
        let until = from + reading(&text);
        self.line = Some(Line { place, text, from, until, has_answer });
        if !self.still {
            self.gestures += 1;
            self.beat(from, place, SPEAKS[self.gestures % SPEAKS.len()]);
        }
    }

    /// What a mascot says to the other one, to itself, to a person who spoke to everyone, or when it has something to tell.
    pub fn line(&self) -> Option<(Place, Cow<'static, str>)> {
        let now = self.advanced?;
        let line = self.line.as_ref().filter(|line| (line.from..line.until).contains(&now))?;
        Some((line.place, line.text.clone()))
    }

    fn plan(&self, now: Instant) -> Option<Trip> {
        self.own.as_ref().or(self.guest.as_ref())?;
        Trip::plan(self.ground?, self.walkers(), self.trips, now)
    }

    /// Ends a trip that is over, and begins one that is due.
    fn travel(&mut self, now: Instant) {
        if let Some(trip) = self.trip.take_if(|trip| trip.is_over(now)) {
            self.arrive(trip.goes_right(), trip.x(now), now);
            if self.sets_off.is_none() && self.walkers().len() > 1 {
                for place in Place::BOTH {
                    self.beat(now + ms(500), place, "EyeSmile");
                }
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
}

#[cfg(test)]
mod tests;
