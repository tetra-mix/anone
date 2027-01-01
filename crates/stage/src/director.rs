mod air;
mod alone;
mod feels;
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
/// Degrees to the side and up or down that Ambit can turn a mascot. It refuses to draw one that is turned further.
const FARTHEST: (f32, f32) = (45.0, 15.0);
/// To the window that it stands on, when it looks at that through its glass.
const LOOKS_DOWN: (f32, f32) = (27.0, 13.0);

/// How long a mascot goes on looking at the person after the last sign of them.
const HEEDS: Duration = Duration::from_secs(20);
/// And after it was touched, or has answered something that was said to everyone.
const GLANCES: Duration = Duration::from_secs(5);
/// And when it only looks up for a moment.
const GLIMPSE: Duration = Duration::from_secs(3);
/// The other one turns a little later.
const FOLLOWS: Duration = ms(400);
/// When a guest begins to think of going home, in milliseconds before that.
const LEAVES_SOON: i64 = 3 * 60_000;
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
/// A shy one turns away from someone new, looks, turns away again, and looks.
const SHY: [(Toward, u64); 5] =
    [(Toward::Away, 4000), (Toward::Other, 1200), (Toward::Away, 5000), (Toward::Other, 1500), (Toward::Away, 6000)];
/// How long one that is asleep opens its eyes when it gets others. Nobody could choose them otherwise.
const STIRS: Duration = ms(2500);
/// From when a mascot opens its eyes for the first time until it sees where it is, and until it asks who is there.
const WAKES: Duration = ms(1800);
const ASKS: Duration = ms(5200);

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

/// A new guest is behind the own mascot at first, looks out, and then takes its place.
/// In logical pixels.
const HIDDEN: f64 = 84.0;
const LOOKS_OUT: Duration = ms(600);
const STEPS_OUT: Duration = ms(700);

/// How far each of two who like each other sits from its place, towards the other one, and the others away from it.
const NEARER: f64 = 14.0;
/// Logical pixels in a second, when that changes.
const SHUFFLES: f64 = 20.0;

/// From when it has come home, or the app has started, until it begins to tell.
const SETTLES: Duration = Duration::from_secs(8);
/// Between two things that it tells by itself, and that it is asked for.
const TELLS_ON: Duration = Duration::from_secs(60);
const TELLS_MORE: Duration = Duration::from_secs(6);
/// From when the person turns to it until it tells what it has kept for them.
const RECALLS: Duration = ms(1200);
/// From when a guest is here for the first time until it says what it is like, if it has to.
const OWNS_UP: Duration = Duration::from_secs(12);
/// How often one that is attached to the person looks at them, at most.
const GLIMPSES: Duration = Duration::from_secs(4 * 60);

/// How long it is to be seen that they have had a quarrel.
const CROSS: Duration = Duration::from_secs(8);
/// From when one sleeps until that is shown beside it.
const DEEP: Duration = Duration::from_secs(3);

/// How the one who speaks and the one who listens move, by turns.
const SPEAKS: [&str; 3] = ["LeanCloser", "PerkLittleHop", "CuriousTilt"];
const LISTENS: [&str; 2] = ["MeetingListen", "SlowNod"];

/// What it does when it begins to watch something, and when its thoughts wander off.
const WATCHES: [&str; 6] =
    ["CuriousTilt", "BlossieLookAround", "StudyFindTheMiddle", "TurnToProfile", "Squint", "RaiseABrow"];
const DREAMS: [&str; 4] = ["DriftUp", "EyesClosed", "OneEyeAtATime", "Shimmy"];
/// How one that is attached to the person looks at them.
const GREETS: [&str; 2] = ["EyeSmile", "Wink"];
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
        for place in BOTH {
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
            for place in BOTH {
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
        for place in BOTH {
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

    /// Looks for what a guest could talk about.
    fn notice_topics(&mut self, scene: &Scene, now: Instant) {
        let guest = scene.actors.iter().find(|a| a.place == Place::Guest);
        let (Some(actor), Some(_)) = (guest, &self.guest) else { return };
        let mut leaves = false;
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        if !self.farewell && actor.leaves_at.is_some_and(|at| at - clock <= LEAVES_SOON) {
            self.farewell = true;
            leaves = true;
        }
        if !leaves {
        } else if self.own.is_some() {
            self.room.happens(Place::Guest, Topic::LeavesSoon);
        } else if !self.hushed {
            self.say(Place::Guest, lines::LEAVES.into(), false, now);
        }
    }

    /// A guest that finds only the cushion.
    fn miss_the_host(&mut self, now: Instant) {
        self.beat(now, Place::Guest, "Peek");
        self.beat(now + ms(2000), Place::Guest, "LookAround");
        self.glance(Place::Guest, Toward::Other, now + ms(4500), LINGERS);
        self.busy_until = Some(now + ms(4500));
        if !self.hushed {
            self.say(Place::Guest, lines::NOBODY_HOME.into(), false, now + ms(3000));
        }
    }

    fn enter(&mut self, place: Place, entrance: Entrance, now: Instant) {
        match entrance {
            Entrance::FirstVisit | Entrance::VisitAgain if self.own.is_none() => self.miss_the_host(now),
            Entrance::Born => self.wake(place, now),
            Entrance::CameHome if self.guest.is_some() => {
                self.room.comes_home(place);
                self.room.happens(place, Topic::CameBack);
                self.beat(now, place, "PerkLittleHop");
                self.beat(now + FOLLOWS, Place::Guest, "Wave");
                self.glance(place, Toward::Other, now, GLANCES);
                self.glance(Place::Guest, Toward::Other, now + FOLLOWS, GLANCES);
                self.busy_until = Some(now + ms(2700));
            }
            Entrance::CameHome => {
                self.room.comes_home(place);
                match self.fondness {
                    // Straight to the person.
                    Fondness::Close => {
                        self.glance(place, Toward::Person, now, HEEDS);
                        if !self.still {
                            self.beat(now, place, "ComeCloser");
                            self.beat(now + ms(1900), place, "EyeSmile");
                        }
                    }
                    Fondness::Plain => {
                        self.glance(place, Toward::Person, now, GLANCES);
                        self.beat(now, place, "SlowNod");
                    }
                    Fondness::Apart => self.beat(now, place, "SlowNod"),
                }
            }
            Entrance::SetsOut => {
                self.stop_moving();
                self.busy_until = Some(now + GOES);
                if self.room.says_goodbye(place) && !self.hushed {
                    self.say(place, lines::GOODBYE.into(), false, now);
                } else {
                    self.glance(place, Toward::Away, now, GOES);
                }
            }
            Entrance::FirstVisit => {
                self.room.happens(place, Topic::FirstVisit);
                self.beat(now, place, "Peek");
                self.steps_out = (!self.still).then_some(now + LOOKS_OUT);
                if self.has(Place::Own, Habit::ShyOfStrangers) {
                    self.glances(Place::Own, now + LOOKS_OUT, &SHY);
                } else if self.heeded.is_none_or(|(heeded, _)| heeded != Place::Own) {
                    self.beat(now + LOOKS_OUT, Place::Own, "LookAround");
                }
                if self.has(place, Habit::ShyOfStrangers) {
                    self.glances(place, now + LOOKS_OUT + STEPS_OUT, &SHY);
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

    /// It opens its eyes for the first time, does the first thing that comes to it, and asks who is there.
    fn wake(&mut self, place: Place, now: Instant) {
        let Some(temper) = self.room.mind(place).map(|mind| mind.traits.temper()) else { return };
        use Toward::{Away, Person, Up};
        // What it looks at, and what it does then.
        let (ways, motions): (Ways, &[(u64, &'static str)]) = match temper {
            Temper::Outgoing => (&[(Person, 20_000)], &[(0, "ComeCloser"), (1900, "PerkLittleHop")]),
            Temper::Reserved => (&[(Person, 1500), (Away, 2200), (Person, 9000)], &[(300, "DoubleBlink")]),
            Temper::Curious => (&[(Up, 1200), (Person, 14_000)], &[(0, "LookAround"), (2200, "CuriousTilt")]),
            Temper::Warm => (&[(Person, 16_000)], &[(300, "EyeSmile"), (1900, "SlowNod")]),
            Temper::Anxious => {
                (&[(Away, 1600), (Person, 700), (Away, 1500), (Person, 5000), (Away, 2500)], &[(0, "LittleShiver")])
            }
            Temper::Proper => (&[(Person, 14_000)], &[(500, "TakeABow")]),
            Temper::Sleepy => (&[(Person, 900), (Up, 2300), (Person, 9000)], &[(900, "ChinDip"), (2300, "SlowToOpen")]),
        };
        self.glances(place, now + WAKES, ways);
        if !self.still {
            self.beat(now, place, "SlowToOpen");
            for (at, motion) in motions {
                self.beat(now + WAKES + ms(*at), place, *motion);
            }
        }
        self.busy_until = Some(now + ASKS);
        self.say(place, lines::who_is_there(temper).into(), false, now + ASKS);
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
            for place in BOTH {
                self.sign(place, Sign::Anger, now, CROSS);
            }
        }
        self.feel(now);
        self.pass_time(now);
        for place in BOTH {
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

    /// A guest with a loose tongue says so itself, before anyone has told it anything.
    fn own_up(&mut self, now: Instant) {
        let is_spoken_to = self.heeded.is_some_and(|(place, _)| place == Place::Guest);
        let waits =
            self.unseen || self.line.is_some() || self.is_read || self.is_moving() || self.hushed && !is_spoken_to;
        if waits || self.owns_up.take_if(|at| now >= *at).is_none() {
            return;
        }
        self.glance(Place::Guest, Toward::Person, now, GLANCES);
        self.say(Place::Guest, lines::LOOSE_TONGUE.into(), false, now);
    }

    /// The own mascot tells the person something of where it was, if it has a mind to and they have time.
    fn tell(&mut self, now: Instant) {
        let is_asked = self.heeded.is_some_and(|(place, _)| place == Place::Own);
        if self.unseen
            || self.tells_at.is_none_or(|at| now < at)
            || self.line.is_some()
            || self.is_read
            || self.is_moving()
            || self.typed.is_some_and(|at| now < at + TYPES)
            || self.room.is_engaged(Place::Own)
            || !is_asked && (self.hushed || self.heeded.is_some())
        {
            return;
        }
        let Some(mind) = self.room.mind(Place::Own) else { return };
        if mind.is_offended() || !is_asked && mind.activity() == Activity::Rest {
            return;
        }
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let is_due = |tale: &&Tale| {
            // One that waits to be asked has nothing against telling the rest at once.
            let is_time = if tale.asked { is_asked } else { tale.at <= clock };
            is_time && !self.known.contains(&(tale.visit_id, tale.kind))
        };
        let Some(tale) = self.tales.iter().filter(is_due).min_by_key(|tale| tale.at) else { return };
        let (told, line) = ((tale.visit_id, tale.kind), lines::tale(tale));
        self.known.push(told);
        // A message is only told when the person turns to it. Until then they know that there is one.
        if told.1 != TaleKind::Message {
            self.told.push(told);
        }
        self.glance(Place::Own, Toward::Person, now, GLANCES);
        self.say(Place::Own, line.into(), false, now);
        self.tells_at = Some(now + if is_asked { TELLS_MORE } else { TELLS_ON });
    }

    /// What the own mascot has told since the last call.
    pub fn told(&mut self) -> Vec<(uuid::Uuid, TaleKind)> {
        std::mem::take(&mut self.told)
    }

    /// One that is attached to the person looks at them now and then, and that is all.
    fn glimpse(&mut self, now: Instant) {
        if self.glimpses_at.take_if(|at| now >= *at).is_none() {
            return;
        }
        self.glimpses_at = Some(now + GLIMPSES + Duration::from_secs(40) * (self.gestures % 5) as u32);
        let is_free = self.fondness == Fondness::Close
            && !self.hushed
            && self.heeded.is_none()
            && !self.is_moving()
            && !self.room.is_engaged(Place::Own)
            && self.room.mind(Place::Own).is_some_and(|mind| !mind.is_offended() && mind.activity() != Activity::Rest);
        if is_free {
            self.glance(Place::Own, Toward::Person, now, GLIMPSE);
            if !self.still {
                let motion = self.one_of(Place::Own, &GREETS);
                self.beat(now + FOLLOWS, Place::Own, motion);
            }
        }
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
            (Some(_), Some(_)) => &BOTH,
            (None, Some(_)) => &[Place::Guest],
            _ => &[Place::Own],
        }
    }

    /// What comes a moment after something else.
    fn follow_habits(&mut self, now: Instant) {
        if self.held.is_none() && self.put_down.take_if(|at| now >= *at + PUT_DOWN).is_some() && !self.still {
            for place in BOTH {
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
                        let second = other(first);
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
                for place in BOTH {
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

    /// Whom a mascot looks at right now, if it is someone.
    fn regards(&self, place: Place) -> Option<Toward> {
        let member = self.member(place)?;
        let now = self.advanced?;
        if self.heeded.is_some_and(|(heeded, _)| heeded == place) {
            return Some(Toward::Person);
        }
        let engaged = member.engaged.filter(|from| *from <= now).map(|_| Toward::Other);
        member.glances.iter().find(|glance| glance.from <= now).map(|glance| glance.toward).or(engaged)
    }

    /// Which way a mascot looks, in degrees to the right of the picture and down.
    pub fn face(&self, place: Place) -> (f32, f32) {
        // One that sleeps lets its head hang.
        let Some(mind) = self.room.mind(place) else { return if self.dozes(place) { (6.0, 9.0) } else { (0.0, 0.0) } };
        if let Some(trip) = &self.trip {
            return (if trip.goes_right() { AHEAD } else { -AHEAD }, 0.0);
        }
        if let Some(face) = self.air.face() {
            return face;
        }
        let is_heeded = self.heeded.is_some_and(|(heeded, _)| heeded == place);
        if let Some(face) = self.face_of_touch(place) {
            return face;
        }
        if let Some(side) = self.looks_through(place) {
            return (LOOKS_DOWN.0 * side, LOOKS_DOWN.1);
        }
        if mind.is_offended() && !is_heeded {
            return (-AWAY * inward(place), 6.0);
        }
        if self.room.is_cross() && self.regards(place) != Some(Toward::Person) {
            return (-AWAY * inward(place), 2.0);
        }
        if let Some(face) = self.face_of_thing(place).or_else(|| self.face_alone(place)) {
            return face;
        }
        let gaze = self.member(place).map_or((0.0, 0.0), |member| member.gaze.at);
        let strays = |(right, down): (f32, f32)| {
            ((right + gaze.0).clamp(-FARTHEST.0, FARTHEST.0), (down + gaze.1).clamp(-FARTHEST.1, FARTHEST.1))
        };
        match (self.regards(place), mind.activity()) {
            (Some(Toward::Person), _) => (0.0, 0.0),
            (Some(Toward::Up), _) => (0.0, -12.0),
            (Some(Toward::Away), _) => (-AWAY * inward(place), 4.0),
            (Some(Toward::Other), _) => (TALK * inward(place), 0.0),
            (None, Activity::Rest) => (12.0 * mind.side(), 4.0),
            // Never quite to the front, or it would seem to watch the person.
            (None, Activity::Daydream) => strays(((18.0 + 8.0 * mind.side().abs()).copysign(mind.side()), -5.0)),
            (None, Activity::Watch | Activity::Wander | Activity::With(_)) => {
                strays(((18.0 + (WATCH - 18.0) * mind.side().abs()).copysign(mind.side()), 3.0))
            }
            (None, Activity::Beside) => strays((REST * inward(place), 0.0)),
        }
    }

    /// Whether a mascot has its eyes closed.
    pub fn dozes(&self, place: Place) -> bool {
        let stirs = |member: &Member| member.stirs.is_some_and(|until| self.advanced.is_none_or(|now| now < until));
        self.member(place).is_some_and(|member| member.asleep && !stirs(member))
            || self.room.mind(place).is_some_and(|mind| mind.activity() == Activity::Rest && !mind.is_offended())
                && self.regards(place).is_none()
                && !self.is_nodding(place)
                // What they do on the desktop says whether they sleep there.
                && !self.playing.is_on
    }

    /// How far a mascot is to the right of its place and above it, in logical pixels.
    pub fn shift(&self, place: Place, now: Instant) -> (f64, f64) {
        let part = |from: Instant, takes: Duration| {
            (now.saturating_duration_since(from).as_secs_f64() / takes.as_secs_f64()).min(1.0)
        };
        let (trembles, up) = self.member(place).map_or((0.0, 0.0), |member| member.body.shift());
        let out = if place == Place::Own { self.hiding.out } else { 0.0 };
        let near = self.nearer * f64::from(inward(place)) + trembles + out;
        if let Some(trip) = &self.trip {
            return (near + trip.shift(place, now), up);
        }
        let Some(from) = self.steps_out.filter(|_| place == Place::Guest) else { return (near, up) };
        let done = part(from, STEPS_OUT);
        (near + HIDDEN * (1.0 - done * done * (3.0 - 2.0 * done)), up)
    }

    /// Shows a sign for a moment.
    fn sign(&mut self, place: Place, sign: Sign, from: Instant, time: Duration) {
        // One that is dizzy has no mind for anything else.
        let is_dizzy = self.advanced.is_some_and(|now| self.is_dizzy(place, now)) && sign != Sign::Dizzy;
        if let Some(member) = self.seat(place).as_mut().filter(|_| !is_dizzy) {
            member.sign = Some(Shown { sign, from, until: from + time });
        }
    }

    /// Moves the bodies on, and the signs beside them.
    fn give_way(&mut self, now: Instant) {
        let went = if self.held.is_some() { self.went } else { self.air.went() };
        let (passed, still) = (self.passed, self.still);
        for place in BOTH {
            let (touched, alone) = (self.pose_of_touch(place, now), self.pose_alone(place, now));
            let felt = self.feels(place, now);
            let dozes = self.dozes(place);
            let sign = self.sign_at(place, now);
            let air = self.air.pose(now, self.member(place).map_or(0.0, |member| member.body.flurry()));
            let Some(member) = self.seat(place) else { continue };
            // One whose lids are closed already does not open them to sleep.
            let sleeps = if dozes && member.body.lids() > 0.3 { 1.0 } else { 0.0 };
            let sleeps = Pose { lids: sleeps, ..Pose::default() };
            let pose = touched.with(air).with(alone).with(felt).with(sleeps);
            member.body.advance(&pose, went, passed, still);
            if member.mark.map(|(shown, _)| shown) != sign {
                member.mark = sign.map(|sign| (sign, now));
            }
        }
        self.went = (0.0, 0.0);
    }

    fn sign_at(&self, place: Place, now: Instant) -> Option<Sign> {
        let member = self.member(place)?;
        let shown = member.sign.filter(|shown| (shown.from..shown.until).contains(&now)).map(|shown| shown.sign);
        let is_offended = self.room.mind(place).is_some_and(Mind::is_offended);
        shown
            .or_else(|| self.sign_of_touch(place, now))
            .or_else(|| self.air.sign(now, member.body.flurry()))
            .or_else(|| self.sign_alone(place, now))
            .or_else(|| is_offended.then_some(Sign::Anger))
            .or_else(|| self.dozes(place).then_some(Sign::Sleep))
    }

    /// The signs beside the heads.
    pub fn marks(&self, now: Instant) -> Vec<Mark> {
        let mark = |place| {
            let (sign, since) = self.member(place)?.mark?;
            let from = if sign == Sign::Sleep { since + DEEP } else { since };
            let frame = sign.frame(now.checked_duration_since(from)?);
            let frame = if self.still { sign.still() } else { frame };
            let (right, up) = self.shift(place, now);
            // It follows by steps, because it is painted anew each time.
            let step = |far: f64| (far / 4.0).round() as i32 * 4;
            Some(Mark { place, sign, frame, shift: (step(right), step(up)) })
        };
        BOTH.into_iter().filter_map(mark).collect()
    }

    /// How a body gives way to what is done to it.
    pub fn body(&self, place: Place) -> Body {
        self.member(place).map_or_else(Body::default, |member| member.body)
    }

    /// Whether the person carries them, or they fall or leap.
    pub fn is_off_the_ground(&self) -> bool {
        self.is_held() || self.air.is_up()
    }

    /// Whether a mascot does something of its own while nothing is asked of it. That would go against what it shows.
    pub fn is_at_ease(&self, place: Place) -> bool {
        self.held.as_ref().is_none_or(|held| held.place != place)
            && self.member(place).is_none_or(|member| member.petted.is_none() && !self.is_nodding(place))
            && self.room.mind(place).is_none_or(|mind| !mind.is_offended())
            && self.show_of(place).is_none()
            && !self.room.is_cross()
    }

    /// Whether a body swings, falls or trembles.
    pub fn gives_way(&self) -> bool {
        self.held.is_some()
            || self.is_ball_up()
            || BOTH.iter().any(|place| self.member(*place).is_some_and(|m| m.body.moves()))
    }

    /// Whether something is moving that needs more pictures than breathing does.
    pub fn is_busy(&self, now: Instant) -> bool {
        self.trip.is_some()
            || self.beats.first().is_some_and(|(at, ..)| *at <= now + ms(100))
            || self.last_beat.is_some_and(|at| now < at + MOVES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_behavior::Subject;
    use anone_core::{Actor, Cue, types::Bond};
    use uuid::Uuid;

    pub(super) struct Play {
        pub director: Director,
        pub scene: Scene,
        pub heed: Option<Heed>,
        pub still: bool,
        pub near: bool,
        pub x: f64,
        pub home: f64,
        pub start: Instant,
        pub at: Duration,
        /// From one call to the next.
        pub frame: Duration,
        heard: Vec<(Place, &'static str)>,
    }

    /// Of a motion, or of what it feels.
    fn name(gesture: Gesture) -> &'static str {
        match gesture {
            Gesture::Plays(motion) => motion,
            Gesture::Reacts(reaction, _) => format!("{reaction:?}").leak(),
        }
    }

    fn actor(place: Place, mascot: u128, entrance: Option<Entrance>) -> Actor {
        Actor {
            mascot_id: Uuid::from_u128(mascot),
            place,
            name: "ミモ".into(),
            look: None,
            nature: Default::default(),
            owner_name: None,
            leaves_at: None,
            bond: Default::default(),
            fondness: Default::default(),
            loose: false,
            thinking: false,
            asleep: false,
            mood: None,
            errand: None,
            says: None,
            cue: entrance.map(|entrance| Cue { id: 1, entrance }),
        }
    }

    impl Play {
        /// At the right end of a wide screen. The window goes along with the mascots.
        pub fn new(actors: Vec<Actor>) -> Self {
            Self {
                director: Director::default(),
                scene: Scene { actors, ..Scene::default() },
                heed: None,
                still: false,
                near: false,
                x: 1000.0,
                home: 1000.0,
                start: Instant::now(),
                at: ms(0),
                frame: ms(50),
                heard: Vec::new(),
            }
        }

        pub fn alone(mascot: u128) -> Self {
            Self::new(vec![actor(Own, mascot, None)])
        }

        pub fn pair(mascot: u128, entrance: Option<Entrance>) -> Self {
            Self::new(vec![actor(Own, mascot, None), actor(Guest, mascot + 1000, entrance)])
        }

        pub fn now(&self) -> Instant {
            self.start + self.at
        }

        /// Goes on by one picture, and returns the names of what is played and felt.
        pub fn step(&mut self) -> Vec<(Place, &'static str)> {
            let now = self.now();
            let ground = Ground { x: self.x, min: 500.0, max: 1000.0, home: self.home, ends: (0.0, 1000.0) };
            self.director.set(&self.scene, self.heed, None, self.still, now);
            self.director.set_ground(Roams::Often, Some(ground), self.near);
            let plays = self.director.advance(now).into_iter().map(|(place, gesture)| (place, name(gesture))).collect();
            self.x = self.director.x(now).unwrap_or(self.x);
            if let Some((place, line)) = self.director.line()
                && self.heard.last().is_none_or(|last| *last != (place, &*line))
            {
                self.heard.push((place, line.into_owned().leak()));
            }
            self.at += self.frame;
            plays
        }

        /// Goes on for so many milliseconds, and returns what was played.
        pub fn goes_on(&mut self, time: u64) -> Vec<(Place, &'static str)> {
            let end = self.at + ms(time);
            let mut plays = Vec::new();
            while self.at < end {
                plays.extend(self.step());
            }
            plays
        }

        /// Goes on until something is so, for an hour at most.
        pub fn waits_for(&mut self, what: impl Fn(&Self) -> bool) -> bool {
            let end = self.at + Duration::from_secs(3600);
            while self.at < end {
                self.step();
                if what(self) {
                    return true;
                }
            }
            false
        }

        pub fn heeds(&mut self, place: Place) {
            let mascot = self.scene.actors.iter().find(|a| a.place == place).unwrap().mascot_id;
            self.heed = Some(Heed { mascot, at: self.now() });
        }

        pub fn yaw(&self, place: Place) -> f32 {
            self.director.face(place).0
        }
    }

    /// Someone for whom it comes to that. Not everyone does everything.
    pub(super) fn find(make: impl Fn(u128) -> Play, what: impl Fn(&Play) -> bool + Copy) -> Play {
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
    fn a_guest_that_nobody_is_home_for_lives_as_if_it_were_home() {
        let alone = |mascot| Play::new(vec![actor(Guest, mascot, Some(Entrance::VisitAgain))]);
        let mut play = alone(1);
        play.goes_on(6000);
        assert_eq!(play.heard, [(Guest, lines::NOBODY_HOME)]);
        assert!(play.yaw(Guest) > 0.0, "it looks at the cushion");

        let mut play = find(alone, |play| play.x < 900.0);
        // Then the own one comes home, where the guest is. They greet each other, and go back together.
        play.goes_on(20_000);
        let away = play.x;
        play.scene.actors.push(actor(Own, 500, Some(Entrance::CameHome)));
        assert!(play.goes_on(1000).contains(&(Guest, "Wave")));
        assert_eq!(play.x, away);
        assert!(play.waits_for(|play| play.x == play.home));
        let meets = |mascot| {
            let mut play = alone(mascot);
            play.goes_on(20_000);
            play.scene.actors.push(actor(Own, mascot + 500, Some(Entrance::CameHome)));
            play
        };
        find(meets, |play| play.heard.contains(&(Own, "あ、来てたの？")));
    }

    #[test]
    fn a_guest_that_is_alone_says_that_it_leaves() {
        let mut play = Play::new(vec![actor(Guest, 1, None)]);
        play.scene.actors[0].leaves_at = Some(0);
        play.goes_on(3000);
        assert_eq!(play.heard, [(Guest, lines::LEAVES)]);
    }

    #[test]
    fn one_that_goes_out_says_so_or_just_goes() {
        let goes = |mascot, hushed| {
            let mut play = Play::alone(mascot);
            play.goes_on(100);
            play.director.set_hushed(hushed, play.now());
            play.scene.actors[0].cue = Some(Cue { id: 2, entrance: Entrance::SetsOut });
            play.goes_on(5000);
            assert_eq!(play.x, 1000.0);
            play.heard
        };
        let said = (1..100).filter(|mascot| goes(*mascot, false) == [(Own, lines::GOODBYE)]).count();
        assert!((20..80).contains(&said), "{said}");
        assert!((1..100).all(|mascot| goes(mascot, true).is_empty()), "nobody is to be disturbed at work");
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
        let leaves = |mascot| {
            let mut play = Play::pair(mascot, None);
            play.scene.actors[1].leaves_at = Some(0);
            play
        };
        find(leaves, |play| says(play, "そろそろ帰るね"));
    }

    #[test]
    fn what_one_says_the_other_one_answers() {
        let is_talk = |lines: &[(Place, &str)], talk: &[&str]| {
            lines.windows(talk.len()).any(|said| {
                said.iter().map(|(_, line)| line).eq(talk) && said.windows(2).all(|two| two[0].0 != two[1].0)
            })
        };
        find(
            |m| Play::pair(m, None),
            |play| (0..20).any(|count| is_talk(&play.heard, lines::of(Subject::Small(count)))),
        );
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
        play.goes_on(if play.director.has(other(speaker), Habit::Linger) { 14_000 } else { 2_000 });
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
            play.director.hear(Heard { named: None, is_question: true }, play.now());
            play.goes_on(1000);
            if let Some((place, line)) = play.director.line() {
                assert!(["さあ…", "どうだろ", "なんだろね"].contains(&&*line));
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
        play.director.disturb(play.now());
        assert_eq!(play.goes_on(3000), []);
        let mut play = find(|m| Play::pair(m, None), |play| play.director.line().is_some());
        let line = play.director.line();
        play.director.disturb(play.now());
        play.step();
        assert_eq!(play.director.line(), line);
    }

    #[test]
    fn it_dozes_and_wakes_up_for_the_person() {
        let mut play = find(Play::alone, |play| play.director.dozes(Own));
        play.heeds(Own);
        play.step();
        assert!(!play.director.dozes(Own));
        play.heed = None;
        play.step();
        if play.director.has(Own, Habit::Linger) {
            assert_eq!(play.yaw(Own), 0.0, "it still looks");
            play.goes_on(12_000);
        }
        assert!(play.director.dozes(Own), "and dozes off again");
    }

    /// The first who has a habit, or who has not.
    pub(super) fn with(habit: Habit, has: bool, make: impl Fn(u128) -> Play) -> Play {
        let plays = (1..200).map(|mascot| {
            let mut play = make(mascot);
            play.step();
            play
        });
        plays.into_iter().find(|play| play.director.has(Own, habit) == has).expect("there is one")
    }

    #[test]
    fn one_that_freezes_turns_later() {
        for freezes in [true, false] {
            let mut play = with(Habit::Freeze, freezes, Play::alone);
            play.goes_on(1000);
            play.director.touch(Own, Touch::Stroke, play.now());
            let plays = play.goes_on(500);
            assert_eq!((plays.is_empty(), play.yaw(Own) != 0.0), (freezes, freezes));
            // Whoever goes on does not keep it from turning.
            play.director.touch(Own, Touch::Stroke, play.now());
            play.goes_on(1000);
            assert_eq!(play.yaw(Own), 0.0);
        }
    }

    #[test]
    fn some_look_round_where_they_are_put() {
        for looks in [true, false] {
            let mut play = with(Habit::LookRound, looks, Play::alone);
            for _ in 0..10 {
                play.director.disturb(play.now());
                assert!(!play.goes_on(100).contains(&(Own, "LookAround")), "not while it is moved");
            }
            assert_eq!(play.goes_on(1000).contains(&(Own, "LookAround")), looks);
        }
    }

    #[test]
    fn some_look_after_a_guest_and_some_are_shy() {
        for looks in [true, false] {
            let mut play = with(Habit::LookAfter, looks, |mascot| Play::pair(mascot, None));
            play.scene.actors.pop();
            play.goes_on(500);
            assert_eq!(play.yaw(Own) == TALK * inward(Own), looks);
        }
        let mut play = with(Habit::ShyOfStrangers, true, Play::alone);
        play.scene.actors.push(actor(Guest, 2000, Some(Entrance::FirstVisit)));
        assert!(!play.goes_on(2000).contains(&(Own, "LookAround")));
        assert_eq!(play.yaw(Own), AWAY);
        play.goes_on(3000);
        assert_eq!(play.yaw(Own), -TALK, "it steals a glance");
    }

    #[test]
    fn it_sleeps_until_it_is_called_and_then_asks_who_is_there() {
        let mut firsts = std::collections::HashSet::new();
        for mascot in 1..60 {
            for still in [false, true] {
                let mut play = Play::alone(mascot);
                play.still = still;
                play.scene.actors[0].asleep = true;
                assert_eq!(play.goes_on(600_000), []);
                let look = |eyes: &str| Look {
                    version: 2,
                    character_id: "human-v1".into(),
                    parts: [("eyes".to_owned(), Some(eyes.to_owned()))].into(),
                    morphs: Default::default(),
                    materials: Default::default(),
                    accessories: Default::default(),
                };
                play.scene.actors[0].look = Some(look("eyes-big@1"));
                play.goes_on(100);
                assert!(!play.director.dozes(Own), "it shows its new eyes");
                play.goes_on(3000);
                assert!(play.director.dozes(Own) && play.heard.is_empty());
                assert_eq!(play.x, 1000.0);

                play.scene.actors[0].asleep = false;
                play.scene.actors[0].cue = Some(Cue { id: 1, entrance: Entrance::Born });
                let plays = play.goes_on(5000);
                assert!(!play.director.dozes(Own));
                assert_eq!(plays.is_empty(), still, "{plays:?}");
                assert!(play.heard.is_empty(), "it needs a moment");
                play.goes_on(3000);
                assert!(play.heard[0].1.ends_with(['？', '！']) && play.heard[0].1.contains("だれ"));
                // It is registered then, and nothing begins anew.
                play.scene.actors[0].cue = None;
                assert!(!play.goes_on(1000).contains(&(Own, "SlowToOpen")));
                firsts.insert(play.heard[0].1);
            }
        }
        assert!(firsts.len() >= 6, "{firsts:?}");
    }

    #[test]
    fn they_go_about_while_the_person_works_and_say_nothing() {
        let mut trips = 0;
        for make in [Play::alone as fn(u128) -> Play, |mascot| Play::pair(mascot, None)] {
            for mascot in 1..20 {
                let mut play = make(mascot);
                play.goes_on(1000);
                play.director.set_hushed(true, play.now());
                play.goes_on(20_000);
                play.heard.clear();
                let before = play.director.trips;
                play.goes_on(3_600_000);
                trips += play.director.trips - before;
                assert!(play.heard.is_empty(), "{:?}", play.heard);

                // It is still there for them.
                play.heeds(Own);
                assert!(play.waits_for(|play| play.yaw(Own) == 0.0));
                play.goes_on(25_000);
                play.director.set_hushed(false, play.now());
                assert!(play.goes_on(500).contains(&(Own, "SquishAndStretch")));
            }
        }
        assert!(trips > 100, "{trips}");
    }

    #[test]
    fn what_it_does_on_the_desktop_waits_for_the_person() {
        use crate::antics::Look;
        let mut play = find(Play::alone, |play| play.director.wants_to_play());
        play.director.plays(true, false);
        play.director.shows(Some(Show { lids: 1.0, sign: Some(Sign::Sleep), ..Look::Down.into() }), play.now());
        play.goes_on(3000);
        assert!(play.director.body(Own).lids() > 0.9 && play.director.face(Own) == (0.0, 14.0));
        assert_eq!(play.director.marks(play.now())[0].sign, Sign::Sleep);
        // It does not set out for anything else meanwhile.
        let trips = play.director.trips;
        play.goes_on(1_200_000);
        assert_eq!(play.director.trips, trips);
        assert!(play.director.may_play());
        play.heeds(Own);
        play.goes_on(100);
        assert!(!play.director.may_play() && play.yaw(Own) == 0.0);
        let mut pair = Play::pair(1, None);
        pair.goes_on(100);
        assert!(pair.director.may_play(), "two do it together");
        pair.director.touch(Guest, Touch::Grab, pair.now());
        assert!(!pair.director.may_play());
    }

    #[test]
    fn it_does_not_run_from_a_hand_unless_that_is_the_point() {
        let mut play = Play::alone(1);
        play.near = true;
        play.goes_on(100);
        assert!(!play.director.walks_to(700.0, play.now()));
        play.director.plays(true, true);
        assert!(play.director.walks_to(700.0, play.now()));
        play.goes_on(10_000);
        assert_eq!(play.x, 700.0);
    }

    fn tale(kind: TaleKind, asked: bool, at: i64) -> Tale {
        Tale {
            visit_id: Uuid::from_u128(9),
            kind,
            host_name: "アキ".into(),
            host_mascot_name: "ミモ".into(),
            text: None,
            asked,
            at,
        }
    }

    /// Someone who has just come home with something to tell.
    fn back(mascot: u128, tales: Vec<Tale>) -> Play {
        let mut play = Play::new(vec![actor(Own, mascot, Some(Entrance::CameHome))]);
        play.scene.tales = tales;
        play
    }

    #[test]
    fn it_tells_by_itself_or_when_it_is_asked_and_once() {
        let mut play = back(1, vec![tale(TaleKind::Played, false, 1), tale(TaleKind::HostSlept, true, 0)]);
        play.goes_on(5000);
        assert_eq!(play.heard, [], "it has only just come home");
        assert!(play.waits_for(|play| !play.heard.is_empty()));
        assert_eq!(play.heard, [(Own, "ミモと遊んだ！")]);
        let visit = Uuid::from_u128(9);
        assert_eq!(play.director.told(), [(visit, TaleKind::Played)]);
        // Nobody else has heard of it yet, and it does not tell it again.
        play.goes_on(100_000);
        assert_eq!(play.director.told(), []);
        play.heard.clear();
        play.heeds(Own);
        play.goes_on(6000);
        assert_eq!(play.heard, [(Own, "ミモ、寝てた")]);
        assert_eq!(play.director.told(), [(visit, TaleKind::HostSlept)]);
    }

    #[test]
    fn it_keeps_quiet_while_the_person_works_and_what_is_for_later() {
        let later = tale(TaleKind::Played, false, i64::MAX);
        let mut play = back(1, vec![later]);
        play.goes_on(600_000);
        play.heeds(Own);
        play.goes_on(6000);
        assert!(play.director.told().is_empty(), "it has not come back to its mind yet");

        let mut play = back(1, vec![tale(TaleKind::Played, false, 0)]);
        play.goes_on(100);
        play.director.set_hushed(true, play.now());
        play.goes_on(600_000);
        assert_eq!(play.heard, []);
        play.heeds(Own);
        play.goes_on(6000);
        assert_eq!(play.heard.len(), 1, "but it is there for them");
    }

    #[test]
    fn a_message_is_announced_and_not_read_out() {
        let message = Tale { text: Some("また来てね".into()), ..tale(TaleKind::Message, false, 0) };
        let mut play = back(1, vec![message]);
        assert!(play.waits_for(|play| !play.heard.is_empty()));
        play.goes_on(600_000);
        assert_eq!(play.heard.iter().filter(|(_, line)| *line == "アキから伝言だよ").count(), 1);
        assert_eq!(play.director.told(), [], "the person has not heard it yet");
    }

    #[test]
    fn a_new_guest_says_that_it_has_a_loose_tongue() {
        let comes = |entrance, loose| {
            let mut play = Play::new(vec![actor(Own, 1, None), actor(Guest, 2, Some(entrance))]);
            play.scene.actors[1].loose = loose;
            play
        };
        let says = |play: &Play| play.heard.iter().filter(|(_, line)| *line == lines::LOOSE_TONGUE).count();
        for (entrance, loose, times) in
            [(Entrance::FirstVisit, true, 1), (Entrance::FirstVisit, false, 0), (Entrance::VisitAgain, true, 0)]
        {
            let mut play = comes(entrance, loose);
            play.goes_on(120_000);
            assert_eq!(says(&play), times);
        }
        // Whoever wants to talk to it hears it at once.
        let mut play = comes(Entrance::FirstVisit, true);
        play.goes_on(3000);
        play.heeds(Guest);
        play.goes_on(1500);
        assert_eq!(says(&play), 1);
    }

    #[test]
    fn how_attached_it_is_shows_when_it_comes_home() {
        let comes = |fondness| {
            let mut play = back(1, Vec::new());
            play.scene.actors[0].fondness = fondness;
            let plays = play.goes_on(3000);
            (plays, play.yaw(Own) == 0.0)
        };
        assert_eq!(comes(Fondness::Close), (vec![(Own, "ComeCloser"), (Own, "EyeSmile")], true));
        assert_eq!(comes(Fondness::Plain), (vec![(Own, "SlowNod")], true));
        assert_eq!(comes(Fondness::Apart), (vec![(Own, "SlowNod")], false));

        let glimpses = |fondness| {
            let mut play = Play::alone(1);
            play.scene.actors[0].fondness = fondness;
            play.goes_on(3_600_000).iter().filter(|(_, motion)| *motion == "EyeSmile").count()
        };
        assert!((2..15).contains(&glimpses(Fondness::Close)));
        assert_eq!(glimpses(Fondness::Plain), 0);
    }

    #[test]
    fn where_they_sit_tells_how_they_get_along() {
        let gap = |bond| {
            let mut play = Play::pair(1, None);
            play.scene.actors[1].bond = bond;
            play.goes_on(5000);
            play.director.shift(Own, play.now()).0 - play.director.shift(Guest, play.now()).0
        };
        assert_eq!([Bond::Close, Bond::Plain, Bond::Distant].map(gap), [-2.0 * NEARER, 0.0, 2.0 * NEARER]);
        // After a quarrel they do not even look at each other.
        let distant = |mascot| {
            let mut play = Play::pair(mascot, None);
            play.scene.actors[1].bond = Bond::Distant;
            play
        };
        let mut play = find(distant, |play| play.director.room.is_cross());
        assert!(play.heard.last().is_some_and(|(_, line)| *line == "ふん"), "{:?}", play.heard);
        play.goes_on(10_000);
        for _ in 0..1000 {
            play.goes_on(1000);
            assert!(play.yaw(Own) >= 0.0 && play.yaw(Guest) <= 0.0);
        }
        let sorry = |mascot| {
            let mut play = Play::pair(mascot, Some(Entrance::VisitAgain));
            play.scene.actors[1].bond = Bond::MadeUp;
            play
        };
        find(sorry, |play| play.heard.contains(&(Guest, "このまえは、ごめん")));
    }

    #[test]
    fn nothing_is_made_up_for_after_a_sleep() {
        let mut play = find(|m| Play::pair(m, None), |play| play.director.is_moving());
        play.at += Duration::from_secs(3600);
        assert_eq!(play.goes_on(5000), []);
        assert_eq!(play.director.line(), None);
    }

    fn hides(play: &mut Play) {
        play.director.set_seen(false, play.now());
        play.frame = Duration::from_secs(1);
    }

    fn shows(play: &mut Play) {
        play.director.set_seen(true, play.now());
        play.frame = ms(50);
    }

    #[test]
    fn it_makes_no_difference_to_the_two_whether_they_are_seen() {
        let mut lived = Vec::new();
        for mascot in 1..=8 {
            let run = |seen| {
                let mut play = Play::pair(mascot, Some(Entrance::VisitAgain));
                play.frame = ms(200);
                play.director.set_seen(seen, play.now());
                let plays = play.goes_on(2 * 3_600_000);
                (plays, play.x, play.director.deeds(), play.heard)
            };
            let (seen, unseen) = (run(true), run(false));
            assert_eq!(seen, unseen);
            lived.extend(unseen.2.into_iter().map(|(_, deed)| deed));
        }
        assert!(lived.contains(&Deed::Chat) && lived.contains(&Deed::Play));
    }

    #[test]
    fn a_walk_that_nobody_sees_leads_somewhere() {
        let mut play = find(
            |mascot| {
                let mut play = Play::alone(mascot);
                hides(&mut play);
                play
            },
            |play| play.x < 900.0 && play.director.trip.is_none(),
        );
        let there = play.x;
        shows(&mut play);
        assert!(!play.goes_on(1000).contains(&(Own, "LittleHop")), "no hop is made again");
        assert_eq!(play.x, there);
    }

    #[test]
    fn what_is_for_the_person_waits_until_they_can_see_it() {
        let mut play = back(1, vec![tale(TaleKind::Played, false, 0)]);
        hides(&mut play);
        play.goes_on(3_600_000);
        assert_eq!((play.director.told(), play.heard.len()), (Vec::new(), 0));
        shows(&mut play);
        play.goes_on(5000);
        assert_eq!(play.director.told(), [], "they look at it first");
        assert!(play.waits_for(|play| !play.heard.is_empty()));
        assert_eq!(play.director.told().len(), 1);
    }

    #[test]
    fn an_answer_waits_for_a_while_and_not_forever() {
        let answers = |time| {
            (1..40).any(|mascot| {
                let mut play = Play::pair(mascot, None);
                play.goes_on(100);
                hides(&mut play);
                play.director.hear(Heard { named: Some(Own), is_question: true }, play.now());
                play.goes_on(time);
                let is_answer = |(_, line): &(Place, &str)| ["さあ…", "どうだろ", "なんだろね"].contains(line);
                assert!(!play.heard.iter().any(is_answer));
                shows(&mut play);
                play.goes_on(3000);
                play.heard.iter().any(is_answer)
            })
        };
        assert!(answers(20_000));
        assert!(!answers(70_000));
    }

    #[test]
    fn it_opens_its_eyes_for_the_first_time_when_someone_sees_it() {
        let mut play = Play::new(vec![actor(Own, 1, Some(Entrance::Born))]);
        hides(&mut play);
        assert!(!play.goes_on(20_000).contains(&(Own, "SlowToOpen")));
        assert_eq!(play.heard, []);
        shows(&mut play);
        assert!(play.goes_on(100).contains(&(Own, "SlowToOpen")));
        play.goes_on(8000);
        assert_eq!(play.heard.len(), 1);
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
