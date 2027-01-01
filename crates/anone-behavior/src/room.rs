use crate::mind::{Activity, Chances, Feeling, Mind, Reply, STEP, Thing, Touch, Wish, Without, steps};
use anone_core::{
    Place,
    types::{Bond, Deed, Errand, ErrandDone, ErrandEnd, ErrandKind, Fondness, Mood, Nature, Pastime},
};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Time has stood still for so long that what was going on is over, as when the PC sleeps. The system may call a little late
/// while nothing of the mascots is to be seen, and that is not it.
pub const MISSED: Duration = Duration::from_secs(10);
/// After a talk they are quiet for at least this long, unless the person says something.
const QUIET: Duration = Duration::from_secs(20);
/// How often it is noted how they feel.
const FEELS: Duration = Duration::from_secs(60);
const LONGEST_TALK: usize = 6;
/// Alone, a mascot says something to itself at most this often, and twice in an hour.
const MUTTERS: Duration = Duration::from_secs(10 * 60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// How long someone has to sleep or work before a guest has seen it.
const SEEN: Duration = Duration::from_secs(5 * 60);
/// It would like to rest, but not while a friend is there. Below this energy it does.
const WORN_OUT: f32 = 35.0;
/// Out of 100 talks, for one that is neither calm nor touchy.
const fn quarrels(bond: Bond) -> f32 {
    match bond {
        Bond::Close => 0.07,
        Bond::Plain => 0.17,
        Bond::Distant => 0.4,
        // They have just had one.
        Bond::MadeUp => 0.0,
    }
}
/// For a mascot that hears its name, and for one that hears what the other one has answered already.
const NAMED: f32 = 12.0;
/// The person speaks to them, which counts for more than a chat.
const SPOKEN_TO: f32 = 14.0;
const ANSWERED: f32 = -8.0;
/// They have just played, and are not done with each other.
const JUST_PLAYED: f32 = 25.0;
/// The person is talking to it.
const HAS_COMPANY: f32 = -15.0;

/// Something that has happened, to talk about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    FirstVisit,
    VisitAgain,
    LeavesSoon,
    /// The own mascot comes home, and finds a guest there.
    CameBack,
    /// They had a quarrel, and see each other again.
    MadeUp,
    /// It begins like any other talk, and nobody wants to be the one who gives in. The number goes up each time.
    Quarrel {
        count: usize,
    },
    /// The number goes up with each game.
    Played {
        game: Game,
        count: usize,
    },
    /// What the other one has there. The number goes up each time.
    About {
        thing: Thing,
        count: usize,
    },
}

/// What the two do together.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Game {
    Hop,
    Chase,
    /// They keep the ball in the air, or look at the same thing. Whoever has the glass looks at the other one.
    With(Thing),
}

impl Game {
    pub fn pastime(self) -> Pastime {
        match self {
            Self::Hop => Pastime::Hop,
            Self::Chase => Pastime::Chase,
            Self::With(thing) => thing.pastime(),
        }
    }
}

/// What a talk of the two is about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Subject {
    Topic(Topic),
    /// Nothing much. The number goes up each time.
    Small(usize),
}

/// What is known of something that the person said to everyone here. The words themselves do not get this far.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Heard {
    pub named: Option<Place>,
    pub is_question: bool,
}

/// What someone does now, for the stage to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Begins(Place, Activity),
    /// To itself, about what it has just begun.
    Mutters(Place, Activity),
    /// To the other one. The number counts the lines of a talk from 0.
    Says(Place, Subject, usize),
    /// To the person, who spoke to everyone. The number goes up each time.
    Answers(Place, Heard, usize),
    /// Shows that it has heard, without a word.
    Nods(Place),
    Invites(Place, Game),
    Declines(Place),
    /// Both of them, and this one goes first.
    Plays(Place, Game),
    Feels(Place, Touch, Feeling),
}

/// What the stage knows and the mascots go by.
#[derive(Clone, Copy, Debug, Default)]
pub struct Around {
    /// Whom the person has to do with.
    pub heeded: Option<Place>,
    /// Something is being said, or has to be read.
    pub is_loud: bool,
    /// What was said last has a line that answers it.
    pub has_answer: bool,
    /// Someone arrives, walks or plays.
    pub is_moving: bool,
    /// The person is about to say something.
    pub is_typing: bool,
    /// The least time from one walk to the next. None when they cannot go anywhere.
    pub roams: Option<Duration>,
    /// They are not where the person has put them.
    pub is_away: bool,
    /// The person has asked the system for less motion.
    pub is_still: bool,
    /// The person is at work. Nobody begins anything that is heard or seen from afar.
    pub is_hushed: bool,
    /// What they cannot play with here. Also the magnifier while it says that one looks at what the person does.
    pub without: Without,
}

/// One or two mascots in the same place. Each decides for itself, and here is only one voice and one ground for both.
#[derive(Default)]
pub struct Room {
    own: Option<(Uuid, Mind)>,
    guest: Option<(Uuid, Mind)>,
    talk: Option<Talk>,
    plays: Option<(Place, Topic)>,
    /// Steps until they may begin to talk by themselves.
    quiet: u32,
    /// Steps since they last talked, and since one last asked the other to play.
    silent: u32,
    unplayed: u32,
    talks: usize,
    answers: usize,
    plays_begun: usize,
    last_game: Option<Game>,
    /// What someone has just been asked about.
    asks_about: Option<Thing>,
    /// What is between them, until they have talked about it, and who has brought it.
    shares: Option<(Place, Thing)>,
    bond: Bond,
    fondness: Fondness,
    /// This guest is here for the first time.
    is_new: bool,
    /// They have had a quarrel, and are done with each other for this visit.
    cross: bool,
    /// For how many steps the own mascot has slept and the person has worked, as far as this guest has seen.
    seen: [u32; 2],
    /// Steps since each of the last two times.
    muttered: [u32; 2],
    next_step: Option<Instant>,
    advanced: Option<Instant>,
    /// What has happened to someone and may leave a trace, until it is asked for.
    deeds: Vec<(Uuid, Deed)>,
    /// What each would like to do now, and the last thing that is over.
    errands: [(Option<Errand>, Option<Uuid>); 2],
    errands_done: Vec<(Uuid, ErrandDone)>,
    /// How those here feel, until it is asked for, and for how many steps that has been so.
    moods: Vec<(Uuid, Mood)>,
    felt: u32,
}

enum Talk {
    Mascots {
        subject: Subject,
        said: usize,
        speaker: Place,
        reply: Reply,
    },
    /// The person has spoken to everyone, and these have not answered yet.
    Person {
        heard: Heard,
        waiting: Vec<Place>,
        has_answer: bool,
    },
}

pub(crate) fn other(place: Place) -> Place {
    match place {
        Place::Own => Place::Guest,
        Place::Guest => Place::Own,
    }
}

const BOTH: [Place; 2] = [Place::Own, Place::Guest];

impl Room {
    fn seat(&mut self, place: Place) -> &mut Option<(Uuid, Mind)> {
        match place {
            Place::Own => &mut self.own,
            Place::Guest => &mut self.guest,
        }
    }

    pub fn mind(&self, place: Place) -> Option<&Mind> {
        let seat = match place {
            Place::Own => &self.own,
            Place::Guest => &self.guest,
        };
        seat.as_ref().map(|(_, mind)| mind)
    }

    fn mind_mut(&mut self, place: Place) -> Option<&mut Mind> {
        self.seat(place).as_mut().map(|(_, mind)| mind)
    }

    /// The one who has the place to itself.
    fn alone(&self) -> Option<Place> {
        BOTH.into_iter().find(|place| self.mind(*place).is_some() && self.mind(other(*place)).is_none())
    }

    fn is_shared(&self) -> bool {
        self.own.is_some() && self.guest.is_some()
    }

    /// Takes in who is here. Whatever two had between them ends when one goes. Says whether someone came or went.
    pub fn set(&mut self, place: Place, mascot: Option<(Uuid, &Nature)>) -> bool {
        if self.seat(place).as_ref().map(|(known, _)| *known) == mascot.map(|(mascot, _)| mascot) {
            if let (Some((_, mind)), Some((mascot, nature))) = (self.seat(place), mascot) {
                mind.grow(mascot, nature);
            }
            return false;
        }
        *self.seat(place) = mascot.map(|(mascot, nature)| (mascot, Mind::new(mascot, nature)));
        if place == Place::Guest {
            (self.is_new, self.cross, self.seen) = (false, false, [0; 2]);
        }
        self.talk = None;
        self.plays = None;
        self.shares = None;
        (self.quiet, self.silent) = (0, 0);
        self.unplayed = steps(HOUR);
        for place in BOTH {
            let shared = self.is_shared();
            if let Some(mind) = self.mind_mut(place) {
                let is_over = match mind.activity() {
                    Activity::Wander => true,
                    Activity::Beside => !shared,
                    Activity::With(Thing::Ball) => shared,
                    _ => false,
                };
                if is_over {
                    mind.begin(Activity::Watch);
                }
                if shared {
                    mind.meets_someone();
                }
            }
        }
        true
    }

    /// What they talk about first, by its number. Otherwise it would be the same after each start.
    pub fn begins_with(&mut self, count: usize) {
        (self.talks, self.plays_begun) = (count, count);
    }

    /// How the two get along, and how attached the own mascot is to the person.
    pub fn set_ties(&mut self, bond: Bond, fondness: Fondness) {
        (self.bond, self.fondness) = (bond, fondness);
    }

    /// They have had a quarrel, and keep away from each other until one goes.
    pub fn is_cross(&self) -> bool {
        self.cross && self.is_shared()
    }

    /// Whether they like to be close to each other. None is neither.
    pub fn is_close(&self) -> Option<bool> {
        match self.bond {
            _ if !self.is_shared() => None,
            _ if self.cross => Some(false),
            Bond::Close => Some(true),
            Bond::Distant => Some(false),
            Bond::Plain | Bond::MadeUp => None,
        }
    }

    /// It has just come home.
    pub fn comes_home(&mut self, place: Place) {
        if let Some(mind) = self.mind_mut(place) {
            mind.comes_home();
        }
    }

    /// How it felt before it got here.
    pub fn recalls(&mut self, place: Place, mood: Mood) {
        if let Some(mind) = self.mind_mut(place) {
            mind.recalls(mood);
        }
    }

    /// What it would like to do now. It does so when it can, and once. None: nothing, or no longer.
    pub fn set_errand(&mut self, place: Place, errand: Option<Errand>) {
        let (current, last) = &mut self.errands[place as usize];
        *current = errand.filter(|errand| *last != Some(errand.id));
    }

    /// What has come of errands since the last call, and whose they were.
    pub fn errands_done(&mut self) -> Vec<(Uuid, ErrandDone)> {
        std::mem::take(&mut self.errands_done)
    }

    /// How they feel, if that was noted since the last call.
    pub fn moods(&mut self) -> Vec<(Uuid, Mood)> {
        std::mem::take(&mut self.moods)
    }

    /// Something has happened that a mascot could mention.
    pub fn happens(&mut self, place: Place, topic: Topic) {
        self.is_new |= topic == Topic::FirstVisit;
        let is_greeting = matches!(topic, Topic::VisitAgain | Topic::CameBack);
        let topic = if is_greeting && self.bond == Bond::MadeUp { Topic::MadeUp } else { topic };
        if let Some(mind) = self.mind_mut(place) {
            mind.could_mention(topic);
        }
    }

    pub fn touch(&mut self, place: Place, touch: Touch) -> Option<Act> {
        let feeling = self.mind_mut(place)?.touched(touch);
        match (feeling, touch) {
            (Feeling::Dislikes, _) => self.leaves_trace(place, Deed::Bother),
            (_, Touch::Stroke) => self.leaves_trace(place, Deed::Stroke),
            (_, Touch::Grab) => {}
        }
        Some(Act::Feels(place, touch, feeling))
    }

    /// It was stroked for so long that it falls asleep.
    pub fn lull(&mut self, place: Place) {
        if let Some(mind) = self.mind_mut(place) {
            mind.is_lulled();
        }
    }

    /// Whether a mascot looks at the pointer that has come near, or that is still there. Ask once for each.
    pub fn notices(&mut self, place: Place, is_new: bool) -> bool {
        self.mind_mut(place).is_some_and(|mind| mind.notices(is_new))
    }

    /// A mascot takes up something of its own accord.
    fn begins(&mut self, place: Place, activity: Activity, acts: &mut Vec<Act>) {
        acts.push(Act::Begins(place, activity));
        match activity {
            Activity::Watch => self.has_fun(place, Pastime::Watch),
            Activity::Wander => self.has_fun(place, Pastime::Walk),
            Activity::With(thing) => self.has_fun(place, thing.pastime()),
            _ => {}
        }
    }

    /// A mascot does something for fun that only the stage knows of.
    pub fn has_fun(&mut self, place: Place, what: Pastime) {
        self.leaves_trace(place, Deed::Fun(what));
    }

    fn leaves_trace(&mut self, place: Place, deed: Deed) {
        let mascot = self.seat(place).as_ref().map(|(mascot, _)| *mascot);
        self.deeds.extend(mascot.map(|mascot| (mascot, deed)));
    }

    /// A mascot is about to go out. Says whether it tells the person, or just goes.
    pub fn says_goodbye(&mut self, place: Place) -> bool {
        self.talk = None;
        self.stop_play();
        self.mind_mut(place).is_some_and(Mind::says_goodbye)
    }

    /// What has happened to whom since the last call.
    pub fn deeds(&mut self) -> Vec<(Uuid, Deed)> {
        std::mem::take(&mut self.deeds)
    }

    /// The person says something to everyone here. Each of them may answer or not.
    pub fn hear(&mut self, heard: Heard) {
        let mut waiting: Vec<_> = BOTH.into_iter().filter(|place| self.mind(*place).is_some()).collect();
        let eager = |room: &Self, place: &Place| {
            let company = room.mind(*place).map_or(0.0, |mind| mind.drives.company);
            company + if heard.named == Some(*place) { 100.0 } else { 0.0 }
        };
        waiting.sort_by(|a, b| eager(self, b).total_cmp(&eager(self, a)));
        self.talk = Some(Talk::Person { heard, waiting, has_answer: false });
    }

    /// What the two are doing is broken off, for example because the window is moved. A talk goes on.
    pub fn stop_play(&mut self) {
        self.plays = None;
        if self.talk.is_none() {
            self.shares = None;
        }
        for place in BOTH {
            if let Some(mind) = self.mind_mut(place).filter(|mind| mind.activity() == Activity::Wander) {
                mind.begin(Activity::Watch);
            }
        }
    }

    /// Whether a mascot has to do with the other one right now.
    pub fn is_engaged(&self, place: Place) -> bool {
        let talks = match &self.talk {
            Some(Talk::Mascots { speaker, reply, .. }) => *speaker == place || *reply != Reply::Nothing,
            _ => false,
        };
        self.is_shared() && (talks || self.plays.is_some())
    }

    /// What they look at together, and who has brought it.
    pub fn shares(&self) -> Option<(Place, Thing)> {
        self.shares
    }

    /// Moves on to `now`, and says what someone does.
    pub fn advance(&mut self, now: Instant, around: Around) -> Vec<Act> {
        let before = self.advanced.replace(now);
        if before.is_none_or(|before| now - before > MISSED) {
            self.talk = None;
            self.stop_play();
            // One step, however long it was. Otherwise nobody would live where every call is that late.
            self.next_step = Some(if before.is_some() { now } else { now + STEP });
        }
        let mut acts = Vec::new();
        if !around.is_moving {
            let has_begun = self.end_moves(around, &mut acts);
            if around.is_hushed && matches!(self.talk, Some(Talk::Mascots { .. })) {
                self.talk = None;
            }
            if !around.is_loud && !has_begun {
                self.talk_on(around, &mut acts);
            }
            if self.talk.is_none() && self.plays.is_none() {
                self.shares = None;
            }
        }
        while let Some(at) = self.next_step.filter(|at| *at <= now) {
            self.next_step = Some(at + STEP);
            self.step(around, &mut acts);
        }
        acts
    }

    /// What was going on has come to its end. Says whether they talk about it at once.
    fn end_moves(&mut self, around: Around, acts: &mut Vec<Act>) -> bool {
        let mut has_begun = false;
        if let Some((first, topic)) = self.plays.take() {
            for place in BOTH {
                if let Some(mind) = self.mind_mut(place) {
                    mind.has_played();
                }
                self.leaves_trace(place, Deed::Play);
                if let Topic::Played { game, .. } = topic {
                    self.leaves_trace(place, Deed::Fun(game.pastime()));
                }
            }
            let is_free = self.talk.is_none()
                && !around.is_loud
                && !around.is_hushed
                && !around.is_typing
                && around.heeded.is_none();
            if is_free {
                self.say(first, Subject::Topic(topic), 0, acts);
                has_begun = true;
            } else {
                self.happens(first, topic);
            }
        }
        if let Some(place) = self.alone()
            && let Some(mind) = self.mind_mut(place).filter(|mind| mind.activity() == Activity::Wander)
        {
            let next = mind.arrives();
            acts.push(Act::Begins(place, next));
            self.mutter(Activity::Wander, acts);
        }
        has_begun
    }

    /// The next one speaks, or nobody.
    fn talk_on(&mut self, around: Around, acts: &mut Vec<Act>) {
        match self.talk.take() {
            None => {}
            Some(Talk::Mascots { subject, said, speaker, reply }) => {
                let listener = other(speaker);
                // It may have turned to the person since.
                let quarrel = matches!(subject, Subject::Topic(Topic::Quarrel { .. }));
                let reply = if quarrel { Reply::Speaks } else { reply };
                let still_there = quarrel
                    || around.heeded != Some(listener)
                    || self.mind_mut(listener).is_some_and(|mind| mind.hears(HAS_COMPANY) == Reply::Speaks);
                if reply == Reply::Speaks && around.has_answer && said < LONGEST_TALK && still_there {
                    self.say(listener, subject, said, acts);
                } else {
                    let answered = said > 1 || reply != Reply::Nothing;
                    if quarrel {
                        self.cross = true;
                        for place in BOTH {
                            self.mind_mut(place).into_iter().for_each(|mind| mind.begin(Activity::Watch));
                        }
                        self.both_lived(Deed::Quarrel);
                    } else if said > 1 {
                        self.both_lived(Deed::Chat);
                    }
                    for place in BOTH {
                        if let Some(mind) = self.mind_mut(place).filter(|_| answered || place == speaker) {
                            mind.has_talked(answered);
                        }
                    }
                    self.quiet = steps(QUIET);
                }
            }
            Some(Talk::Person { heard, mut waiting, has_answer }) => {
                if waiting.is_empty() {
                    self.quiet = steps(QUIET);
                    return;
                }
                let place = waiting.remove(0);
                let named = if heard.named == Some(place) { NAMED } else { 0.0 };
                let eager = SPOKEN_TO + named + if has_answer { ANSWERED } else { 0.0 };
                let reply = self.mind_mut(place).map_or(Reply::Nothing, |mind| mind.hears(eager));
                match reply {
                    Reply::Speaks => {
                        acts.push(Act::Answers(place, heard, self.answers));
                        self.answers += 1;
                        if let Some(mind) = self.mind_mut(place) {
                            mind.has_talked(true);
                        }
                    }
                    Reply::Nods => acts.push(Act::Nods(place)),
                    Reply::Nothing => {}
                }
                self.talk = Some(Talk::Person { heard, waiting, has_answer: has_answer || reply == Reply::Speaks });
            }
        }
    }

    fn both_lived(&mut self, deed: Deed) {
        for place in BOTH {
            self.leaves_trace(place, deed);
        }
    }

    /// Whether they get into each other's hair now. Not when they hardly know each other, and not twice.
    fn quarrels(&mut self, place: Place) -> bool {
        if self.is_new || self.cross {
            return false;
        }
        let chance = quarrels(self.bond);
        self.mind_mut(place).is_some_and(|mind| mind.picks_a_quarrel(chance))
    }

    /// What a guest sees of the home it is in. Once is enough, and nobody is told when.
    fn look_round(&mut self, is_hushed: bool) {
        if self.guest.is_none() {
            return;
        }
        let sleeps = self.mind(Place::Own).is_some_and(|mind| mind.activity() == Activity::Rest);
        for (i, (is_so, deed)) in [(sleeps, Deed::Nap), (is_hushed, Deed::Busy)].into_iter().enumerate() {
            let count = &mut self.seen[i];
            if *count < steps(SEEN) {
                *count = if is_so { *count + 1 } else { 0 };
                if *count == steps(SEEN) {
                    self.leaves_trace(Place::Guest, deed);
                }
            }
        }
    }

    /// Begins to talk about what has happened, or what the other one has there, or nothing much.
    fn chat(&mut self, speaker: Place, topic: Option<Topic>, acts: &mut Vec<Act>) {
        let count = self.talks;
        let subject = match (topic, self.mind(other(speaker)).map(Mind::activity)) {
            (Some(topic), _) => Subject::Topic(topic),
            // Not each time, or they would talk of nothing else.
            (None, Some(Activity::With(thing))) if self.asks_about != Some(thing) => {
                self.asks_about = Some(thing);
                Subject::Topic(Topic::About { thing, count })
            }
            _ => {
                self.asks_about = None;
                self.talks += 1;
                Subject::Small(count)
            }
        };
        self.say(speaker, subject, 0, acts);
    }

    fn say(&mut self, speaker: Place, subject: Subject, said: usize, acts: &mut Vec<Act>) {
        acts.push(Act::Says(speaker, subject, said));
        let eager = if matches!(subject, Subject::Topic(Topic::Played { .. })) { JUST_PLAYED } else { 0.0 };
        let reply = match self.mind_mut(other(speaker)) {
            // Whoever has answered once stays with it to the end.
            Some(_) if said > 0 => Reply::Speaks,
            Some(mind) => mind.hears(eager),
            None => Reply::Nothing,
        };
        if reply == Reply::Nods {
            acts.push(Act::Nods(other(speaker)));
        }
        self.talk = Some(Talk::Mascots { subject, said: said + 1, speaker, reply });
    }

    fn mutter(&mut self, about: Activity, acts: &mut Vec<Act>) {
        let [last, before] = self.muttered;
        let Some(place) = self.alone().filter(|_| last >= steps(MUTTERS) && before >= steps(HOUR)) else { return };
        if self.mind_mut(place).is_some_and(Mind::mutters) {
            self.muttered = [0, last];
            acts.push(Act::Mutters(place, about));
        }
    }

    fn step(&mut self, around: Around, acts: &mut Vec<Act>) {
        let shared = self.is_shared();
        self.quiet = self.quiet.saturating_sub(1);
        self.silent = if self.talk.is_some() { 0 } else { self.silent.saturating_add(1) };
        self.unplayed = self.unplayed.saturating_add(1);
        self.muttered = self.muttered.map(|steps| steps.saturating_add(1));
        for place in BOTH {
            if let Some(mind) = self.mind_mut(place) {
                mind.live(shared);
            }
        }
        self.look_round(around.is_hushed);
        self.felt += 1;
        if self.felt >= steps(FEELS) {
            self.felt = 0;
            self.moods =
                [&self.own, &self.guest].into_iter().flatten().map(|(id, mind)| (*id, mind.drives.into())).collect();
        }
        for place in BOTH {
            // The one that the person talks to, and those who talk or play, have something to do already.
            if around.heeded == Some(place) || around.is_moving || self.is_engaged(place) {
                continue;
            }
            let free = shared && !self.cross && self.talk.is_none() && !around.is_loud && around.heeded.is_none();
            let awake = |room: &Self| room.mind(other(place)).is_some_and(|mind| mind.activity() != Activity::Rest);
            let chances = Chances {
                // A guest that nobody is home for stays by the cushion.
                together: if shared { !self.cross } else { place == Place::Guest && !around.is_away },
                speak: free && self.quiet == 0 && !around.is_typing && !around.is_hushed,
                play: free && self.quiet == 0 && !around.is_still && !around.is_typing && awake(self),
                wander: around.roams.filter(|_| !shared && !around.is_still && !around.is_loud),
                away: around.is_away && (place == Place::Guest || self.fondness != Fondness::Apart),
                bond: if shared { self.bond } else { Bond::Plain },
                silent: self.silent,
                unplayed: self.unplayed,
                without: around.without,
                toss: !shared && !around.is_still && !around.is_hushed,
            };
            if self.run_errand(place, chances, around, acts) {
                if self.plays.is_some() || self.mind(place).is_some_and(|mind| mind.activity() == Activity::Wander) {
                    return;
                }
                continue;
            }
            let Some(wish) = self.mind_mut(place).and_then(|mind| mind.review(chances)) else { continue };
            match wish {
                Wish::Begin(wish) => {
                    let activity = self.mind_mut(place).map_or(wish, |mind| mind.follow(wish, chances));
                    self.begins(place, activity, acts);
                    if activity == Activity::Wander {
                        return;
                    }
                    if !around.is_hushed {
                        self.mutter(activity, acts);
                    }
                }
                Wish::Speak => {
                    let mut topic = self.mind_mut(place).and_then(Mind::mentions);
                    if topic.is_none() && self.quarrels(place) {
                        topic = Some(Topic::Quarrel { count: self.talks });
                    }
                    self.chat(place, topic, acts);
                }
                Wish::Play => {
                    self.invite(place, around, acts);
                    if self.plays.is_some() {
                        return;
                    }
                }
            }
        }
    }

    /// Does what it has in mind, as soon as it could have come to it by itself. Says whether it has.
    fn run_errand(&mut self, place: Place, chances: Chances, around: Around, acts: &mut Vec<Act>) -> bool {
        let Some(errand) = self.errands[place as usize].0 else { return false };
        let Some((mascot, mind)) = self.seat(place).as_mut().filter(|(_, mind)| !mind.is_offended()) else {
            return false;
        };
        let (mascot, activity) = (*mascot, mind.activity());
        let meets = errand.with.is_some() && self.seat(other(place)).as_ref().map(|(other, _)| *other) == errand.with;
        let begins = match errand.kind {
            _ if activity == Activity::Wander => return false,
            ErrandKind::Rest if chances.together && self.is_fresh(place) => return false,
            ErrandKind::Rest => Some(Activity::Rest),
            // Where it may not go about, it looks at things from where it is.
            ErrandKind::Explore if around.roams.is_none() => Some(Activity::Watch),
            ErrandKind::Explore => {
                let can_walk = self.mind(place).zip(chances.wander).is_some_and(|(mind, pause)| mind.could_walk(pause));
                if !can_walk {
                    return false;
                }
                Some(Activity::Wander)
            }
            ErrandKind::Play if meets && chances.play => None,
            ErrandKind::Talk if meets && chances.speak => None,
            _ => return false,
        };
        let how = match (begins, errand.kind) {
            (Some(begins), _) => {
                if activity != begins {
                    let begun = self.mind_mut(place).map_or(begins, |mind| mind.follow(begins, chances));
                    self.begins(place, begun, acts);
                }
                ErrandEnd::Done
            }
            (None, ErrandKind::Play) => {
                self.invite(place, around, acts);
                if self.plays.is_some() { ErrandEnd::Done } else { ErrandEnd::Declined }
            }
            (None, _) => {
                let topic = self.mind_mut(place).and_then(Mind::mentions);
                self.chat(place, topic, acts);
                let answers = matches!(self.talk, Some(Talk::Mascots { reply: Reply::Speaks, .. }));
                if answers { ErrandEnd::Done } else { ErrandEnd::Declined }
            }
        };
        self.errands[place as usize] = (None, Some(errand.id));
        self.errands_done.push((mascot, ErrandDone { id: errand.id, how }));
        true
    }

    fn is_fresh(&self, place: Place) -> bool {
        self.is_shared() && self.mind(place).is_some_and(|mind| mind.drives.energy > WORN_OUT)
    }

    /// Something else each time. Those who are tired would rather sit.
    fn picks_a_game(&mut self, first: Place, around: Around) -> Game {
        let last = self.last_game;
        let Some(mind) = self.mind_mut(first) else { return Game::Hop };
        let lively = if mind.drives.energy < WORN_OUT { 0.4 } else { 1.0 };
        let games = [
            (Game::With(Thing::Ball), 5.0 * lively),
            (Game::Chase, if around.roams.is_some() { 3.0 * lively } else { 0.0 }),
            (Game::Hop, 2.0 * lively),
            (Game::With(Thing::Book), around.without.weighs(Thing::Book, 3.0)),
            (Game::With(Thing::Computer), 3.0),
            (Game::With(Thing::Magnifier), around.without.weighs(Thing::Magnifier, 3.0)),
        ];
        let weights =
            games.map(|(game, weight)| if last == Some(game) { 0.0 } else { weight * mind.favors(game.pastime()) });
        games[mind.picks(&weights)].0
    }

    /// They only play when the other one wants to.
    fn invite(&mut self, first: Place, around: Around, acts: &mut Vec<Act>) {
        let game = self.picks_a_game(first, around);
        acts.push(Act::Invites(first, game));
        self.quiet = steps(QUIET);
        self.unplayed = 0;
        if !self.mind_mut(other(first)).is_some_and(Mind::joins) {
            acts.push(Act::Declines(other(first)));
            if let Some(mind) = self.mind_mut(first) {
                mind.has_talked(false);
            }
            return;
        }
        acts.push(Act::Plays(first, game));
        self.last_game = Some(game);
        self.shares = match game {
            Game::With(thing) if thing != Thing::Ball => Some((first, thing)),
            _ => None,
        };
        // The one who runs ahead is the guest.
        let speaker = if game == Game::Chase { Place::Guest } else { first };
        self.plays = Some((speaker, Topic::Played { game, count: self.plays_begun }));
        self.plays_begun += 1;
    }
}
