use crate::{
    room::Topic,
    traits::{Traits, habits},
};
use anone_core::types::{Bond, Habit, Mood, Nature, Pastime};
use std::time::Duration;
use uuid::Uuid;

/// A mind counts time in steps, and only while someone can see it. So nothing has to be caught up with after a sleep.
pub(crate) const STEP: Duration = Duration::from_secs(5);
const PER_MINUTE: f32 = 60.0 / STEP.as_secs() as f32;

pub(crate) const fn steps(time: Duration) -> u32 {
    time.as_secs().div_ceil(STEP.as_secs()) as u32
}

/// What a mascot feels right now, from 0 to 100.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Drives {
    pub energy: f32,
    pub curiosity: f32,
    /// How much it would like to have to do with someone.
    pub company: f32,
    /// How much it would like to be left alone.
    pub space: f32,
}

impl Default for Drives {
    fn default() -> Self {
        Self { energy: 65.0, curiosity: 50.0, company: 40.0, space: 0.0 }
    }
}

impl From<Mood> for Drives {
    fn from(mood: Mood) -> Self {
        let [energy, curiosity, company, space] =
            [mood.energy, mood.curiosity, mood.company, mood.space].map(|value| f32::from(value.min(100)));
        Self { energy, curiosity, company, space }
    }
}

impl From<Drives> for Mood {
    fn from(drives: Drives) -> Self {
        let [energy, curiosity, company, space] =
            [drives.energy, drives.curiosity, drives.company, drives.space].map(|value| value.round() as u8);
        Self { energy, curiosity, company, space }
    }
}

impl Drives {
    fn add(value: &mut f32, change: f32) {
        *value = (*value + change).clamp(0.0, 100.0);
    }
}

/// Something to have to do with.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Thing {
    Ball,
    Book,
    Computer,
    Magnifier,
}

/// What there is not to play with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Without {
    pub book: bool,
    pub magnifier: bool,
}

impl Without {
    /// `weight`, or nothing for what is not there.
    pub(crate) fn weighs(self, thing: Thing, weight: f32) -> f32 {
        let is_missing = match thing {
            Thing::Ball | Thing::Computer => false,
            Thing::Book => self.book,
            Thing::Magnifier => self.magnifier,
        };
        if is_missing { 0.0 } else { weight }
    }
}

impl Thing {
    pub fn pastime(self) -> Pastime {
        match self {
            Self::Ball => Pastime::Ball,
            Self::Book => Pastime::Book,
            Self::Computer => Pastime::Computer,
            Self::Magnifier => Pastime::Magnifier,
        }
    }
}

/// What a mascot is up to. It goes back to it after someone has spoken to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    Rest,
    Daydream,
    /// Looks at something to one side.
    Watch,
    /// Goes to another place.
    Wander,
    /// Is just there with the other one.
    Beside,
    /// Reads, types, or looks at something through a glass. That is as quiet as a rest.
    With(Thing),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Touch {
    Stroke,
    Grab,
}

/// How a mascot takes it when it is touched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feeling {
    Likes,
    /// Looks up, and that is all.
    Notices,
    /// Has had enough, and turns away for a while.
    Dislikes,
}

/// What it wants to do next, other than to go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Wish {
    Begin(Activity),
    Speak,
    Play,
}

/// What it answers to something that was said to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reply {
    Speaks,
    Nods,
    Nothing,
}

/// What is possible for a mascot right now.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Chances {
    pub together: bool,
    pub speak: bool,
    pub play: bool,
    /// The least time from one walk to the next. None when there is nowhere to go.
    pub wander: Option<Duration>,
    /// Not where the person has put it, and it would like to be.
    pub away: bool,
    /// How it gets along with the other one.
    pub bond: Bond,
    /// Steps since the two last talked, and since one of them last asked the other to play.
    pub silent: u32,
    pub unplayed: u32,
    pub without: Without,
    /// There is room for a ball, and nobody who would mind it.
    pub toss: bool,
}

impl Chances {
    /// How much less it is for a rest.
    fn keeps_awake(self) -> f32 {
        if self.together { AWAKE } else { 0.0 }
    }
}

/// How much better than going on something has to be.
const WORTH_IT: f32 = 5.0;
/// It turns its back on the person for this many seconds, and for longer when it takes things to heart.
const OFFENDED: f32 = 10.0;
const HURT: f32 = 0.4;
/// Whoever has less of a liking for it than this has had enough of being touched at some point.
const AVERSE: f32 = 38.0;
/// How much of its interest in the pointer goes each time that it looks at it, and comes back in a minute.
const BORES: f32 = 25.0;
const RECOVERS: f32 = 3.0;
/// How much less it is for a rest while it has a friend beside it.
const AWAKE: f32 = 25.0;
/// How much less it is for the next thing when it has only just put one away.
const HAD_ONE: f32 = 12.0;
const PUT_AWAY: Duration = Duration::from_secs(150);
/// After this long it is more for one with each minute, up to so much.
const MISSED: Duration = Duration::from_secs(40 * 60);
const MOST_MISSED: f32 = 7.0;
/// What it is taken with: how much more it has a mind to do that, and how much more likely it is among others.
const DRAWN: f32 = 8.0;
const FAVORS: f32 = 3.0;
/// How much more it is for a talk with each minute without one, at most.
const SILENCE: f32 = 8.0;
const MOST_SILENCE: f32 = 16.0;
/// How much less it is for a game when they have just had one, or one of them did not want to.
const HAS_PLAYED: f32 = 9.0;
const PLAYED: Duration = Duration::from_secs(120);
/// How long one that is slow to wake goes on dreaming.
const WAKES: Duration = Duration::from_secs(120);
/// How long something that has happened is worth talking about.
const FRESH: Duration = Duration::from_secs(90);

/// One mascot. What it does comes from what it is like, how it feels, and what happens to it.
pub struct Mind {
    pub traits: Traits,
    pub drives: Drives,
    /// Nobody could say how it feels, so `drives` began as a guess.
    guessed: bool,
    habits: Vec<Habit>,
    into: Vec<Pastime>,
    activity: Activity,
    side: f32,
    /// In steps.
    age: u32,
    review_in: u32,
    offended: u32,
    since_walk: u32,
    /// Since it last had a [`Thing`].
    since_thing: u32,
    /// It walks because it is about to go to rest.
    sleepy: bool,
    topic: Option<(Topic, u32)>,
    /// How little it still cares for a pointer that goes about, from 0 to 100.
    bored: f32,
    dice: Dice,
}

impl Mind {
    pub fn new(mascot: Uuid, nature: &Nature) -> Self {
        let mut mind = Self {
            traits: Traits::of(mascot, nature),
            drives: Drives::default(),
            guessed: true,
            habits: habits(mascot, nature),
            into: nature.into.clone(),
            activity: Activity::Daydream,
            side: 0.0,
            age: 0,
            review_in: 0,
            offended: 0,
            since_walk: 0,
            since_thing: steps(PUT_AWAY),
            sleepy: false,
            topic: None,
            bored: 0.0,
            dice: Dice::new(mascot, 1),
        };
        mind.begin(Activity::Daydream);
        mind.review_later(false);
        mind
    }

    /// This is how it felt at the PC that it comes from.
    pub(crate) fn recalls(&mut self, mood: Mood) {
        self.drives = mood.into();
        self.guessed = false;
    }

    /// It has changed a little. What it does and feels goes on.
    pub(crate) fn grow(&mut self, mascot: Uuid, nature: &Nature) {
        self.traits = Traits::of(mascot, nature);
        self.habits = habits(mascot, nature);
        self.into = nature.into.clone();
    }

    /// What it is taken with right now.
    pub fn taken_with(&self) -> &[Pastime] {
        &self.into
    }

    fn is_into(&self, what: Pastime) -> bool {
        self.into.contains(&what)
    }

    /// How much more it has a mind to do something.
    fn drawn_to(&self, what: Pastime) -> f32 {
        if self.is_into(what) { DRAWN } else { 0.0 }
    }

    /// How much more likely it is to choose something among others like it.
    pub(crate) fn favors(&self, what: Pastime) -> f32 {
        if self.is_into(what) { FAVORS } else { 1.0 }
    }

    pub fn has(&self, habit: Habit) -> bool {
        self.habits.contains(&habit)
    }

    pub fn activity(&self) -> Activity {
        self.activity
    }

    pub fn is_offended(&self) -> bool {
        self.offended > 0
    }

    /// Lets a step pass.
    pub(crate) fn live(&mut self, together: bool) {
        self.age += 1;
        self.since_walk += 1;
        self.since_thing =
            if matches!(self.activity, Activity::With(_)) { 0 } else { self.since_thing.saturating_add(1) };
        self.review_in = self.review_in.saturating_sub(1);
        self.offended = self.offended.saturating_sub(1);
        self.topic = self.topic.and_then(|(topic, left)| Some((topic, left.checked_sub(1)?)));
        let (energy, curiosity): (f32, f32) = match self.activity {
            Activity::Rest => (2.5, 1.0),
            Activity::Watch | Activity::With(_) => (-0.8, -2.5),
            _ => (-0.8, 1.0),
        };
        // Alone it hardly misses anyone. With a friend beside it, it has something to say all the time, and does not tire of it.
        let (energy, company) = if together { (energy.max(-0.4), 9.0) } else { (energy, 0.1) };
        Drives::add(&mut self.drives.energy, energy / PER_MINUTE);
        Drives::add(&mut self.drives.curiosity, curiosity / PER_MINUTE);
        Drives::add(&mut self.drives.company, company / PER_MINUTE);
        Drives::add(&mut self.drives.space, -10.0 / PER_MINUTE);
        Drives::add(&mut self.bored, -RECOVERS / PER_MINUTE);
    }

    /// Looks at what it could do, once in a while. None is to go on.
    pub(crate) fn review(&mut self, chances: Chances) -> Option<Wish> {
        if self.review_in > 0 || self.activity == Activity::Wander {
            return None;
        }
        self.review_later(chances.together);
        let mut best = (None, self.keeps_on(chances) + WORTH_IT);
        let thing = self.picks_a_thing(chances);
        for (wish, score) in self.wishes(chances, thing) {
            let score = score + self.dice.up_to(6.0);
            if score >= best.1 && wish != Wish::Begin(self.activity) {
                best = (Some(wish), score);
            }
        }
        best.0
    }

    /// How much it is taken by what it does. That wears off, and sooner for the careless.
    fn keeps_on(&self, chances: Chances) -> f32 {
        match self.activity {
            Activity::Rest => 130.0 - self.drives.energy - chances.keeps_awake(),
            _ => {
                let wears = 3.5 - 0.02 * self.traits.conscientiousness;
                (60.0 - wears * self.age as f32 / PER_MINUTE).max(30.0)
            }
        }
    }

    /// What it would take up now.
    fn picks_a_thing(&mut self, chances: Chances) -> Thing {
        let Traits { curiosity, sociability, conscientiousness, openness, .. } = self.traits;
        let things = [
            (Thing::Book, 20.0 + 0.6 * conscientiousness + 0.4 * (100.0 - sociability)),
            (Thing::Computer, 30.0 + 0.6 * openness),
            (Thing::Magnifier, curiosity),
            (Thing::Ball, if chances.toss { 20.0 + 0.6 * self.drives.energy } else { 0.0 }),
        ];
        let weights =
            things.map(|(thing, weight)| chances.without.weighs(thing, weight) * self.favors(thing.pastime()));
        things[self.picks(&weights)].0
    }

    /// The number of one of them, by how much each weighs.
    pub(crate) fn picks(&mut self, weights: &[f32]) -> usize {
        let mut left = self.dice.up_to(weights.iter().sum());
        for (i, weight) in weights.iter().enumerate() {
            if left < *weight {
                return i;
            }
            left -= weight;
        }
        0
    }

    fn wishes(&self, chances: Chances, thing: Thing) -> Vec<(Wish, f32)> {
        let Drives { energy, curiosity, company, space } = self.drives;
        let Traits { curiosity: curious, sociability, .. } = self.traits;
        let sits = if chances.together { 32.0 } else { 31.0 };
        let misses = if self.since_thing < steps(PUT_AWAY) {
            -HAD_ONE
        } else {
            let since = self.since_thing.saturating_sub(steps(MISSED));
            (since as f32 / PER_MINUTE).min(MOST_MISSED)
        };
        // To be beside the other one, to talk to it, and to play with it.
        let (near, chatty, playful) = match chances.bond {
            Bond::Close => (15.0, 12.0, 6.0),
            Bond::Plain | Bond::MadeUp => (0.0, 0.0, 0.0),
            Bond::Distant => (-12.0, -12.0, -15.0),
        };
        let mut wishes = vec![
            (Wish::Begin(Activity::Rest), 100.0 - energy - chances.keeps_awake()),
            (Wish::Begin(Activity::Daydream), if chances.together { 42.0 } else { 46.0 }),
            (Wish::Begin(Activity::Watch), 22.0 + 0.4 * curiosity + 0.1 * curious + self.drawn_to(Pastime::Watch)),
            (
                Wish::Begin(Activity::With(thing)),
                sits + 0.3 * curiosity + 0.05 * curious + misses + self.drawn_to(thing.pastime()),
            ),
        ];
        if let Some(pause) = chances.wander.filter(|pause| self.since_walk >= steps(*pause)) {
            let often = if pause < Duration::from_secs(120) { 10.0 } else { 0.0 };
            let back = if chances.away { 15.0 } else { 0.0 };
            let likes = self.drawn_to(Pastime::Walk);
            wishes.push((Wish::Begin(Activity::Wander), 15.0 + 0.4 * curiosity + 0.2 * energy + often + back + likes));
        }
        if chances.together {
            wishes.push((Wish::Begin(Activity::Beside), 27.0 + 0.3 * company + 0.2 * sociability + near));
        }
        if chances.speak {
            // The longer nobody has said anything, the more there is to say.
            let silence = (SILENCE * chances.silent as f32 / PER_MINUTE).min(MOST_SILENCE);
            let topic = if self.topic.is_some() { 26.0 } else { 0.0 };
            wishes.push((
                Wish::Speak,
                0.45 * company + 0.35 * sociability + 0.2 * curiosity - 0.4 * space + topic + chatty + silence,
            ));
        }
        if chances.play {
            let had_one = if chances.unplayed < steps(PLAYED) { HAS_PLAYED } else { 0.0 };
            wishes.push((
                Wish::Play,
                16.0 - had_one + 0.35 * energy + 0.3 * curiosity + 0.2 * sociability - 0.4 * space + playful,
            ));
        }
        wishes
    }

    /// After half a minute to a minute and a half, and sooner when there is someone to have to do with.
    fn review_later(&mut self, together: bool) {
        self.review_in = if together { 3 + self.dice.up_to(5.0) as u32 } else { 6 + self.dice.up_to(13.0) as u32 };
    }

    /// Begins what it wishes, in its own way. Says what that is.
    pub(crate) fn follow(&mut self, wish: Activity, chances: Chances) -> Activity {
        // Not every time, or some would be out all day.
        let can_walk = chances.wander.is_some_and(|pause| self.since_walk >= 2 * steps(pause));
        if wish == Activity::Rest && can_walk && self.has(Habit::WalkBeforeBed) {
            self.begin(Activity::Wander);
            self.sleepy = true;
        } else if self.activity == Activity::Rest && self.has(Habit::SlowToWake) {
            self.begin(Activity::Daydream);
            self.review_in = steps(WAKES);
        } else {
            self.begin(wish);
        }
        self.activity
    }

    /// It is where it wanted to go.
    pub(crate) fn arrives(&mut self) -> Activity {
        self.has_walked();
        self.begin(if self.sleepy { Activity::Rest } else { Activity::Watch });
        self.activity
    }

    pub(crate) fn begin(&mut self, activity: Activity) {
        self.activity = activity;
        self.sleepy = false;
        self.side = self.dice.up_to(2.0) - 1.0;
        self.age = 0;
        if activity == Activity::Wander {
            self.since_walk = 0;
        }
    }

    /// Where it looks while it does this: from -1 for the left of the screen to 1 for the right.
    pub fn side(&self) -> f32 {
        self.side
    }

    /// Whether it tells anyone that it goes out.
    pub(crate) fn says_goodbye(&mut self) -> bool {
        self.dice.up_to(100.0) < self.traits.expressiveness
    }

    /// Whether it says out loud what it is up to.
    pub(crate) fn mutters(&mut self) -> bool {
        self.dice.up_to(200.0) < self.traits.expressiveness
    }

    /// What it makes of something that was said. `eager` is for its name, and against someone who has already answered.
    pub(crate) fn hears(&mut self, eager: f32) -> Reply {
        let Drives { curiosity, company, space, .. } = self.drives;
        let taken = if self.activity == Activity::Rest { -15.0 } else { 0.0 };
        let score = 0.45 * company + 0.35 * self.traits.sociability + 0.2 * curiosity - 0.4 * space
            + eager
            + taken
            + self.dice.up_to(20.0)
            - 10.0;
        match score {
            42.0.. => Reply::Speaks,
            30.0.. => Reply::Nods,
            _ => Reply::Nothing,
        }
    }

    pub(crate) fn joins(&mut self) -> bool {
        let Drives { energy, curiosity, space, .. } = self.drives;
        self.offended == 0
            && 0.4 * energy + 0.3 * curiosity + 0.1 * self.traits.sociability + 0.1 * self.traits.agreeableness
                - 0.4 * space
                + self.dice.up_to(10.0)
                >= 48.0
    }

    /// Whether being touched again and again gets too much for it.
    fn is_averse(&self) -> bool {
        self.traits.touch_affinity < AVERSE
    }

    /// Most like it for as long as it goes on. Those who do not turn away at some point.
    pub(crate) fn touched(&mut self, touch: Touch) -> Feeling {
        if self.offended == 0 && !self.is_averse() {
            let score = self.traits.touch_affinity - 0.2 * self.drives.space;
            Drives::add(&mut self.drives.space, if touch == Touch::Stroke { 1.0 } else { 8.0 });
            if score < 40.0 {
                return Feeling::Notices;
            }
            Drives::add(&mut self.drives.company, -2.0);
            return Feeling::Likes;
        }
        let score = self.traits.touch_affinity - self.drives.space;
        Drives::add(&mut self.drives.space, if touch == Touch::Stroke { 4.0 } else { 8.0 });
        if self.offended > 0 || score < 15.0 {
            // Going on with it does not make it longer, so there is nothing to be had from it.
            if self.offended == 0 {
                let seconds = OFFENDED + HURT * self.traits.neuroticism;
                self.offended = steps(Duration::from_secs_f32(seconds));
            }
            return Feeling::Dislikes;
        }
        Feeling::Notices
    }

    /// Someone has stroked it for so long that it falls asleep.
    pub(crate) fn is_lulled(&mut self) {
        self.begin(Activity::Rest);
        self.review_later(false);
    }

    /// Whether it looks at a pointer that comes near, or that is still there. It is up to its mood, and wears off.
    pub(crate) fn notices(&mut self, is_new: bool) -> bool {
        if self.activity == Activity::Rest || self.offended > 0 {
            return false;
        }
        let chance = (25.0 + 0.5 * self.traits.curiosity) * (1.0 - self.bored / 100.0);
        let notices = self.dice.up_to(100.0) < if is_new { chance } else { 0.3 * chance };
        if notices {
            Drives::add(&mut self.bored, BORES);
        }
        notices
    }

    pub(crate) fn has_talked(&mut self, answered: bool) {
        Drives::add(&mut self.drives.company, if answered { -15.0 } else { -8.0 });
    }

    pub(crate) fn has_walked(&mut self) {
        Drives::add(&mut self.drives.energy, -4.0);
        Drives::add(&mut self.drives.curiosity, -10.0);
    }

    pub(crate) fn has_played(&mut self) {
        Drives::add(&mut self.drives.energy, -1.5);
        Drives::add(&mut self.drives.curiosity, -6.0);
    }

    /// `chance` is out of 100, and more for one that takes things to heart.
    pub(crate) fn picks_a_quarrel(&mut self, chance: f32) -> bool {
        self.dice.up_to(100.0) < chance * (0.5 + self.traits.neuroticism / 100.0)
    }

    /// It has just come home, and had a long day. Unless how it feels is known, that is all there is to go by.
    pub(crate) fn comes_home(&mut self) {
        if self.guessed {
            Drives::add(&mut self.drives.energy, -30.0);
        }
    }

    /// Goes for a walk now, if it has not just been for one.
    pub(crate) fn could_walk(&self, pause: Duration) -> bool {
        self.since_walk >= steps(pause)
    }

    /// Nobody sleeps on when a friend comes.
    pub(crate) fn meets_someone(&mut self) {
        if self.activity == Activity::Rest {
            self.begin(Activity::Watch);
        }
        Drives::add(&mut self.drives.curiosity, 15.0);
    }

    /// It soon thinks about whether to mention it.
    pub(crate) fn could_mention(&mut self, topic: Topic) {
        self.topic = Some((topic, steps(FRESH)));
        self.review_in = self.review_in.min(1);
    }

    pub(crate) fn mentions(&mut self) -> Option<Topic> {
        self.topic.take().map(|(topic, _)| topic)
    }
}

/// Chance that can be repeated. This is SplitMix64.
pub struct Dice(u64);

impl Dice {
    /// Another purpose gives other numbers.
    pub fn new(mascot: Uuid, purpose: u64) -> Self {
        let (high, low) = mascot.as_u64_pair();
        Self(high ^ low.rotate_left(32) ^ purpose.wrapping_mul(0xd6e8_feb8_6659_fd93))
    }

    pub fn up_to(&mut self, most: f32) -> f32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        ((mixed ^ (mixed >> 31)) >> 40) as f32 / (1u64 << 24) as f32 * most
    }
}
