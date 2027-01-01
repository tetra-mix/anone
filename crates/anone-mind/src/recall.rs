//! Which of its memories come to a mascot's mind. Several ways to do that are compared in `anone-eval`.

use crate::{
    event::{EventId, Feeling, Kind, Source, Who},
    store::{Entry, Error, Note, Store},
    words::pairs,
};
use std::collections::HashMap;
use uuid::Uuid;

const DAY_MS: f32 = 24.0 * 3_600_000.0;
/// After so many days something feels half as fresh.
const FADES: f32 = 7.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Method {
    /// As version 1: what it has done with that one lately, without any words.
    M0,
    /// By how fresh it is, how much it meant, and how much it has to do with the moment.
    M1,
    /// The same, and one thing leads to another.
    M2,
    /// The same as `M1`, with what it has made of things in its sleep: the latest word on something comes before older ones.
    M3,
    /// All of that.
    M4,
}

/// What a mascot has before it when something comes to its mind.
#[derive(Clone, Debug, Default)]
pub struct Cue {
    pub now: i64,
    /// The mascot that is there, or that it thinks of.
    pub peer: Option<Uuid>,
    /// The person of that mascot.
    pub person: Option<Uuid>,
    /// What was just said, or what it is looking at.
    pub words: String,
}

pub fn recall(store: &Store, method: Method, cue: &Cue, most: usize) -> Result<Vec<Entry>, Error> {
    let entries = store.entries()?;
    if method == Method::M0 {
        let with = |entry: &&Entry| cue.peer.is_none() || entry.event.peer == cue.peer;
        return Ok(entries.iter().filter(with).take(most).cloned().collect());
    }
    let words = pairs(&cue.words);
    let mut scores: Vec<f32> = entries.iter().map(|entry| score(entry, cue, &words)).collect();
    if matches!(method, Method::M3 | Method::M4) {
        settle(&entries, &store.notes()?, &mut scores);
    }
    if matches!(method, Method::M2 | Method::M4) {
        lead_on(&entries, &mut scores);
    }
    let mut order: Vec<usize> = (0..entries.len()).filter(|i| scores[*i] > 0.0).collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    Ok(order.into_iter().take(most).map(|i| entries[i].clone()).collect())
}

fn score(entry: &Entry, cue: &Cue, words: &[[char; 2]]) -> f32 {
    let event = &entry.event;
    let days = (cue.now - event.at).max(0) as f32 / DAY_MS;
    let fresh = 0.5_f32.powf(days / FADES);
    let fits = if words.is_empty() {
        0.0
    } else {
        let mut all = pairs(&event.fact);
        all.extend(event.topics.iter().flat_map(|topic| pairs(topic)));
        all.sort_unstable();
        all.dedup();
        let shared = all.iter().filter(|pair| words.binary_search(pair).is_ok()).count() as f32;
        // Whether the topic itself comes up says more than how much of a long sentence does.
        let named = event.topics.iter().any(|topic| !topic.is_empty() && cue.words.contains(topic.as_str()));
        shared / (words.len() as f32 * all.len().max(1) as f32).sqrt() + if named { 0.6 } else { 0.0 }
    };
    let is_with = |who: Who| match who {
        Who::Mascot(id) => Some(id) == cue.peer,
        Who::Friend(id) => Some(id) == cue.person,
        Who::Owner | Who::Myself => false,
    };
    let near = match cue.peer {
        None => 0.0,
        Some(_) if is_with(event.who) => 0.5,
        Some(_) if event.peer == cue.peer => 0.3,
        // It is about someone else, and not for here.
        Some(_) if matches!(event.who, Who::Mascot(_) | Who::Friend(_)) => -0.5,
        Some(_) => 0.0,
    };
    0.35 * fresh + 0.25 * weight(entry) + 1.2 * fits + near
}

/// How much it meant to the mascot, from 0 to 1.
pub(crate) fn weight(entry: &Entry) -> f32 {
    let kind = match entry.event.kind {
        Kind::Quarrelled | Kind::MadeUp | Kind::Liked => 0.6,
        Kind::Played | Kind::Visited | Kind::Hosted | Kind::Seen => 0.4,
        Kind::Talked => 0.3,
        Kind::Refused | Kind::Rested => 0.1,
    };
    let felt = if entry.event.feeling == Feeling::Calm { 0.0 } else { 0.3 };
    let heard = if entry.event.source == Source::Heard { 0.1 } else { 0.0 };
    f32::min(1.0, kind + felt + heard)
}

/// Of several things about the same, the last one counts.
fn settle(entries: &[Entry], notes: &[Note], scores: &mut [f32]) {
    let at: HashMap<EventId, usize> = entries.iter().enumerate().map(|(i, entry)| (entry.id, i)).collect();
    for note in notes {
        let all: Vec<usize> = note.events.iter().filter_map(|id| at.get(id).copied()).collect();
        let Some((&latest, older)) = all.split_first() else { continue };
        let best = all.iter().map(|i| scores[*i]).fold(f32::MIN, f32::max);
        scores[latest] = best + 0.05 * older.len() as f32;
        for &i in older {
            scores[i] *= 0.5;
        }
    }
}

/// What has to do with the first few that came to mind comes along.
fn lead_on(entries: &[Entry], scores: &mut [f32]) {
    let mut order: Vec<usize> = (0..entries.len()).collect();
    order.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    let first: Vec<(usize, f32)> = order.into_iter().take(3).map(|i| (i, scores[i])).collect();
    for (i, score) in first {
        for (j, entry) in entries.iter().enumerate().filter(|(j, _)| *j != i) {
            let shared = entry.event.topics.iter().filter(|topic| entries[i].event.topics.contains(topic)).count();
            if shared > 0 {
                scores[j] = scores[j].max(scores[j] + 0.25 * score * shared.min(2) as f32);
            }
        }
    }
}

impl Store {
    /// What it does in its sleep: puts together what is about the same. One thing at a time, so that it can wake up at any moment.
    /// Says whether there is more to do.
    pub fn dream(&mut self, now: i64) -> Result<bool, Error> {
        let mut groups: HashMap<(Who, String), Vec<Entry>> = HashMap::new();
        for entry in self.entries()? {
            // The first topic says what kind of thing it is, such as a favorite color. The others say which.
            if let Some(topic) = entry.event.topics.first() {
                groups.entry((entry.event.who, topic.clone())).or_default().push(entry);
            }
        }
        let known = self.notes()?;
        let is_new = |who: Who, topic: &str, events: &[Entry]| {
            !known.iter().any(|note| {
                note.who == who && note.topic == topic && note.events.iter().eq(events.iter().map(|entry| &entry.id))
            })
        };
        let mut todo: Vec<_> = groups
            .into_iter()
            .filter(|((who, topic), events)| events.len() > 1 && is_new(*who, topic, events))
            .collect();
        todo.sort_by_key(|(_, events)| (std::cmp::Reverse(events[0].event.at), events[0].id));
        let Some(((who, topic), events)) = todo.first() else { return Ok(false) };
        let ids: Vec<EventId> = events.iter().map(|entry| entry.id).collect();
        self.note(&events[0].event.fact, topic, *who, now, &ids)?;
        Ok(todo.len() > 1)
    }
}
