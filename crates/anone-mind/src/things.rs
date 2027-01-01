//! What a mascot comes by while it lives: from a friend, on a walk, or from a shop that only mascots know. It earns what that takes with
//! what it does itself, and never with the days that pass or with how often someone looks. It is at the shop when it is at its computer.
//! Its person gets to see none of that: no shop, no prices and no points. Whatever is not in here is there from the first day.

use crate::{
    event::{Event, EventId, Feeling, Kind, Source, Who},
    store::{Entry, Error, Store},
};
use rusqlite::{OptionalExtension, params};
use std::collections::HashMap;

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 24 * HOUR_MS;
/// From one thing to the next, so that each of them is something.
const GAP_MS: i64 = 2 * DAY_MS;
/// It looks round at home first.
const SETTLES_MS: i64 = DAY_MS;
/// What it can earn in a day. However long the app runs, it gets something every other day or so.
const MOST_A_DAY: u64 = 20;
/// From when it pays for something until it has it.
const ARRIVES_MS: i64 = 3 * HOUR_MS;
/// It takes that many times for something to be more than a whim, and the same afternoon is one time.
const TIMES: usize = 3;
const APART_MS: i64 = 12 * HOUR_MS;

#[derive(Debug, PartialEq, Eq)]
pub enum Way {
    /// Only a friend gives it. It buys that for its friends, and never for itself.
    Friend { price: u64 },
    /// It lies there on a walk.
    Walk,
    /// It buys that. Something to wear only once any of these topics has come up again and again.
    Shop { price: u64, likes: &'static [&'static str] },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Thing {
    /// As Ambit calls it.
    pub id: &'static str,
    pub name: &'static str,
    /// It has that to do with, and does not wear it. Then nobody is told that it has come. It is just there one day.
    pub is_toy: bool,
    pub way: Way,
}

const fn to_wear(id: &'static str, name: &'static str, way: Way) -> Thing {
    Thing { id, name, is_toy: false, way }
}

const fn toy(id: &'static str, name: &'static str, price: u64) -> Thing {
    Thing { id, name, is_toy: true, way: Way::Shop { price, likes: &[] } }
}

pub const BOOK: &str = "book";
pub const MAGNIFIER: &str = "magnifier";

/// In the order in which they come. `wear.json` of the app has what is to wear of it as what comes later. The ball and
/// the computer are there from the first day.
pub const THINGS: &[Thing] = &[
    to_wear("sprout", "ふたば", Way::Walk),
    to_wear("scarf", "マフラー", Way::Friend { price: 20 }),
    to_wear("party-hat", "とんがりぼうし", Way::Friend { price: 20 }),
    to_wear("flower-crown", "はなかんむり", Way::Shop { price: 40, likes: &["花", "春"] }),
    to_wear("santa-hat", "サンタぼうし", Way::Shop { price: 40, likes: &["冬"] }),
    to_wear("soft-headphones", "ヘッドホン", Way::Shop { price: 60, likes: &["音楽"] }),
    to_wear("crown", "おうかん", Way::Shop { price: 80, likes: &["ゲーム"] }),
    toy(BOOK, "本", 20),
    toy(MAGNIFIER, "虫眼鏡", 30),
];

/// Something that it has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Has {
    /// How it came by it, for as long as that is in the diary.
    pub from: Option<String>,
    /// Its person has not looked at it yet.
    pub is_new: bool,
}

impl Thing {
    /// What a friend may give.
    pub fn gift(id: &str) -> Option<&'static Self> {
        THINGS.iter().find(|thing| thing.id == id && thing.way != Way::Walk)
    }

    /// How it came by it, if that took nobody else.
    fn event(&self, fact: String, topic: Option<&str>, at: i64, from: Vec<EventId>) -> Event {
        let topics = ["手に入れたもの", self.name].into_iter().chain(topic).map(Into::into).collect();
        let (kind, source, who, feeling) = (Kind::Got, Source::Did, Who::Myself, Feeling::Glad);
        Event { at, kind, source, who, fact, topics, feeling, peer: None, visit: None, from }
    }
}

impl Store {
    /// What it has of these things.
    pub fn things(&self) -> Result<HashMap<String, Has>, Error> {
        let mut query = self
            .sql
            .prepare_cached("select things.id, fact, news from things left join events on events.id = event")?;
        let has = query
            .query_map([], |row| Ok((row.get(0)?, Has { from: row.get(1)?, is_new: row.get::<_, i64>(2)? > 0 })))?;
        Ok(has.collect::<Result<_, _>>()?)
    }

    /// It wears that already. Nothing is ever taken away, whatever is added to the things that come later.
    pub fn keep_thing(&mut self, id: &str) -> Result<(), Error> {
        if THINGS.iter().any(|thing| thing.id == id) {
            self.sql.execute("insert or ignore into things values (?, 0, null, 0)", [id])?;
        }
        Ok(())
    }

    /// What it takes of what a friend has for it. None: it has all of that, or got something only lately.
    pub fn takes(&self, offered: &[String], now: i64) -> Result<Option<&'static Thing>, Error> {
        self.next(now, |thing| Thing::gift(thing.id).is_some() && offered.iter().any(|id| id == thing.id))
    }

    /// What it has for its friends.
    pub fn spares(&self) -> Result<Vec<&'static Thing>, Error> {
        let mut query = self.sql.prepare_cached("select id from spares")?;
        let ids: Vec<String> = query.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?;
        Ok(THINGS.iter().filter(|thing| ids.iter().any(|id| id == thing.id)).collect())
    }

    /// It has given that to a friend. False if it did not have any to give.
    pub fn gives(&mut self, thing: &Thing) -> Result<bool, Error> {
        Ok(self.sql.execute("delete from spares where id = ?", [thing.id])? > 0)
    }

    /// Whether there is something to be found out there.
    pub fn could_find(&self, now: i64) -> Result<bool, Error> {
        let first: Option<i64> = self.sql.query_row("select min(at) from events", [], |row| row.get(0))?;
        let has_settled = first.is_some_and(|first| now - first >= SETTLES_MS);
        Ok(has_settled && self.next(now, |thing| thing.way == Way::Walk)?.is_some())
    }

    /// It is back from a walk. True if it has found something.
    pub fn finds(&mut self, now: i64) -> Result<bool, Error> {
        if !self.could_find(now)? {
            return Ok(false);
        }
        let Some(thing) = self.next(now, |thing| thing.way == Way::Walk)? else { return Ok(false) };
        let event = thing.event(format!("おさんぽで{}を見つけた", thing.name), None, now, vec![]);
        self.get_thing(thing, &event)?;
        Ok(true)
    }

    /// It has done something that is worth this much.
    pub fn earns(&mut self, points: u64, now: i64) -> Result<(), Error> {
        let since = self.get("earns_since")? as i64;
        // The clock of the PC may have been put back.
        let is_new_day = now - since >= DAY_MS || now < since;
        if is_new_day {
            self.set("earns_since", now as u64)?;
        }
        let today = if is_new_day { 0 } else { self.get("earned_today")? };
        let points = points.min(MOST_A_DAY.saturating_sub(today));
        self.set("earned_today", today + points)?;
        self.set("points", self.get("points")? + points)
    }

    /// It is at its computer. True if it has bought what it would like to have most. While it cannot pay for that, it saves up.
    pub fn browses(&mut self, now: i64) -> Result<bool, Error> {
        if self.ordered()?.is_some() {
            return Ok(false);
        }
        let Some((thing, price)) = self.wishes()? else { return Ok(false) };
        let points = self.get("points")?;
        if points < price {
            return Ok(false);
        }
        let tx = self.sql.transaction()?;
        tx.execute("update settings set value = ? where name = 'points'", [(points - price) as i64])?;
        tx.execute("insert into orders values (?, ?)", params![thing.id, now + ARRIVES_MS])?;
        tx.commit()?;
        Ok(true)
    }

    /// What it has bought is here, if it is time. None for what it does not keep: that is for a friend, and nobody needs to know.
    pub fn unpacks(&mut self, now: i64) -> Result<Option<&'static Thing>, Error> {
        let Some((id, arrives)) = self.ordered()? else { return Ok(None) };
        // See above about the clock.
        if (arrives - ARRIVES_MS..arrives).contains(&now) {
            return Ok(None);
        }
        self.sql.execute("delete from orders where id = ?", [&id])?;
        let Some(thing) = THINGS.iter().find(|thing| thing.id == id) else { return Ok(None) };
        if matches!(thing.way, Way::Friend { .. }) || self.things()?.contains_key(thing.id) {
            self.sql.execute("insert or ignore into spares values (?)", [thing.id])?;
            return Ok(None);
        }
        // Only for its person if any of that is.
        let why = self.reason(&thing.way)?;
        let (fact, topic, because) = match why {
            Some((topic, because)) => (format!("{topic}に夢中で、{}を手に入れた", thing.name), Some(topic), because),
            None => (format!("{}を手に入れた", thing.name), None, vec![]),
        };
        self.get_thing(thing, &thing.event(fact, topic, now, because))?;
        Ok(Some(thing))
    }

    fn ordered(&self) -> Result<Option<(String, i64)>, Error> {
        let mut query = self.sql.prepare_cached("select id, arrives from orders limit 1")?;
        Ok(query.query_row([], |row| Ok((row.get(0)?, row.get(1)?))).optional()?)
    }

    /// What it would like to have most: what goes with something that it cannot stop thinking about, then something for the next
    /// friend that it sees, then any toy. After that it puts by one of each for its friends.
    fn wishes(&self) -> Result<Option<(&'static Thing, u64)>, Error> {
        let (has, spares) = (self.things()?, self.spares()?);
        for thing in THINGS.iter().filter(|thing| !has.contains_key(thing.id)) {
            if let Way::Shop { price, .. } = thing.way
                && self.reason(&thing.way)?.is_some()
            {
                return Ok(Some((thing, price)));
            }
        }
        let for_friend = THINGS.iter().find_map(|thing| match thing.way {
            _ if spares.contains(&thing) => None,
            Way::Friend { price } => Some((thing, price)),
            Way::Shop { price, .. } if has.contains_key(thing.id) => Some((thing, price)),
            _ => None,
        });
        let for_friend = if self.knows_someone()? { for_friend } else { None };
        if spares.is_empty() && for_friend.is_some() {
            return Ok(for_friend);
        }
        let toy = THINGS.iter().find_map(|thing| match thing.way {
            Way::Shop { price, .. } if thing.is_toy && !has.contains_key(thing.id) => Some((thing, price)),
            _ => None,
        });
        Ok(toy.or(for_friend))
    }

    /// It has had to do with another mascot.
    fn knows_someone(&self) -> Result<bool, Error> {
        Ok(self.sql.query_row("select exists (select 1 from events where peer is not null)", [], |row| row.get(0))?)
    }

    fn reason(&self, way: &Way) -> Result<Reason, Error> {
        let Way::Shop { likes, .. } = way else { return Ok(None) };
        if likes.is_empty() {
            return Ok(None);
        }
        let memories = self.entries()?;
        Ok(likes.iter().find_map(|topic| Some((*topic, often(&memories, topic)?))))
    }

    /// `event` says how it came by it.
    pub fn get_thing(&mut self, thing: &Thing, event: &Event) -> Result<(), Error> {
        let id = self.remember(event, &event.fact, None)?;
        let news = if thing.is_toy { 0 } else { 2 };
        self.sql
            .execute("insert or ignore into things values (?, ?, ?, ?)", params![thing.id, event.at, id.0, news])?;
        Ok(())
    }

    /// The oldest thing that its person has not been told of, and what there is to say about that, if it is still in the diary.
    pub fn thing_to_tell(&self) -> Result<Option<(&'static Thing, Option<EventId>)>, Error> {
        let mut query = self.sql.prepare_cached("select id, event from things where news = 2 order by at, id")?;
        let all = query.query_map([], |row| Ok((row.get::<_, String>(0)?, row.get::<_, Option<i64>>(1)?)))?;
        for one in all {
            let (id, event) = one?;
            // An app before this one may have known others.
            if let Some(thing) = THINGS.iter().find(|thing| thing.id == id) {
                return Ok(Some((thing, event.map(EventId))));
            }
        }
        Ok(None)
    }

    /// Its person knows that it has that.
    pub fn told_of_thing(&mut self, id: &str) -> Result<(), Error> {
        self.sql.execute("update things set news = min(news, 1) where id = ?", [id])?;
        Ok(())
    }

    /// They have also looked at it in the wardrobe, so it is nothing new any more.
    pub fn has_seen_thing(&mut self, id: &str) -> Result<(), Error> {
        self.sql.execute("update things set news = 0 where id = ?", [id])?;
        Ok(())
    }

    fn next(&self, now: i64, comes: impl Fn(&Thing) -> bool) -> Result<Option<&'static Thing>, Error> {
        let last: Option<i64> = self.sql.query_row("select max(at) from things", [], |row| row.get(0))?;
        if last.is_some_and(|last| now - last < GAP_MS) {
            return Ok(None);
        }
        let has = self.things()?;
        Ok(THINGS.iter().find(|thing| !has.contains_key(thing.id) && comes(thing)))
    }
}

/// What it cannot stop thinking about, and where that comes up.
type Reason = Option<(&'static str, Vec<EventId>)>;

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
