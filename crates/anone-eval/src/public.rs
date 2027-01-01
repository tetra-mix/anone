//! Whether it finds again what was said in two public benchmarks: LoCoMo (long chats between two friends) and LongMemEval (chats of a
//! person with an assistant). Both are in English and ask for more than a mascot ever has to know, so they are only a second opinion.
//! Nothing is answered here: it is about finding the right place. The files stay outside of this repository.

use crate::{dice::Dice, recalls::Reader, report::Row};
use anone_mind::{Cue, Event, EventId, Feeling, Kind, Method, Source, Store, Who, recall};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    time::Instant,
};

const DAY: i64 = 24 * 3_600_000;
/// As many as one looks at in most papers.
const MOST: [usize; 2] = [5, 10];

struct Case {
    id: String,
    group: String,
    /// Which of the stores it is about.
    store: usize,
    cue: Cue,
    /// Any one turn of each of these counts as found.
    right: HashSet<String>,
}

#[derive(Default)]
struct Chats {
    store: Option<Store>,
    /// What each event counts as: itself in LoCoMo, the whole chat in LongMemEval.
    places: HashMap<EventId, String>,
}

impl Chats {
    fn add(&mut self, at: i64, text: &str, place: &str) {
        let store = self.store.get_or_insert_with(|| Store::in_memory().expect("it is in memory"));
        let event = Event {
            at,
            kind: Kind::Talked,
            source: Source::Owner,
            who: Who::Owner,
            fact: text.into(),
            topics: vec![],
            feeling: Feeling::Calm,
            peer: None,
            visit: None,
            from: vec![],
        };
        let id = store.remember(&event, text, None).expect("it is in memory");
        self.places.insert(id, place.into());
    }
}

/// `part`: only every so many of the questions, where there are hundreds of long chats.
pub fn rows(what: &str, file: &Value, part: usize, mut reader: Option<Reader>, seed: u64) -> Vec<Row> {
    let (mut chats, mut cases) = (Vec::new(), Vec::new());
    for one in file.as_array().expect("it is a list").iter().step_by(if what == "locomo" { 1 } else { part }) {
        if what == "locomo" { locomo(one, &mut chats, &mut cases) } else { longmemeval(one, &mut chats, &mut cases) }
    }
    if let Some(reader) = &mut reader {
        for store in chats.iter_mut().filter_map(|chats| chats.store.as_mut()) {
            reader.read(store);
        }
        for case in &mut cases {
            case.cue.meaning = Some(reader.of(&case.cue.words).clone());
        }
    }
    let mut dice = Dice::new(seed, 9);
    let mut rows = Vec::new();
    for most in MOST {
        for way in [None, Some(Method::M4), Some(Method::M5)] {
            for case in &cases {
                let started = Instant::now();
                let Chats { store: Some(store), places } = &chats[case.store] else { continue };
                // Several turns of one chat are one place, so it takes more of them to get to as many places.
                let found: Vec<EventId> = match way {
                    None => {
                        let all = store.entries().expect("it is in memory");
                        dice.shuffled(all.len()).into_iter().map(|i| all[i].id).collect()
                    }
                    Some(way) => {
                        let all = recall(store, way, &case.cue, usize::MAX).expect("it is in memory");
                        all.iter().map(|entry| entry.id).collect()
                    }
                };
                let mut first: Vec<&str> = Vec::new();
                for place in found.iter().map(|id| places[id].as_str()) {
                    if first.len() < most && !first.contains(&place) {
                        first.push(place);
                    }
                }
                let good = case.right.iter().filter(|right| first.contains(&right.as_str())).count();
                rows.push(Row {
                    way: format!("{}@{most}", way.map_or("Chance".into(), |way| format!("{way:?}"))),
                    id: case.id.clone(),
                    group: case.group.clone(),
                    score: good as f64 / case.right.len() as f64,
                    ms: started.elapsed().as_secs_f64() * 1000.0,
                    note: String::new(),
                });
            }
        }
    }
    rows
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().unwrap_or_default()
}

fn locomo(one: &Value, chats: &mut Vec<Chats>, cases: &mut Vec<Case>) {
    let mut chat = Chats::default();
    let talks = &one["conversation"];
    let mut last = 0;
    for n in 1.. {
        let Some(turns) = talks[format!("session_{n}")].as_array() else { break };
        let at = english_time(text(talks, &format!("session_{n}_date_time")));
        last = last.max(at);
        for (i, turn) in turns.iter().enumerate() {
            let seen = turn["blip_caption"].as_str().map(|seen| format!(" [{seen}]")).unwrap_or_default();
            let words = format!("{}: {}{seen}", text(turn, "speaker"), text(turn, "text"));
            chat.add(at + i as i64 * 60_000, &words, text(turn, "dia_id"));
        }
    }
    let known: HashSet<&String> = chat.places.values().collect();
    for (n, asked) in one["qa"].as_array().expect("there are questions").iter().enumerate() {
        let group = match asked["category"].as_i64() {
            Some(1) => "いくつか合わせる",
            Some(2) => "いつ",
            Some(3) => "世の中の知識も要る",
            Some(4) => "ひとつで足りる",
            // There is no answer to these.
            _ => continue,
        };
        // Some have several in one text, and a few are misspelt.
        let named = asked["evidence"].as_array().into_iter().flatten().filter_map(Value::as_str);
        let right: HashSet<String> =
            named.flat_map(|all| all.split([';', ' '])).map(String::from).filter(|one| known.contains(one)).collect();
        if right.is_empty() {
            continue;
        }
        let cue = Cue { now: last + DAY, words: text(asked, "question").into(), ..Cue::default() };
        let id = format!("{}-{n}", text(one, "sample_id"));
        cases.push(Case { id, group: group.into(), store: chats.len(), cue, right });
    }
    chats.push(chat);
}

fn longmemeval(one: &Value, chats: &mut Vec<Chats>, cases: &mut Vec<Case>) {
    let id = text(one, "question_id");
    // There is no answer to these either.
    if id.ends_with("_abs") {
        return;
    }
    let mut chat = Chats::default();
    let all = |key: &str| one[key].as_array().expect("it is a list").iter();
    for ((turns, at), place) in all("haystack_sessions").zip(all("haystack_dates")).zip(all("haystack_session_ids")) {
        let (at, place) = (number_time(at.as_str().unwrap_or_default()), place.as_str().unwrap_or_default());
        // What an assistant says at length is nothing that a mascot would keep.
        let turns = turns.as_array().into_iter().flatten().filter(|turn| turn["role"] == "user");
        for (i, turn) in turns.enumerate() {
            chat.add(at + i as i64 * 60_000, text(turn, "content"), place);
        }
    }
    let right = all("answer_session_ids").filter_map(|id| id.as_str().map(String::from)).collect();
    let cue =
        Cue { now: number_time(text(one, "question_date")), words: text(one, "question").into(), ..Cue::default() };
    cases.push(Case { id: id.into(), group: text(one, "question_type").into(), store: chats.len(), cue, right });
    chats.push(chat);
}

/// Milliseconds, from `2023/05/30 (Tue) 23:40`.
fn number_time(text: &str) -> i64 {
    let n: Vec<i64> = text.split(|c: char| !c.is_ascii_digit()).filter_map(|n| n.parse().ok()).collect();
    let [year, month, day, hour, minute] = n[..] else { panic!("{text} is no time") };
    days(year, month, day) * DAY + (hour * 60 + minute) * 60_000
}

/// From `1:56 pm on 8 May, 2023`. The hour does not matter.
fn english_time(text: &str) -> i64 {
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let date = text.split(" on ").nth(1).unwrap_or_default();
    let parts: Vec<&str> = date.split([' ', ',']).filter(|part| !part.is_empty()).collect();
    let [day, month, year] = parts[..] else { panic!("{text} is no time") };
    let month = MONTHS.iter().position(|name| month.starts_with(name)).expect("it is a month") as i64 + 1;
    days(year.parse().expect("it is a year"), month, day.parse().expect("it is a day")) * DAY
}

/// Since 1970.
fn days(year: i64, month: i64, day: i64) -> i64 {
    let (year, month) = if month > 2 { (year, month - 3) } else { (year - 1, month + 9) };
    365 * year + year / 4 - year / 100 + year / 400 + (153 * month + 2) / 5 + day - 1 - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_reads_the_times_of_both() {
        assert_eq!(number_time("1970/01/02 (Fri) 01:01"), DAY + 61 * 60_000);
        assert_eq!(english_time("1:56 pm on 8 May, 2023"), number_time("2023/05/08 (Mon) 00:00"));
        assert_eq!(days(2024, 3, 1) - days(2024, 2, 28), 2);
    }

    #[test]
    fn it_finds_the_place_by_its_words() {
        let chat = serde_json::json!([{
            "sample_id": "a",
            "conversation": {
                "session_1_date_time": "1:56 pm on 8 May, 2023",
                "session_1": (0..40).map(|n| serde_json::json!({
                    "speaker": "Ann", "dia_id": format!("D1:{n}"),
                    "text": if n == 7 { "My sister painted a lighthouse".into() } else { format!("Number {n}") },
                })).collect::<Vec<_>>(),
            },
            "qa": [
                { "question": "Who painted the lighthouse?", "evidence": ["D1:7"], "category": 4 },
                { "question": "Who sang?", "evidence": ["D1:7"], "category": 5 },
            ],
        }]);
        let rows = rows("locomo", &chat, 1, None, 1);
        assert_eq!(rows.len(), 6, "the one without an answer is left out");
        assert!(rows.iter().filter(|row| row.way.starts_with("M4")).all(|row| row.score == 1.0));
    }
}
