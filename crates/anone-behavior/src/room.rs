use crate::mind::{Activity, Chances, Feeling, Mind, Reply, STEP, Touch, Wish, steps};
use anone_core::{
    Place,
    types::{Deed, Nature},
};
use std::time::{Duration, Instant};
use uuid::Uuid;

/// Nobody was watching for so long that what was going on is over.
const MISSED: Duration = Duration::from_secs(2);
/// After a talk they are quiet for at least this long, unless the person says something.
const QUIET: Duration = Duration::from_secs(60);
const LONGEST_TALK: usize = 4;
/// Alone, a mascot says something to itself at most this often, and twice in an hour.
const MUTTERS: Duration = Duration::from_secs(10 * 60);
const HOUR: Duration = Duration::from_secs(60 * 60);
/// For a mascot that hears its name, and for one that hears what the other one has answered already.
const NAMED: f32 = 12.0;
const ANSWERED: f32 = -8.0;
/// The person is talking to it.
const HAS_COMPANY: f32 = -15.0;

/// Something that has happened, to talk about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Topic {
    FirstVisit,
    VisitAgain,
    /// The person at this PC has given the guest a pin.
    Pin,
    LeavesSoon,
    /// The own mascot comes home, and finds a guest there.
    CameBack,
    /// The number goes up with each game.
    Played {
        count: usize,
    },
    Chased {
        count: usize,
    },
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
    Invites(Place),
    Declines(Place),
    /// Both of them, and this one goes first.
    Hop(Place),
    Chase(Place),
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
    talks: usize,
    answers: usize,
    plays_begun: usize,
    /// Steps since each of the last two times.
    muttered: [u32; 2],
    next_step: Option<Instant>,
    advanced: Option<Instant>,
    /// What has happened to someone and may leave a trace, until it is asked for.
    deeds: Vec<(Uuid, Deed)>,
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
        self.talk = None;
        self.plays = None;
        self.quiet = 0;
        for place in BOTH {
            let shared = self.is_shared();
            if let Some(mind) = self.mind_mut(place) {
                if mind.activity() == Activity::Wander || (!shared && mind.activity() == Activity::Beside) {
                    mind.begin(Activity::Watch);
                }
                if shared {
                    mind.meets_someone();
                }
            }
        }
        true
    }

    /// Something has happened that a mascot could mention.
    pub fn happens(&mut self, place: Place, topic: Topic) {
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

    /// Moves on to `now`, and says what someone does.
    pub fn advance(&mut self, now: Instant, around: Around) -> Vec<Act> {
        if self.advanced.replace(now).is_none_or(|before| now - before > MISSED) {
            self.talk = None;
            self.stop_play();
            self.next_step = Some(now + STEP);
        }
        let mut acts = Vec::new();
        if !around.is_moving {
            self.end_moves(&mut acts);
            if around.is_hushed && matches!(self.talk, Some(Talk::Mascots { .. })) {
                self.talk = None;
            }
            if !around.is_loud {
                self.talk_on(around, &mut acts);
            }
        }
        while let Some(at) = self.next_step.filter(|at| *at <= now) {
            self.next_step = Some(at + STEP);
            self.step(around, &mut acts);
        }
        acts
    }

    /// What was going on has come to its end.
    fn end_moves(&mut self, acts: &mut Vec<Act>) {
        if let Some((first, topic)) = self.plays.take() {
            for place in BOTH {
                if let Some(mind) = self.mind_mut(place) {
                    mind.has_walked();
                }
                self.leaves_trace(place, Deed::Play);
            }
            self.happens(first, topic);
        }
        if let Some(place) = self.alone()
            && let Some(mind) = self.mind_mut(place).filter(|mind| mind.activity() == Activity::Wander)
        {
            let next = mind.arrives();
            acts.push(Act::Begins(place, next));
            self.mutter(Activity::Wander, acts);
        }
    }

    /// The next one speaks, or nobody.
    fn talk_on(&mut self, around: Around, acts: &mut Vec<Act>) {
        match self.talk.take() {
            None => {}
            Some(Talk::Mascots { subject, said, speaker, reply }) => {
                let listener = other(speaker);
                // It may have turned to the person since.
                let still_there = around.heeded != Some(listener)
                    || self.mind_mut(listener).is_some_and(|mind| mind.hears(HAS_COMPANY) == Reply::Speaks);
                if reply == Reply::Speaks && around.has_answer && said < LONGEST_TALK && still_there {
                    self.say(listener, subject, said, acts);
                } else {
                    let answered = said > 1 || reply != Reply::Nothing;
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
                let eager = named + if has_answer { ANSWERED } else { 0.0 };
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

    fn say(&mut self, speaker: Place, subject: Subject, said: usize, acts: &mut Vec<Act>) {
        acts.push(Act::Says(speaker, subject, said));
        // Someone who has begun to talk goes on more easily.
        let eager = if said > 0 { NAMED } else { 0.0 };
        let reply = self.mind_mut(other(speaker)).map_or(Reply::Nothing, |mind| mind.hears(eager));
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
        self.muttered = self.muttered.map(|steps| steps.saturating_add(1));
        for place in BOTH {
            if let Some(mind) = self.mind_mut(place) {
                mind.live(shared);
            }
        }
        for place in BOTH {
            // The one that the person talks to, and those who talk or play, have something to do already.
            if around.heeded == Some(place) || around.is_moving || self.is_engaged(place) {
                continue;
            }
            let free = shared && self.talk.is_none() && !around.is_loud && around.heeded.is_none() && !around.is_hushed;
            let awake = |room: &Self| room.mind(other(place)).is_some_and(|mind| mind.activity() != Activity::Rest);
            let chances = Chances {
                // A guest that nobody is home for stays by the cushion.
                together: shared || (place == Place::Guest && !around.is_away),
                speak: free && self.quiet == 0 && !around.is_typing,
                play: free && self.quiet == 0 && !around.is_still && !around.is_typing && awake(self),
                wander: around.roams.filter(|_| !shared && !around.is_still && !around.is_loud && !around.is_hushed),
                away: around.is_away,
                hushed: around.is_hushed,
            };
            let Some(wish) = self.mind_mut(place).and_then(|mind| mind.review(chances)) else { continue };
            match wish {
                Wish::Begin(wish) => {
                    let activity = self.mind_mut(place).map_or(wish, |mind| mind.follow(wish, chances));
                    acts.push(Act::Begins(place, activity));
                    if activity == Activity::Wander {
                        return;
                    }
                    if !around.is_hushed {
                        self.mutter(activity, acts);
                    }
                }
                Wish::Speak => {
                    let topic = self.mind_mut(place).and_then(Mind::mentions);
                    let subject = topic.map_or(Subject::Small(self.talks), Subject::Topic);
                    self.talks += usize::from(topic.is_none());
                    self.say(place, subject, 0, acts);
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

    /// They only play when the other one wants to.
    fn invite(&mut self, first: Place, around: Around, acts: &mut Vec<Act>) {
        acts.push(Act::Invites(first));
        self.quiet = steps(QUIET);
        if !self.mind_mut(other(first)).is_some_and(Mind::joins) {
            acts.push(Act::Declines(other(first)));
            if let Some(mind) = self.mind_mut(first) {
                mind.has_talked(false);
            }
            return;
        }
        self.plays_begun += 1;
        if around.roams.is_some() && self.plays_begun.is_multiple_of(2) {
            acts.push(Act::Chase(first));
            self.plays = Some((Place::Guest, Topic::Chased { count: self.plays_begun / 2 - 1 }));
        } else {
            acts.push(Act::Hop(first));
            self.plays = Some((first, Topic::Played { count: self.plays_begun / 2 }));
        }
    }
}
