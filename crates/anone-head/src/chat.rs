//! When a mascot begins to talk with its person by itself, and what about. It is not asked to, and nobody can tell it how often: that
//! depends on what it is like, and a little on how its person takes it. They can only ask it to be quiet.

use crate::{
    chattiness::Chattiness,
    openers::{NOTICES, QUESTIONS, WISHES, WONDERS},
    talk::is_question,
    tastes::{kinds, own, things_in},
};
use anone_mind::{Entry, Error, EventId, Kind, Listener, Source, Store, Who};
use anone_voice::{Hello, Open};
use std::{collections::HashSet, time::Duration};
use uuid::Uuid;

const MINUTE_MS: i64 = 60_000;
const HOUR_MS: i64 = 60 * MINUTE_MS;
const DAY_MS: i64 = 24 * HOUR_MS;

/// Nobody gets interrupted while they type or point at something.
const PAUSES: Duration = Duration::from_secs(3);
/// After that they are not at the PC, or do not look at this.
const LEFT: Duration = Duration::from_secs(5 * 60);
const AWAY_MS: i64 = 30 * MINUTE_MS;
/// To welcome someone makes no sense any more later on.
const WELCOMES_MS: i64 = 10 * MINUTE_MS;
/// The first hello of the day can wait until they have a moment.
const GREETS_MS: i64 = 90 * MINUTE_MS;
/// The same for what it has just come home with.
const TELLS_MS: i64 = 2 * HOUR_MS;
/// However much there is to say.
const LEAST_MS: i64 = 2 * MINUTE_MS;
/// For so long what its person says counts as an answer.
const ANSWERS_MS: i64 = 10 * MINUTE_MS;
/// For so long it tries to go on with a talk.
const GOES_ON_MS: i64 = 45_000;
/// To be stroked counts once in this time.
const STROKES_MS: i64 = 10 * MINUTE_MS;
/// What was there is long enough ago to come back to it.
const SETTLES_MS: i64 = 2 * HOUR_MS;

/// What can be known of its person right now, without looking at what they do.
#[derive(Clone, Copy, Debug)]
pub struct Person {
    /// How long the keyboard and the mouse have been at rest. None: the system does not tell.
    pub idle: Option<Duration>,
    /// They work without a pause.
    pub is_busy: bool,
    /// They want it to be quiet, or are in a call, or something fills the screen.
    pub is_quiet: bool,
    /// They could read what it says.
    pub sees: bool,
    /// The bubble to write in is open.
    pub is_writing: bool,
    /// The mascot is asleep.
    pub sleeps: bool,
}

/// What a line is about, so that it does not do the same all the time.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Sort {
    Hello,
    Visit,
    Heard,
    GoesOn,
    Saw,
    Told,
    Favorite,
    Own,
    Question,
    Wonder,
    Thought,
    Notice,
    Explored,
}

/// A line that it may begin with.
struct Idea {
    sort: Sort,
    /// By which it knows that it has said that.
    name: String,
    rests: i64,
    what: What,
}

enum What {
    Open(Open),
    Tells(EventId),
    Recalls(EventId, bool),
}

struct Said {
    at: i64,
    /// What it has asked for, if the answer is worth keeping.
    topic: Option<&'static str>,
}

/// It wants to add something once its answer could be read.
struct GoesOn {
    from: i64,
    idea: Idea,
}

/// Something that it begins with, and what it has to do with.
pub struct Line {
    pub open: Open,
    sort: Sort,
}

impl Line {
    pub fn sort(&self) -> String {
        format!("{:?}", self.sort)
    }
}

#[derive(Default)]
pub struct Chat {
    /// When either of them last said something.
    last: Option<i64>,
    /// What waits for an answer.
    said: Option<Said>,
    /// How much longer or shorter than usual it waits this time, from 0 to 1.
    luck: f32,
    after_hello: bool,
    looked: Option<i64>,
    /// Since when they are here again, and whether they were away.
    back: Option<(i64, bool)>,
    was_away: bool,
    came_home: Option<(Uuid, i64)>,
    explored: Option<i64>,
    stroked: Option<i64>,
    goes_on: Option<GoesOn>,
    /// The sorts of the last lines.
    before: [Option<Sort>; 2],
}

/// Between two talks, in minutes, and by how much that can change: what it is like stays what it is.
fn every(chattiness: Chattiness, gladly: u8) -> i64 {
    let minutes = match chattiness {
        Chattiness::Chatty => 12.0,
        Chattiness::Usual => 20.0,
        Chattiness::Quiet => 45.0,
    };
    let gladly = f32::from(gladly.min(100)) / 100.0;
    let much = if gladly > 0.5 { 1.0 - 0.3 * (gladly - 0.5) } else { 1.0 + 0.5 * (0.5 - gladly) };
    (minutes * much * MINUTE_MS as f32) as i64
}

/// Chance, from 0 to 1. The same times always give the same.
fn chance(seed: u64) -> f32 {
    let mut x = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

impl Chat {
    /// Something has been said by someone else here, so there is enough to read for now.
    pub fn spoke(&mut self, now: i64) {
        self.last = Some(now);
        self.goes_on = None;
    }

    pub fn came_home(&mut self, visit: Uuid, now: i64) {
        self.came_home = Some((visit, now));
    }

    pub fn has_explored(&mut self, now: i64) {
        self.explored = Some(now);
    }

    pub fn stroked(&mut self, store: &mut Store, now: i64) -> Result<(), Error> {
        if self.stroked.is_none_or(|at| now - at >= STROKES_MS) {
            self.stroked = Some(now);
            likes(store, 3)?;
        }
        Ok(())
    }

    /// They have asked it to be quiet, by a word or in the menu.
    pub fn hushed(&mut self, store: &mut Store, now: i64) -> Result<(), Error> {
        self.spoke(now);
        self.said = None;
        likes(store, -15)
    }

    /// Its person says something to it. Gives what it has just asked them for.
    pub fn heard(&mut self, store: &mut Store, words: &str, now: i64) -> Result<Option<&'static str>, Error> {
        self.spoke(now);
        let Some(said) = self.said.take().filter(|said| now - said.at < ANSWERS_MS) else { return Ok(None) };
        likes(store, 10)?;
        if is_question(words) {
            // They have not answered yet.
            return Ok(None);
        }
        if let Some(topic) = said.topic {
            store.has_said(&format!("answered:{topic}"), now)?;
        }
        Ok(said.topic)
    }

    /// Its answer to `words` is there to be read until `read`. It may have something to add.
    pub fn answered(
        &mut self,
        store: &Store,
        mascot: Uuid,
        words: &str,
        asked: Option<&'static str>,
        read: i64,
    ) -> Result<(), Error> {
        self.last = Some(read);
        if is_question(words) {
            return Ok(());
        }
        let favorite = asked.filter(|asked| kinds().any(|kind| kind == *asked));
        let idea = match favorite {
            // What it likes itself.
            Some(kind) => own_taste(&store.entries()?, mascot, kind),
            None => {
                let about = things_in(words).first().map(|(kind, _)| *kind);
                about.filter(|kind| !knows(&store.entries().unwrap_or_default(), kind)).map(asks_for)
            }
        };
        if let Some(idea) = idea.filter(|idea| is_rested(store, idea, read).unwrap_or(false)) {
            self.goes_on = Some(GoesOn { from: read, idea });
        }
        Ok(())
    }

    /// What it says now, if anything. Call it every few seconds. `hour` is from 0 to 23, where its person is.
    pub fn next(
        &mut self,
        store: &mut Store,
        mascot: Uuid,
        person: Person,
        chattiness: Chattiness,
        (now, hour): (i64, u8),
    ) -> Result<Option<Line>, Error> {
        self.look(store, person, now)?;
        let idle = person.idle.unwrap_or(PAUSES);
        let is_there = person.sees && !person.is_quiet && !person.sleeps && (PAUSES..LEFT).contains(&idle);
        let last = self.last.unwrap_or(now);
        if let Some(GoesOn { from, .. }) = self.goes_on {
            if now > from + GOES_ON_MS {
                self.goes_on = None;
            } else if is_there && now >= from {
                let GoesOn { idea, .. } = self.goes_on.take().expect("it is there");
                return self.say(store, idea, now);
            }
            return Ok(None);
        }
        if !is_there || person.is_busy || person.is_writing {
            return Ok(None);
        }
        if let Some(hello) = self.welcomes(store, now, hour)? {
            return self.say(store, hello, now);
        }
        if now - last < LEAST_MS {
            return Ok(None);
        }
        if let Some((visit, at)) = self.came_home.take_if(|(_, at)| now >= *at)
            && now - at < TELLS_MS
            && let Some(idea) = of_visit(&store.entries()?, visit)
        {
            return self.say(store, idea, now);
        }
        let mut waits = (every(chattiness, store.talks_gladly()?) as f32 * (0.75 + 0.5 * self.luck)) as i64;
        if self.after_hello {
            waits /= 3;
        }
        if hour < 6 {
            waits = waits * 3 / 2;
        }
        if now - last < waits {
            return Ok(None);
        }
        let all = store.entries()?;
        let mut ideas = Vec::new();
        for idea in self.ideas(&all, mascot, now, hour) {
            // Who talks a lot says the same again sooner.
            let rests = match chattiness {
                _ if idea.rests > 90 * DAY_MS => idea.rests,
                Chattiness::Chatty => idea.rests / 2,
                Chattiness::Usual => idea.rests,
                Chattiness::Quiet => idea.rests * 3 / 2,
            };
            let idea = Idea { rests, ..idea };
            if is_rested(store, &idea, now)? {
                ideas.push(idea);
            }
        }
        match self.choose(ideas, now) {
            Some(idea) => self.say(store, idea, now),
            None => Ok(None),
        }
    }

    /// Takes in whether they have gone or come back.
    fn look(&mut self, store: &Store, person: Person, now: i64) -> Result<(), Error> {
        if self.last.is_none() {
            // On its very first day it has just said something else.
            self.last = Some(store.last_said("last")?.unwrap_or(now));
            self.after_hello = true;
            self.back = Some((now, false));
        }
        let slept = self.looked.replace(now).is_some_and(|at| now - at >= AWAY_MS);
        let idle = person.idle.unwrap_or_default();
        if slept || idle.as_millis() as i64 >= AWAY_MS {
            self.was_away = true;
        }
        if self.was_away && idle < LEFT {
            self.was_away = false;
            self.back = Some((now, true));
        }
        Ok(())
    }

    /// Once when they begin the day, and when they come back.
    fn welcomes(&mut self, store: &Store, now: i64, hour: u8) -> Result<Option<Idea>, Error> {
        let Some((came, was_away)) = self.back.take() else { return Ok(None) };
        // Nobody says hello to the one that has just moved in.
        let Some(last) = store.last_said("last")? else { return Ok(None) };
        let is_new = store.last_said("hello")?.is_none_or(|at| now - at >= 9 * HOUR_MS) && now - last >= 4 * HOUR_MS;
        if now - came >= if is_new { GREETS_MS } else { WELCOMES_MS } {
            return Ok(None);
        }
        let hello = match hour {
            _ if !is_new => Hello::Back,
            5..=10 => Hello::Morning,
            11..=17 => Hello::Day,
            _ => Hello::Evening,
        };
        let name = if is_new { "hello" } else { "back" };
        Ok((is_new || was_away).then(|| Idea {
            sort: Sort::Hello,
            name: name.into(),
            rests: 0,
            what: What::Open(Open::Hello(hello)),
        }))
    }

    /// All that it could say.
    fn ideas(&self, all: &[Entry], mascot: Uuid, now: i64, hour: u8) -> Vec<Idea> {
        let mut ideas = Vec::new();
        let once = 400 * DAY_MS;
        for entry in all {
            let (id, event, age) = (entry.id, &entry.event, now - entry.event.at);
            let kind = event.topics.first().map_or("", String::as_str);
            let mut add = |sort, rests, what| ideas.push(Idea { sort, name: format!("event:{}", id.0), rests, what });
            match (event.source, event.who) {
                // What it has heard from a friend, while that is still news.
                (Source::Heard, Who::Mascot(_)) if age < 7 * DAY_MS && !event.fact.ends_with("話をした") => {
                    add(Sort::Heard, once, What::Tells(id));
                }
                (Source::Seen, Who::Owner) if (SETTLES_MS..3 * DAY_MS).contains(&age) => {
                    let made = ["絵", "文章", "作るもの"].contains(&kind);
                    add(if made { Sort::GoesOn } else { Sort::Saw }, once, What::Recalls(id, made));
                }
                (Source::Owner, Who::Owner) if age >= 20 * HOUR_MS && !event.fact.ends_with("話をした") => {
                    add(Sort::Told, 14 * DAY_MS, What::Recalls(id, false));
                }
                _ => {}
            }
        }
        for kind in kinds() {
            ideas.extend((!knows(all, kind)).then(|| asks_for(kind)));
            ideas.extend(own_taste(all, mascot, kind));
        }
        let mut add = |sort, name: &str, days: i64, open| {
            ideas.push(Idea { sort, name: name.into(), rests: days * DAY_MS, what: What::Open(open) });
        };
        for (_, thing) in own(mascot) {
            add(Sort::Thought, &format!("thinks:{thing}"), 8, Open::Thinks(thing));
        }
        for (i, (kind, wish)) in WISHES.iter().enumerate() {
            let thing = own(mascot).into_iter().find(|(of, _)| of == kind).map_or("", |(_, thing)| thing);
            add(Sort::Thought, &format!("wishes:{i}"), 10, Open::Wishes(wish.replace("{}", thing)));
        }
        for (from, to, what) in NOTICES {
            if (*from..*to).contains(&hour) {
                add(Sort::Notice, &format!("notices:{from}"), 2, Open::Notices(what));
            }
        }
        for opener in QUESTIONS.iter().filter(|opener| opener.fits(hour)) {
            if opener.topic.is_none_or(|topic| !knows(all, topic)) {
                add(Sort::Question, opener.name, opener.days, Open::Question(opener.asks));
            }
        }
        for (i, wonder) in WONDERS.iter().enumerate() {
            add(Sort::Wonder, &format!("wonders:{i}"), 21, Open::Wonders(wonder));
        }
        if self.explored.is_some_and(|at| now - at < HOUR_MS) {
            add(Sort::Explored, "explored", 2, Open::HasLookedRound);
        }
        ideas
    }

    /// By chance, and something else than the last times if it can.
    fn choose(&self, mut ideas: Vec<Idea>, now: i64) -> Option<Idea> {
        for before in [&self.before[..], &self.before[..1]] {
            if ideas.iter().any(|idea| !before.contains(&Some(idea.sort))) {
                ideas.retain(|idea| !before.contains(&Some(idea.sort)));
                break;
            }
        }
        let weight = |sort| match sort {
            Sort::Heard => 3.0,
            Sort::GoesOn => 2.5,
            Sort::Explored | Sort::Told | Sort::Favorite | Sort::Question => 1.5,
            Sort::Wonder => 1.2,
            Sort::Notice => 1.0,
            _ => 0.8,
        };
        let sorts: Vec<Sort> = {
            let mut seen = HashSet::new();
            ideas.iter().map(|idea| idea.sort).filter(|sort| seen.insert(*sort)).collect()
        };
        let mut left = chance(now as u64) * sorts.iter().map(|sort| weight(*sort)).sum::<f32>();
        let sort = sorts.iter().find(|sort| {
            left -= weight(**sort);
            left < 0.0
        });
        let sort = *sort.or(sorts.last())?;
        ideas.retain(|idea| idea.sort == sort);
        let which = (chance(now as u64 ^ 0xff) * ideas.len() as f32) as usize;
        Some(ideas.swap_remove(which.min(ideas.len() - 1)))
    }

    fn say(&mut self, store: &mut Store, idea: Idea, now: i64) -> Result<Option<Line>, Error> {
        let atom = |store: &Store, id| Ok::<_, Error>(store.atoms(Listener::Owner, &[id])?.pop());
        // Said or not, it is not to come to its mind again and again.
        store.has_said(&idea.name, now)?;
        let open = match idea.what {
            What::Open(open) => open,
            What::Tells(id) => match atom(store, id)? {
                Some(atom) => Open::Tells(atom),
                None => return Ok(None),
            },
            What::Recalls(id, asks) => match atom(store, id)? {
                Some(atom) => Open::Recalls { atom, asks },
                None => return Ok(None),
            },
        };
        if self.said.take().is_some() {
            // Nobody has said anything to the last one. That is fine, and it talks a little less.
            likes(store, -2)?;
        }
        let topic = match &open {
            Open::Favorite(kind) => Some(*kind),
            Open::Question(asks) => {
                QUESTIONS.iter().find(|opener| opener.asks == *asks).and_then(|opener| opener.topic)
            }
            _ => None,
        };
        self.after_hello = idea.sort == Sort::Hello;
        self.said = (!self.after_hello).then_some(Said { at: now, topic });
        self.last = Some(now);
        self.luck = chance(now as u64 ^ 0xffff);
        self.before = [Some(idea.sort), self.before[0]];
        store.has_said("last", now)?;
        Ok(Some(Line { open, sort: idea.sort }))
    }
}

fn likes(store: &mut Store, more: i16) -> Result<(), Error> {
    let much = i16::from(store.talks_gladly()?) + more;
    store.set_talks_gladly(much.clamp(0, 100) as u8)
}

/// Whether it has not said that for long enough.
fn is_rested(store: &Store, idea: &Idea, now: i64) -> Result<bool, Error> {
    Ok(store.last_said(&idea.name)?.is_none_or(|at| now - at >= idea.rests))
}

/// Whether its person has told it that.
fn knows(all: &[Entry], topic: &str) -> bool {
    all.iter().any(|entry| entry.event.who == Who::Owner && entry.event.topics.first().is_some_and(|t| t == topic))
}

fn asks_for(kind: &'static str) -> Idea {
    Idea {
        sort: Sort::Favorite,
        name: format!("asks:{kind}"),
        rests: 6 * DAY_MS,
        what: What::Open(Open::Favorite(kind)),
    }
}

fn own_taste(all: &[Entry], mascot: Uuid, kind: &str) -> Option<Idea> {
    let (_, thing) = own(mascot).into_iter().find(|(of, _)| *of == kind)?;
    let is_it = |entry: &&Entry| entry.event.who == Who::Myself && entry.event.topics.iter().eq([kind, thing]);
    let id = all.iter().find(is_it)?.id;
    Some(Idea { sort: Sort::Own, name: format!("likes:{kind}"), rests: 21 * DAY_MS, what: What::Tells(id) })
}

/// The best of what has happened while it was out.
fn of_visit(all: &[Entry], visit: Uuid) -> Option<Idea> {
    let value = |entry: &&Entry| match (entry.event.source, entry.event.kind) {
        (Source::Heard, _) if !entry.event.fact.ends_with("話をした") => 5,
        (_, Kind::Quarrelled | Kind::MadeUp) => 4,
        (_, Kind::Played | Kind::Liked) => 3,
        (Source::Heard, _) => 2,
        _ => 1,
    };
    let id = all.iter().filter(|entry| entry.event.visit == Some(visit)).max_by_key(value)?.id;
    Some(Idea { sort: Sort::Visit, name: format!("event:{}", id.0), rests: 0, what: What::Tells(id) })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    Quiet,
    /// For the rest of the day.
    QuietToday,
    /// It may talk again.
    Talk,
}

/// Whether its person wants it to be quiet, in one of the few ways that it understands. It rather misses one than takes something else
/// for it. The menu is always there.
pub fn asks_for_quiet(words: &str) -> Option<Asked> {
    const LONGEST: usize = 20;
    let plain: String = words.chars().filter(|c| c.is_alphanumeric()).collect();
    let plain =
        plain.replace("しずか", "静か").replace("はなし", "話し").replace("だま", "黙").replace("うるさい", "煩い");
    if plain.chars().count() > LONGEST {
        return None;
    }
    let ends = |all: &[&str]| all.iter().any(|end| plain.ends_with(end));
    let may_talk = [
        "話していいよ",
        "話してもいいよ",
        "話しかけていいよ",
        "話しかけてもいいよ",
        "しゃべっていいよ",
        "しゃべってもいいよ",
        "喋っていいよ",
    ];
    if ends(&may_talk) {
        return Some(Asked::Talk);
    }
    let be_quiet = [
        "静かにして",
        "静かにしてね",
        "静かにしてて",
        "静かにしててね",
        "静かにしていて",
        "静かにしてほしい",
        "静かにしてください",
        "静かに",
        "静かにね",
        "話しかけないで",
        "話しかけないでね",
        "ちょっと黙って",
    ];
    let is_loud =
        ["煩い", "煩いよ", "煩いな", "煩いなあ", "ちょっと煩い", "ちょっと煩いよ", "黙って"].contains(&plain.as_str());
    (ends(&be_quiet) || is_loud)
        .then(|| if plain.contains("今日") || plain.contains("きょう") { Asked::QuietToday } else { Asked::Quiet })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{tastes_of, told_by_owner};
    use anone_voice::{Manner, Scene, open};

    const START: i64 = 20_000 * DAY_MS + 9 * HOUR_MS;
    const ME: Uuid = Uuid::from_u128(7);
    const FREE: Person = Person {
        idle: Some(Duration::from_secs(20)),
        is_busy: false,
        is_quiet: false,
        sees: true,
        is_writing: false,
        sleeps: false,
    };

    struct Day {
        chat: Chat,
        store: Store,
        now: i64,
        chattiness: Chattiness,
    }

    impl Day {
        fn new(chattiness: Chattiness) -> Self {
            let mut store = Store::in_memory().unwrap();
            for event in tastes_of(ME, START) {
                store.remember_open(&event, &event.fact).unwrap();
            }
            Self { chat: Chat::default(), store, now: START, chattiness }
        }

        /// All that it says in that time, by which name and when.
        fn goes_by(&mut self, minutes: i64, person: Person) -> Vec<(i64, Line)> {
            let mut said = Vec::new();
            for _ in 0..minutes * 12 {
                self.now += 5000;
                let hour = (self.now % DAY_MS / HOUR_MS) as u8;
                let line = self.chat.next(&mut self.store, ME, person, self.chattiness, (self.now, hour)).unwrap();
                said.extend(line.map(|line| (self.now, line)));
            }
            said
        }

        fn sleeps(&mut self, hours: i64) {
            self.now += hours * HOUR_MS;
        }
    }

    #[test]
    fn it_keeps_still_while_they_have_no_moment() {
        let all = [
            Person { is_quiet: true, ..FREE },
            Person { is_busy: true, ..FREE },
            Person { sees: false, ..FREE },
            Person { is_writing: true, ..FREE },
            Person { sleeps: true, ..FREE },
            Person { idle: Some(Duration::from_secs(1)), ..FREE },
            Person { idle: Some(Duration::from_secs(400)), ..FREE },
        ];
        for person in all {
            let mut day = Day::new(Chattiness::Chatty);
            assert!(day.goes_by(5 * 60, person).is_empty(), "{person:?}");
            assert!(!day.goes_by(60, FREE).is_empty());
        }
    }

    #[test]
    fn who_talks_more_talks_more_and_nobody_talks_all_the_time() {
        let said = [Chattiness::Chatty, Chattiness::Usual, Chattiness::Quiet].map(|chattiness| {
            let said = Day::new(chattiness).goes_by(10 * 60, FREE);
            assert!(said.windows(2).all(|pair| pair[1].0 - pair[0].0 >= LEAST_MS));
            said.len()
        });
        assert!(said[0] > said[1] && said[1] > said[2] && said[2] >= 8, "{said:?}");
        for (more, less) in [(Chattiness::Chatty, Chattiness::Usual), (Chattiness::Usual, Chattiness::Quiet)] {
            assert!(every(more, 0) < every(less, 100), "what it is like stays what it is");
        }
    }

    #[test]
    fn it_says_hello_once_a_day_and_welcomes_them_back() {
        let hello = |said: &[(i64, Line)]| match said.first().map(|(_, line)| &line.open) {
            Some(Open::Hello(hello)) => Some(*hello),
            _ => None,
        };
        let mut day = Day::new(Chattiness::Usual);
        assert_eq!(hello(&day.goes_by(60, FREE)), None, "it has just moved in");
        day.sleeps(1);
        assert_eq!(hello(&day.goes_by(60, FREE)), Some(Hello::Back));
        day.sleeps(21);
        // They begin to work right away.
        assert!(day.goes_by(30, Person { is_busy: true, ..FREE }).is_empty());
        assert_eq!(hello(&day.goes_by(60, FREE)), Some(Hello::Morning));
        day.sleeps(1);
        assert_eq!(hello(&day.goes_by(60, FREE)), Some(Hello::Back));
        // The same after the app has started again.
        day.chat = Chat::default();
        assert_eq!(hello(&day.goes_by(60, FREE)), None);
    }

    #[test]
    fn it_does_not_say_the_same_again_soon() {
        let scene = Scene { to: "レン", is_owner: true, manner: Manner::default(), last: &[], seed: 0 };
        let mut day = Day::new(Chattiness::Chatty);
        let mut seen = HashSet::new();
        for _ in 0..3 {
            for (_, line) in day.goes_by(8 * 60, FREE) {
                if !matches!(line.sort, Sort::Hello | Sort::Notice | Sort::Question) {
                    let text = open(&line.open, &scene);
                    assert!(seen.insert(text.clone()), "{text}");
                }
            }
            day.sleeps(16);
        }
        assert!(seen.len() > 30);
    }

    #[test]
    fn an_answer_makes_it_gladder_and_it_remembers() {
        let mut day = Day::new(Chattiness::Usual);
        let asked = loop {
            let said = day.goes_by(1, FREE);
            if let Some((_, Line { open: Open::Favorite(kind), .. })) = said.last() {
                break *kind;
            }
        };
        let before = day.store.talks_gladly().unwrap();
        let heard = day.chat.heard(&mut day.store, "すいかわり", day.now).unwrap();
        assert_eq!(heard, Some(asked));
        assert_eq!(day.store.talks_gladly().unwrap(), (before + 10).min(100));
        let event = told_by_owner("レン", "すいかわり", heard, day.now).unwrap();
        day.store.remember(&event, &event.fact, None).unwrap();
        for _ in 0..8 {
            let said = day.goes_by(8 * 60, FREE);
            assert!(!said.iter().any(|(_, line)| matches!(line.open, Open::Favorite(kind) if kind == asked)));
            day.sleeps(16);
        }
        assert_eq!(day.chat.heard(&mut day.store, "ねえ", day.now + HOUR_MS).unwrap(), None, "that was long ago");
    }

    #[test]
    fn who_is_ignored_talks_less_but_still_talks() {
        let mut day = Day::new(Chattiness::Quiet);
        for _ in 0..20 {
            day.goes_by(8 * 60, FREE);
            day.sleeps(16);
        }
        assert_eq!(day.store.talks_gladly().unwrap(), 0);
        assert!(day.goes_by(8 * 60, FREE).len() >= 4);
    }

    #[test]
    fn it_understands_when_it_is_to_be_quiet() {
        for words in
            ["静かにして", "しずかにしてね。", "ちょっと静かにしてて", "うるさい！", "だまって", "今は話しかけないで"]
        {
            assert_eq!(asks_for_quiet(words), Some(Asked::Quiet), "{words}");
        }
        assert_eq!(asks_for_quiet("今日は静かにして"), Some(Asked::QuietToday));
        assert_eq!(asks_for_quiet("もう話していいよ"), Some(Asked::Talk));
        for words in ["隣がうるさい", "静かな所が好き", "部屋が静かになった", "黙っていたんだ", "おはよう", ""]
        {
            assert_eq!(asks_for_quiet(words), None, "{words}");
        }
    }
}
