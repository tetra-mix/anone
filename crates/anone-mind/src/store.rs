//! Where a mascot keeps what it remembers: one file for each profile, on this PC only.

use crate::{
    event::{Event, EventId, Feeling, Kind, Source, Who},
    meaning::Meaning,
    policy::{HOLD_MS, Share},
    words::{is_sensitive, keeps_secret},
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, params};
use std::{collections::HashMap, fmt, path::Path};
use uuid::Uuid;

const DAY_MS: i64 = 24 * 3_600_000;
const KEEP_MS: i64 = 90 * DAY_MS;
const MOST_EVENTS: i64 = 5_000;

/// A step that was once released is never changed. New ones go at the end.
const SHAPES: &[&str] = &["
    create table events (
        id integer primary key autoincrement, at integer not null, kind text not null, source text not null, who text not null,
        fact text not null, topics text not null, feeling text not null, peer text, visit text
    );
    create index events_at on events(at);
    create table event_from (
        event integer not null references events(id) on delete cascade, origin integer not null references events(id) on delete cascade,
        primary key (event, origin)
    ) without rowid;
    create index event_origin on event_from(origin);
    create table diary (
        event integer primary key references events(id) on delete cascade, text text not null, share text not null,
        left_ms integer not null, revision integer not null
    );
    create table notes (id integer primary key autoincrement, text text not null, topic text not null, who text not null, at integer not null);
    create table note_from (
        note integer not null references notes(id) on delete cascade, event integer not null references events(id) on delete cascade,
        primary key (note, event)
    ) without rowid;
    create index note_event on note_from(event);
    create table receipts (
        message text primary key, event integer not null, peer text not null, at integer not null
    );
    create table goals (
        id integer primary key autoincrement, kind text not null, peer text, state text not null, not_before integer not null,
        expires_at integer not null, ended_at integer
    );
    create table goal_from (
        goal integer not null references goals(id) on delete cascade, event integer not null references events(id) on delete cascade,
        primary key (goal, event)
    ) without rowid;
    create index goal_event on goal_from(event);
    create table settings (name text primary key, value integer not null);
",
    // The apps that it may look at.
    "create table permits (app text primary key) without rowid;",
    // What each fact means, as far as the model on this PC has read it.
    "create table meanings (event integer primary key references events(id) on delete cascade, model text not null, place blob not null);",
    // What it has come to wear since the first day, see things.rs. `news`: 2 until its person has been told, 1 until they have
    // looked at it in the wardrobe, and then 0. It keeps that, also when it does not remember how it came by it.
    "create table things (
        id text primary key, at integer not null, event integer references events(id) on delete set null, news integer not null
    ) without rowid;",
    // Friends used to be told only once the person had switched that on. For whoever had not, all that is there is crossed out.
    "update diary set share = 'blocked', left_ms = 0 where share <> 'private'
        and not exists (select 1 from settings where name = 'shares' and value = 1)
        and event not in (select id from events where source = 'heard');
    update settings set name = 'explained' where name = 'shares' and value = 1;
    delete from settings where name = 'shares';",
    // What it has paid for, until it arrives. Whoever had all the toys before they were to be bought keeps them.
    "create table orders (id text primary key, arrives integer not null) without rowid;
    insert or ignore into things select id, 0, null, 0 from (select 'book' as id union select 'magnifier')
        where exists (select 1 from events);",
    // What it has for its friends.
    "create table spares (id text primary key) without rowid;",
];

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error("it was written by a newer app")]
    Newer,
}

/// An event as it stands in the diary.
#[derive(Clone, PartialEq)]
pub struct Entry {
    pub id: EventId,
    pub event: Event,
    /// In its own words. What is looked up and told is the fact, so that those words never turn into one.
    pub text: String,
    pub share: Share,
    pub revision: u32,
}

/// What it has made of several events while it slept.
#[derive(Clone, PartialEq)]
pub struct Note {
    pub id: i64,
    pub text: String,
    pub topic: String,
    pub who: Who,
    pub at: i64,
    /// The latest first.
    pub events: Vec<EventId>,
}

impl fmt::Debug for Entry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Entry({:?}, {:?})", self.id, self.share)
    }
}

impl fmt::Debug for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Note({}, {:?})", self.id, self.events)
    }
}

pub struct Store {
    pub(crate) sql: Connection,
}

impl Store {
    pub fn open(file: &Path) -> Result<Self, Error> {
        let sql = Connection::open(file)?;
        sql.pragma_update(None, "journal_mode", "wal")?;
        Self::with(sql)
    }

    pub fn in_memory() -> Result<Self, Error> {
        Self::with(Connection::open_in_memory()?)
    }

    fn with(mut sql: Connection) -> Result<Self, Error> {
        sql.pragma_update(None, "foreign_keys", true)?;
        // What is deleted is gone from the file, too.
        sql.pragma_update(None, "secure_delete", true)?;
        let known: usize = sql.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if known > SHAPES.len() {
            return Err(Error::Newer);
        }
        for (i, shape) in SHAPES.iter().enumerate().skip(known) {
            let tx = sql.transaction()?;
            tx.execute_batch(shape)?;
            tx.pragma_update(None, "user_version", i + 1)?;
            tx.commit()?;
        }
        Ok(Self { sql })
    }

    /// Writes down what has happened. `said` is what it was taken from, if anyone has said anything: it is only looked at, to see
    /// whether it is a secret.
    pub fn remember(&mut self, event: &Event, text: &str, said: Option<&str>) -> Result<EventId, Error> {
        let is_private = said.is_some_and(|said| keeps_secret(said) || is_sensitive(said))
            || is_sensitive(&event.fact)
            || event.topics.iter().any(|topic| is_sensitive(topic));
        self.put_down(event, text, if is_private { Share::Private } else { Share::Held { left_ms: HOLD_MS } })
    }

    /// The same, and nobody else is told until the person says so. For what it only guesses.
    pub fn remember_private(&mut self, event: &Event, text: &str) -> Result<EventId, Error> {
        self.put_down(event, text, Share::Private)
    }

    /// The same, and it may be told at once. For what has nothing to do with the person, such as what it is born with.
    pub fn remember_open(&mut self, event: &Event, text: &str) -> Result<EventId, Error> {
        self.put_down(event, text, Share::Shareable)
    }

    fn put_down(&mut self, event: &Event, text: &str, share: Share) -> Result<EventId, Error> {
        let tx = self.sql.transaction()?;
        tx.execute(
            "insert into events (at, kind, source, who, fact, topics, feeling, peer, visit) values (?, ?, ?, ?, ?, ?, ?, ?, ?)",
            params![
                event.at,
                event.kind.name(),
                event.source.name(),
                event.who.store(),
                event.fact,
                event.topics.join("\n"),
                event.feeling.name(),
                event.peer.map(|id| id.to_string()),
                event.visit.map(|id| id.to_string()),
            ],
        )?;
        let id = EventId(tx.last_insert_rowid());
        for origin in &event.from {
            tx.execute("insert into event_from values (?, ?)", params![id.0, origin.0])?;
        }
        let (name, left) = share.store();
        tx.execute("insert into diary values (?, ?, ?, ?, 1)", params![id.0, text, name, left])?;
        tx.commit()?;
        Ok(id)
    }

    pub fn entry(&self, id: EventId) -> Result<Option<Entry>, Error> {
        let mut query = self.sql.prepare_cached(&format!("{ENTRY} where e.id = ?"))?;
        let Some(mut entry) = query.query_row([id.0], read).optional()? else { return Ok(None) };
        entry.event.from = self.origins(id)?;
        Ok(Some(entry))
    }

    /// All of it, the latest first. There are a few thousand at most.
    pub fn entries(&self) -> Result<Vec<Entry>, Error> {
        let mut query = self.sql.prepare_cached(&format!("{ENTRY} order by e.at desc, e.id desc"))?;
        let entries = query.query_map([], read)?.collect::<Result<_, _>>()?;
        Ok(entries)
    }

    /// Some facts that `model` has not read yet, the latest first. What another model has read does not count, and goes.
    pub fn unread(&mut self, model: &str, most: usize) -> Result<Vec<(EventId, String)>, Error> {
        self.sql.execute("delete from meanings where model != ?", [model])?;
        let mut query = self.sql.prepare_cached(
            "select id, fact from events where id not in (select event from meanings) order by at desc, id desc limit ?",
        )?;
        let unread = query.query_map([most as i64], |row| Ok((EventId(row.get(0)?), row.get(1)?)))?;
        Ok(unread.collect::<Result<_, _>>()?)
    }

    /// Keeps what `fact` means. It does nothing if the event is gone or says something else by now.
    pub fn has_read(&mut self, id: EventId, fact: &str, model: &str, meaning: &Meaning) -> Result<(), Error> {
        self.sql.execute(
            "insert or replace into meanings select id, ?, ? from events where id = ? and fact = ?",
            params![model, meaning.bytes(), id.0, fact],
        )?;
        Ok(())
    }

    /// How close everything that it has read comes to `meaning`.
    pub(crate) fn alike(&self, meaning: &Meaning) -> Result<HashMap<EventId, f32>, Error> {
        let mut query = self.sql.prepare_cached("select event, place from meanings")?;
        let rows = query.query_map([], |row| {
            let place = Meaning::from_bytes(row.get_ref(1)?.as_blob()?);
            Ok((EventId(row.get(0)?), place.map_or(0.0, |place| place.is_like(meaning))))
        })?;
        Ok(rows.collect::<Result<_, _>>()?)
    }

    fn origins(&self, id: EventId) -> Result<Vec<EventId>, Error> {
        let mut query = self.sql.prepare_cached("select origin from event_from where event = ?")?;
        let origins = query.query_map([id.0], |row| row.get(0).map(EventId))?.collect::<Result<_, _>>()?;
        Ok(origins)
    }

    /// The event and all that it comes from, however far back.
    pub(crate) fn with_origins(&self, id: EventId) -> Result<Vec<EventId>, Error> {
        let mut query = self.sql.prepare_cached(
            "with recursive back(id) as (select ? union select origin from event_from join back on event = back.id) select id from back",
        )?;
        let all = query.query_map([id.0], |row| row.get(0).map(EventId))?.collect::<Result<_, _>>()?;
        Ok(all)
    }

    /// Forgets it, and all that has come of it. Nothing of it can be told from then on.
    pub fn forget(&mut self, id: EventId) -> Result<(), Error> {
        let tx = self.sql.transaction()?;
        forget(&tx, id)?;
        tx.commit()?;
        self.take_back()
    }

    /// Forgets all that has to do with a mascot and its person, once they are no friends any more.
    pub fn forget_friend(&mut self, mascot: Uuid, person: Uuid) -> Result<(), Error> {
        let tx = self.sql.transaction()?;
        let ids: Vec<i64> = tx
            .prepare("select id from events where peer = ?1 or who = ?2 or who = ?3")?
            .query_map(params![mascot.to_string(), Who::Mascot(mascot).store(), Who::Friend(person).store()], |row| {
                row.get(0)
            })?
            .collect::<Result<_, _>>()?;
        for id in ids {
            forget(&tx, EventId(id))?;
        }
        tx.execute("delete from receipts where peer = ?", [person.to_string()])?;
        tx.commit()?;
        self.take_back()
    }

    /// The person says how it was. What came of the old words goes, and the new ones have to wait again.
    pub fn correct(&mut self, id: EventId, fact: &str) -> Result<(), Error> {
        let Some(entry) = self.entry(id)? else { return Ok(()) };
        let tx = self.sql.transaction()?;
        for came_of_it in came_of(&tx, id)? {
            forget(&tx, came_of_it)?;
        }
        tx.execute("delete from notes where id in (select note from note_from where event = ?)", [id.0])?;
        tx.execute("update events set fact = ?, topics = '' where id = ?", params![fact, id.0])?;
        tx.execute("delete from meanings where event = ?", [id.0])?;
        tx.execute("update diary set text = ?, revision = revision + 1 where event = ?", params![fact, id.0])?;
        tx.commit()?;
        if is_sensitive(fact) {
            self.put_share(id, Share::Private)?;
        } else if matches!(entry.share, Share::Shareable | Share::Held { .. }) {
            self.put_share(id, Share::Held { left_ms: HOLD_MS })?;
        }
        self.take_back()
    }

    pub(crate) fn put_share(&mut self, id: EventId, share: Share) -> Result<(), Error> {
        let (name, left) = share.store();
        self.sql.execute("update diary set share = ?, left_ms = ? where event = ?", params![name, left, id.0])?;
        Ok(())
    }

    pub(crate) fn held(&self) -> Result<HashMap<EventId, i64>, Error> {
        let mut query = self.sql.prepare_cached("select event, left_ms from diary where share = 'held'")?;
        let held = query.query_map([], |row| Ok((EventId(row.get(0)?), row.get(1)?)))?.collect::<Result<_, _>>()?;
        Ok(held)
    }

    pub(crate) fn get(&self, name: &str) -> Result<u64, Error> {
        let value: Option<i64> =
            self.sql.query_row("select value from settings where name = ?", [name], |row| row.get(0)).optional()?;
        Ok(value.unwrap_or(0) as u64)
    }

    pub(crate) fn has(&self, name: &str) -> Result<bool, Error> {
        Ok(self.sql.query_row("select exists (select 1 from settings where name = ?)", [name], |row| row.get(0))?)
    }

    pub(crate) fn set(&mut self, name: &str, value: u64) -> Result<(), Error> {
        self.sql.execute("insert or replace into settings values (?, ?)", params![name, value as i64])?;
        Ok(())
    }

    /// When it last said that to its person by itself. `what` only names it, and holds nothing that anyone has said.
    pub fn last_said(&self, what: &str) -> Result<Option<i64>, Error> {
        let name = format!("said:{what}");
        Ok(if self.has(&name)? { Some(self.get(&name)? as i64) } else { None })
    }

    pub fn has_said(&mut self, what: &str, at: i64) -> Result<(), Error> {
        self.set(&format!("said:{what}"), at.max(0) as u64)
    }

    /// How much it likes to talk with its person by now, from 0 to 100. It begins in the middle.
    pub fn talks_gladly(&self) -> Result<u8, Error> {
        Ok(if self.has("talks_gladly")? { self.get("talks_gladly")?.min(100) as u8 } else { 50 })
    }

    pub fn set_talks_gladly(&mut self, much: u8) -> Result<(), Error> {
        self.set("talks_gladly", much.min(100).into())
    }

    /// What it has told whom. Call it once the other side has shown it.
    pub fn has_told(&mut self, message: Uuid, events: &[EventId], friend: Uuid, at: i64) -> Result<(), Error> {
        for (i, event) in events.iter().enumerate() {
            self.sql.execute(
                "insert or ignore into receipts values (?, ?, ?, ?)",
                params![format!("{message}:{i}"), event.0, friend.to_string(), at],
            )?;
        }
        Ok(())
    }

    /// Who has heard of it, and when.
    pub fn told(&self, event: EventId) -> Result<Vec<(Uuid, i64)>, Error> {
        let mut query = self.sql.prepare_cached("select peer, at from receipts where event = ? order by at")?;
        let told: Vec<(String, i64)> =
            query.query_map([event.0], |row| Ok((row.get(0)?, row.get(1)?)))?.collect::<Result<_, _>>()?;
        Ok(told.into_iter().filter_map(|(peer, at)| Some((peer.parse().ok()?, at))).collect())
    }

    /// Whether it may look at windows at all. Off to begin with.
    pub fn looks(&self) -> Result<bool, Error> {
        Ok(self.get("looks")? == 1)
    }

    pub fn set_looks(&mut self, on: bool) -> Result<(), Error> {
        self.set("looks", u64::from(on))
    }

    /// The apps whose windows it may look at.
    pub fn permits(&self) -> Result<Vec<String>, Error> {
        let mut query = self.sql.prepare_cached("select app from permits order by app")?;
        Ok(query.query_map([], |row| row.get(0))?.collect::<Result<_, _>>()?)
    }

    pub fn set_permit(&mut self, app: &str, on: bool) -> Result<(), Error> {
        let sql = if on { "insert or ignore into permits values (?)" } else { "delete from permits where app = ?" };
        self.sql.execute(sql, [app])?;
        Ok(())
    }

    pub fn notes(&self) -> Result<Vec<Note>, Error> {
        let mut query =
            self.sql.prepare_cached("select id, text, topic, who, at from notes order by at desc, id desc")?;
        let rows: Vec<(i64, String, String, String, i64)> = query
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?, row.get(3)?, row.get(4)?)))?
            .collect::<Result<_, _>>()?;
        let mut from = self.sql.prepare_cached(
            "select event from note_from join events on events.id = event where note = ? order by at desc, event desc",
        )?;
        let mut notes = Vec::new();
        for (id, text, topic, who, at) in rows {
            let events = from.query_map([id], |row| row.get(0).map(EventId))?.collect::<Result<_, _>>()?;
            notes.extend(Who::load(&who).map(|who| Note { id, text, topic, who, at, events }));
        }
        Ok(notes)
    }

    /// Replaces what it had made of the same thing before.
    pub fn note(&mut self, text: &str, topic: &str, who: Who, at: i64, events: &[EventId]) -> Result<(), Error> {
        let tx = self.sql.transaction()?;
        tx.execute("delete from notes where topic = ? and who = ?", params![topic, who.store()])?;
        tx.execute(
            "insert into notes (text, topic, who, at) values (?, ?, ?, ?)",
            params![text, topic, who.store(), at],
        )?;
        let id = tx.last_insert_rowid();
        for event in events {
            tx.execute("insert into note_from values (?, ?)", params![id, event.0])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Lets go of what is long past, but not of how it came by what it wears.
    pub fn tidy(&mut self, now: i64) -> Result<(), Error> {
        let tx = self.sql.transaction()?;
        let old: Vec<i64> = tx
            .prepare(
                "with recursive kept(id) as (
                    select event from things where event is not null union select origin from event_from join kept on event = kept.id
                ) select id from events where (at < ? or id not in (select id from events order by at desc limit ?))
                    and id not in (select id from kept)",
            )?
            .query_map(params![now - KEEP_MS, MOST_EVENTS], |row| row.get(0))?
            .collect::<Result<_, _>>()?;
        for id in old {
            forget(&tx, EventId(id))?;
        }
        tx.execute("delete from settings where name like 'said:%' and value < ?", [now - KEEP_MS])?;
        tx.commit()?;
        Ok(())
    }
}

const ENTRY: &str = "select e.id, e.at, e.kind, e.source, e.who, e.fact, e.topics, e.feeling, e.peer, e.visit,
    d.text, d.share, d.left_ms, d.revision from events e join diary d on d.event = e.id";

fn read(row: &Row) -> rusqlite::Result<Entry> {
    let text = |i: usize| row.get::<_, String>(i);
    let id = |i: usize| row.get::<_, Option<String>>(i).map(|id| id.and_then(|id| id.parse().ok()));
    let source = Source::named(&text(3)?);
    let who = Who::load(&text(4)?);
    let share = Share::load(&text(11)?, row.get(12)?);
    let event = Event {
        at: row.get(1)?,
        kind: Kind::named(&text(2)?).unwrap_or(Kind::Talked),
        // If that cannot be read, it is the one that is told to nobody.
        source: source.unwrap_or(Source::Heard),
        who: who.unwrap_or(Who::Owner),
        fact: text(5)?,
        topics: text(6)?.lines().map(Into::into).collect(),
        feeling: Feeling::named(&text(7)?).unwrap_or_default(),
        peer: id(8)?,
        visit: id(9)?,
        from: Vec::new(),
    };
    Ok(Entry { id: EventId(row.get(0)?), event, text: text(10)?, share, revision: row.get(13)? })
}

fn came_of(tx: &Transaction, id: EventId) -> Result<Vec<EventId>, Error> {
    let mut query = tx.prepare_cached("select event from event_from where origin = ?")?;
    let all = query.query_map([id.0], |row| row.get(0).map(EventId))?.collect::<Result<_, _>>()?;
    Ok(all)
}

fn forget(tx: &Transaction, id: EventId) -> Result<(), Error> {
    for came_of_it in came_of(tx, id)? {
        forget(tx, came_of_it)?;
    }
    tx.execute("delete from notes where id in (select note from note_from where event = ?)", [id.0])?;
    // It would not know any more why it wanted that.
    tx.execute("delete from goals where id in (select goal from goal_from where event = ?)", [id.0])?;
    tx.execute("delete from receipts where event = ?", [id.0])?;
    tx.execute("delete from events where id = ?", [id.0])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{event::Source, policy::Share};

    #[test]
    fn whoever_wanted_nothing_told_finds_it_all_marked() {
        for (was, [own, heard, private], is_explained) in [
            (Some(0), ["blocked", "held", "private"], false),
            (None, ["blocked", "held", "private"], false),
            (Some(1), ["held", "held", "private"], true),
        ] {
            let sql = Connection::open_in_memory().unwrap();
            for shape in &SHAPES[..3] {
                sql.execute_batch(shape).unwrap();
            }
            sql.pragma_update(None, "user_version", 3).unwrap();
            for (id, source, share) in [(1, "did", "held"), (2, "heard", "held"), (3, "did", "private")] {
                let event = "insert into events values (?, 1, 'played', ?, 'myself', 'x', '', 'glad', null, null)";
                sql.execute(event, params![id, source]).unwrap();
                sql.execute("insert into diary values (?, 'x', ?, 5, 1)", params![id, share]).unwrap();
            }
            if let Some(was) = was {
                sql.execute("insert into settings values ('shares', ?)", [was]).unwrap();
            }
            let mut store = Store::with(sql).unwrap();
            for (id, share) in [(1, own), (2, heard), (3, private)] {
                assert_eq!(store.entry(EventId(id)).unwrap().unwrap().share.store().0, share, "{was:?} {id}");
            }
            assert_eq!(store.is_explained().unwrap(), is_explained);
            assert!(store.things().unwrap().contains_key(crate::BOOK), "it had that before one had to buy it");
            // What comes from now on is told, and there is nothing else to switch on.
            let next = Event { source: Source::Did, ..store.entries().unwrap().remove(0).event };
            let id = store.remember(&next, "", None).unwrap();
            assert!(matches!(store.entry(id).unwrap().unwrap().share, Share::Held { .. }));
        }
    }
}
