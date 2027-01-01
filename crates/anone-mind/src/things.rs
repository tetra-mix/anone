//! What a mascot comes to wear while it lives: from a friend, from a walk, or from what it cannot stop thinking about. Whatever is not
//! in here is there from the first day. The app gives nothing for the days that pass or for how often someone looks.

use crate::{
    event::{Event, EventId, Feeling, Kind, Source, Who},
    store::{Entry, Error, Store},
};
use rusqlite::params;
use std::collections::HashMap;

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;
/// From one thing to the next, so that each of them is something.
const GAP_MS: i64 = 2 * DAY_MS;
/// It looks round at home first.
const SETTLES_MS: i64 = DAY_MS;
/// It takes that many times for something to be more than a whim, and the same afternoon is one time.
const TIMES: usize = 3;
const APART_MS: i64 = 12 * HOUR_MS;

#[derive(Debug, PartialEq, Eq)]
pub enum Way {
    /// A friend gives it when it is their guest.
    Friend,
    /// It lies there on a walk.
    Walk,
    /// Any of these topics has come up again and again.
    Likes(&'static [&'static str]),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Thing {
    /// As Ambit calls it.
    pub id: &'static str,
    pub name: &'static str,
    pub way: Way,
}

/// In the order in which they come. `wear.json` of the app has the same ones as what comes later.
pub const THINGS: &[Thing] = &[
    Thing { id: "sprout", name: "ふたば", way: Way::Walk },
    Thing { id: "scarf", name: "マフラー", way: Way::Friend },
    Thing { id: "party-hat", name: "とんがりぼうし", way: Way::Friend },
    Thing { id: "soft-headphones", name: "ヘッドホン", way: Way::Likes(&["音楽"]) },
    Thing { id: "flower-crown", name: "はなかんむり", way: Way::Likes(&["花", "春"]) },
    Thing { id: "santa-hat", name: "サンタぼうし", way: Way::Likes(&["冬"]) },
    Thing { id: "crown", name: "おうかん", way: Way::Likes(&["ゲーム"]) },
];

impl Thing {
    /// What a friend may give.
    pub fn gift(id: &str) -> Option<&'static Self> {
        THINGS.iter().find(|thing| thing.id == id && thing.way == Way::Friend)
    }

    /// How it came by it, if that took nobody else.
    fn event(&self, fact: String, topic: Option<&str>, at: i64, from: Vec<EventId>) -> Event {
        let topics = ["手に入れたもの", self.name].into_iter().chain(topic).map(Into::into).collect();
        let (kind, source, who, feeling) = (Kind::Got, Source::Did, Who::Myself, Feeling::Glad);
        Event { at, kind, source, who, fact, topics, feeling, peer: None, visit: None, from }
    }
}

impl Store {
    /// What it has of these things, and how it came by each, for as long as that is in the diary.
    pub fn things(&self) -> Result<HashMap<String, Option<String>>, Error> {
        let mut query =
            self.sql.prepare_cached("select things.id, fact from things left join events on events.id = event")?;
        Ok(query.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<_, _>>()?)
    }

    /// It wears that already. Nothing is ever taken away, whatever is added to the things that come later.
    pub fn keep_thing(&mut self, id: &str) -> Result<(), Error> {
        if THINGS.iter().any(|thing| thing.id == id) {
            self.sql.execute("insert or ignore into things values (?, 0, null, 1)", [id])?;
        }
        Ok(())
    }

    /// What it takes from a friend now. None: it has all that they give, or got something only lately.
    pub fn wants_from_friend(&self, now: i64) -> Result<Option<&'static Thing>, Error> {
        self.next(now, |way| *way == Way::Friend)
    }

    /// Whether there is something to be found out there.
    pub fn could_find(&self, now: i64) -> Result<bool, Error> {
        let first: Option<i64> = self.sql.query_row("select min(at) from events", [], |row| row.get(0))?;
        let has_settled = first.is_some_and(|first| now - first >= SETTLES_MS);
        Ok(has_settled && self.next(now, |way| *way == Way::Walk)?.is_some())
    }

    /// It is back from a walk. True if it has found something.
    pub fn finds(&mut self, now: i64) -> Result<bool, Error> {
        if !self.could_find(now)? {
            return Ok(false);
        }
        let Some(thing) = self.next(now, |way| *way == Way::Walk)? else { return Ok(false) };
        let event = thing.event(format!("おさんぽで{}を見つけた", thing.name), None, now, vec![]);
        self.get_thing(thing, &event)?;
        Ok(true)
    }

    /// It gets what goes with something that it cannot stop thinking about. True if there was such a thing.
    pub fn takes_to(&mut self, now: i64) -> Result<bool, Error> {
        let memories = self.entries()?;
        let wish = |way: &Way| match way {
            Way::Likes(topics) => topics.iter().find_map(|topic| Some((*topic, often(&memories, topic)?))),
            _ => None,
        };
        let Some(thing) = self.next(now, |way| wish(way).is_some())? else { return Ok(false) };
        let Some((topic, because)) = wish(&thing.way) else { return Ok(false) };
        // Only for its person if any of that is.
        let event = thing.event(format!("{topic}に夢中で、{}を手に入れた", thing.name), Some(topic), now, because);
        self.get_thing(thing, &event)?;
        Ok(true)
    }

    /// `event` says how it came by it.
    pub fn get_thing(&mut self, thing: &Thing, event: &Event) -> Result<(), Error> {
        let id = self.remember(event, &event.fact, None)?;
        self.sql.execute("insert or ignore into things values (?, ?, ?, 0)", params![thing.id, event.at, id.0])?;
        Ok(())
    }

    /// Something new that its person has not been told of. It comes up once. None in there: it is not to be talked about any more.
    pub fn shows_thing(&mut self) -> Result<Option<Option<EventId>>, Error> {
        let sql = "update things set shown = 1 where id = (select id from things where shown = 0 order by at limit 1) returning event";
        let mut query = self.sql.prepare_cached(sql)?;
        let mut shown = query.query_map([], |row| Ok(row.get::<_, Option<i64>>(0)?.map(EventId)))?;
        Ok(shown.next().transpose()?)
    }

    fn next(&self, now: i64, comes: impl Fn(&Way) -> bool) -> Result<Option<&'static Thing>, Error> {
        let last: Option<i64> = self.sql.query_row("select max(at) from things", [], |row| row.get(0))?;
        if last.is_some_and(|last| now - last < GAP_MS) {
            return Ok(None);
        }
        let has = self.things()?;
        Ok(THINGS.iter().find(|thing| !has.contains_key(thing.id) && comes(&thing.way)))
    }
}

/// The times that it came up, if that was often enough. `memories` has the latest first.
fn often(memories: &[Entry], topic: &str) -> Option<Vec<EventId>> {
    let mut times: Vec<&Entry> = Vec::new();
    for entry in memories.iter().filter(|entry| entry.event.topics.iter().skip(1).any(|t| t == topic)) {
        if times.last().is_none_or(|last| last.event.at - entry.event.at >= APART_MS) {
            times.push(entry);
        }
    }
    (times.len() >= TIMES).then(|| times[..TIMES].iter().map(|entry| entry.id).collect())
}
