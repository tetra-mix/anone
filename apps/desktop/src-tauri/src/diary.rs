//! What the own mascot remembers, for its person to read, to cross out, to put right and to delete. It needs no network and no
//! model.

use anone_mind::{Entry, Error, EventId, Feeling, Kind, Share, Source, Store};
use chrono::{DateTime, Local, NaiveDate};
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    sync::Mutex,
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use uuid::Uuid;

use crate::{App, gift, head, log, stage};

const TICK: Duration = Duration::from_secs(60);
const LONGEST: usize = 60;

/// The memory of the mascot that lives here, once it was needed.
#[derive(Default)]
pub struct Memory(Mutex<Option<(Uuid, Store)>>);

#[derive(Debug, PartialEq, Serialize)]
pub struct Diary {
    /// Whether friends are told anything at all.
    shares: bool,
    /// The latest first.
    lines: Vec<Line>,
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
struct Line {
    id: i64,
    at: i64,
    text: String,
    /// What it takes for so, which is what the person can put right.
    fact: String,
    place: Option<Place>,
    /// The mascot that it has to do with.
    peer: Option<Uuid>,
    share: Shown,
    /// The people that it has told.
    told: Vec<Uuid>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Place {
    Home,
    Away,
    /// In a window that it was allowed to look at.
    Window,
}

/// What the person is to know of whether friends hear of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "snake_case", rename_all_fields = "camelCase")]
enum Shown {
    Held {
        left_ms: i64,
    },
    Shareable,
    /// The person has crossed it out, and can take that back.
    Blocked,
    /// Never, whatever the person does here.
    Never,
}

/// Runs `action` on the memory of whoever has signed in. None: nobody has.
pub fn with<T>(handle: &AppHandle, action: impl FnOnce(&mut Store) -> Result<T, Error>) -> Result<Option<T>, Error> {
    let Some(mascot) = handle.state::<App>().mascot() else { return Ok(None) };
    let memory = handle.state::<Memory>();
    let mut open = memory.0.lock().unwrap_or_else(|broken| broken.into_inner());
    let store = match &mut *open {
        Some((whose, store)) if *whose == mascot => store,
        other => {
            let Ok(folder) = handle.path().app_local_data_dir() else { return Ok(None) };
            let _ = fs::create_dir_all(&folder);
            // Whoever moves in next does not get to read it.
            let file = folder.join(format!("mind-{}-{mascot}.db", stage::profile(handle)));
            &mut other.insert((mascot, Store::open(&file)?)).1
        }
    };
    action(store).map(Some)
}

/// Tells the window that there is something else to read.
pub fn changed(handle: &AppHandle) {
    let _ = handle.emit_to("diary", "diary", ());
}

/// Lets what is new wait for as long as the app runs, and no longer than the person could have looked at it.
pub fn start(handle: &AppHandle) {
    let handle = handle.clone();
    thread::spawn(move || {
        let mut last = Instant::now();
        loop {
            thread::sleep(TICK / head::haste());
            // On some systems the time that the PC sleeps counts, too.
            let ms = last.elapsed().min(TICK * 2).as_millis() as i64;
            last = Instant::now();
            if let Ok(Some(_)) = with(&handle, |store| store.pass(ms * i64::from(head::haste()))) {
                changed(&handle);
            }
            gift::update(&handle);
        }
    });
}

pub fn read(store: &Store) -> Result<Diary, Error> {
    let entries = store.entries()?;
    let places = places(&entries);
    let mut lines = entries.iter().map(|entry| line(store, &places, entry)).collect::<Result<Vec<_>, _>>()?;
    for (line, text) in lines.iter_mut().zip(written(&entries)) {
        line.text = text;
    }
    Ok(Diary { shares: store.shares()?, lines })
}

fn line(store: &Store, places: &HashMap<Uuid, Place>, entry: &Entry) -> Result<Line, Error> {
    let Entry { id, event, text, .. } = entry;
    let mut told: Vec<Uuid> = Vec::new();
    for (friend, _) in store.told(*id)? {
        if !told.contains(&friend) {
            told.push(friend);
        }
    }
    Ok(Line {
        id: id.0,
        at: event.at,
        text: text.clone(),
        fact: event.fact.clone(),
        place: if event.source == Source::Seen { Some(Place::Window) } else { place(places, entry) },
        peer: event.peer,
        share: shown(store, *id)?,
        told,
    })
}

/// How each of them reads in the diary. They come with the latest first, and are written one after the other.
fn written(entries: &[Entry]) -> Vec<String> {
    let mut texts = Vec::new();
    let mut today: Vec<&Entry> = Vec::new();
    for entry in entries.iter().rev() {
        if today.last().is_some_and(|last| day(last.event.at) != day(entry.event.at)) {
            today.clear();
        }
        texts.push(sentence(entry, &today));
        today.push(entry);
    }
    texts.reverse();
    texts
}

fn day(at: i64) -> Option<NaiveDate> {
    Some(DateTime::from_timestamp_millis(at)?.with_timezone(&Local).date_naive())
}

/// What happened, and how that was. It adds nothing that is not in the event. `before` is what it has written on that day.
fn sentence(Entry { id, event, text, revision, .. }: &Entry, before: &[&Entry]) -> String {
    // The person has put it in their own words, or someone else has found words for it.
    let is_as_it_is = *revision > 1 || *text != event.fact;
    let again = if !is_as_it_is && before.iter().any(|b| b.event.fact == event.fact) { "また、" } else { "" };
    let end = if text.ends_with(['。', '！', '？', '!', '?', '…']) { "" } else { "。" };
    let has_said_so = before.last().is_some_and(|last| last.event.feeling == event.feeling);
    let feels = if is_as_it_is || has_said_so { "" } else { feels(event.feeling, id.0) };
    format!("{again}{text}{end}{feels}")
}

/// Not always in the same words.
fn feels(feeling: Feeling, which: i64) -> &'static str {
    let ways: [&str; 3] = match feeling {
        Feeling::Glad => ["うれしかった。", "いい日だ。", "にこにこした。"],
        Feeling::Fun => ["たのしかった。", "すごくたのしかった。", "またやりたいな。"],
        Feeling::Curious => ["ちょっと気になる。", "へえ、と思った。", "もっと知りたいな。"],
        Feeling::Lonely => ["さみしかった。", "ちょっとさみしい。", "しんとしてた。"],
        Feeling::Sorry => ["しょんぼりした。", "うーん。", "ちょっとしょんぼり。"],
        Feeling::Calm => [""; 3],
    };
    ways[which.rem_euclid(3) as usize]
}

/// Where each visit was, as far as it can be told from what is written down.
fn places(entries: &[Entry]) -> HashMap<Uuid, Place> {
    let known = |entry: &Entry| match entry.event.kind {
        Kind::Visited => Some((entry.event.visit?, Place::Away)),
        Kind::Hosted => Some((entry.event.visit?, Place::Home)),
        _ => None,
    };
    entries.iter().filter_map(known).collect()
}

fn place(places: &HashMap<Uuid, Place>, entry: &Entry) -> Option<Place> {
    match (entry.event.kind, entry.event.visit) {
        (Kind::Visited, _) => Some(Place::Away),
        (Kind::Hosted, _) | (_, None) => Some(Place::Home),
        (_, Some(visit)) => places.get(&visit).copied(),
    }
}

/// An event counts as no better than the worst of what it comes from, as it does for the policy.
fn shown(store: &Store, id: EventId) -> Result<Shown, Error> {
    let mut left = 0;
    let mut is_never = false;
    let (mut seen, mut next) = (HashSet::new(), vec![id]);
    while let Some(now) = next.pop() {
        if !seen.insert(now) {
            continue;
        }
        let Some(entry) = store.entry(now)? else { return Ok(Shown::Never) };
        match entry.share {
            Share::Blocked if now == id => return Ok(Shown::Blocked),
            Share::Held { left_ms } => left = left.max(left_ms),
            Share::Shareable => {}
            Share::Blocked | Share::Private | Share::Unknown => is_never = true,
        }
        is_never |= entry.event.source == Source::Heard;
        next.extend(entry.event.from);
    }
    Ok(match left {
        _ if is_never => Shown::Never,
        0 => Shown::Shareable,
        left_ms => Shown::Held { left_ms },
    })
}

/// What the person says it was, if it can be written down.
pub fn corrected(fact: &str) -> Option<String> {
    let fact = fact.split_whitespace().collect::<Vec<_>>().join(" ");
    (!fact.is_empty() && fact.chars().count() <= LONGEST).then_some(fact)
}

pub fn code(error: &Error) -> String {
    log::note(&format!("the diary failed: {error}"));
    match error {
        Error::Newer => "PROTOCOL".into(),
        Error::Sql(_) => "DIARY".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_mind::{Event, HOLD_MS, Who};

    fn event(at: i64, kind: Kind, source: Source) -> Event {
        let fact = "ポポとボールで遊んだ".into();
        let (feeling, who) = (Feeling::Fun, Who::Myself);
        Event { at, kind, source, who, fact, topics: vec![], feeling, peer: None, visit: None, from: vec![] }
    }

    fn one(store: &Store, id: EventId) -> Line {
        read(store).unwrap().lines.into_iter().find(|line| line.id == id.0).unwrap()
    }

    #[test]
    fn the_latest_comes_first_and_nothing_is_told_at_first() {
        let mut store = Store::in_memory().unwrap();
        for at in 1..=3 {
            store.remember(&event(at, Kind::Played, Source::Did), "ボール、楽しかった", None).unwrap();
        }
        let diary = read(&store).unwrap();
        assert_eq!(diary.lines.iter().map(|line| line.at).collect::<Vec<_>>(), [3, 2, 1]);
        assert!(!diary.shares);
    }

    #[test]
    fn it_says_what_the_policy_does() {
        let mut store = Store::in_memory().unwrap();
        let own = store.remember(&event(1, Kind::Played, Source::Did), "", None).unwrap();
        let heard = store.remember(&event(2, Kind::Talked, Source::Heard), "", None).unwrap();
        let secret = store.remember(&event(3, Kind::Talked, Source::Owner), "", Some("ないしょね")).unwrap();
        let mut thought = event(4, Kind::Talked, Source::Did);
        thought.from = vec![own];
        let of_own = store.remember(&thought, "", None).unwrap();
        thought.from = vec![own, heard];
        let of_heard = store.remember(&thought, "", None).unwrap();

        assert_eq!(one(&store, own).share, Shown::Held { left_ms: HOLD_MS });
        store.pass(HOLD_MS).unwrap();
        assert_eq!(one(&store, own).share, Shown::Shareable);
        assert_eq!(one(&store, of_own).share, Shown::Shareable);
        for id in [heard, secret, of_heard] {
            assert_eq!(one(&store, id).share, Shown::Never);
        }

        store.block(own, true).unwrap();
        assert_eq!(one(&store, own).share, Shown::Blocked);
        assert_eq!(one(&store, of_own).share, Shown::Never);
        store.block(own, false).unwrap();
        assert_eq!(one(&store, of_own).share, Shown::Held { left_ms: HOLD_MS });
    }

    #[test]
    fn a_place_is_only_named_when_it_is_known() {
        let mut store = Store::in_memory().unwrap();
        let (there, here, unknown) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4());
        let mut add =
            |kind, source, visit| store.remember(&Event { visit, ..event(1, kind, source) }, "", None).unwrap();
        let talks = [Some(there), Some(here), Some(unknown), None].map(|visit| add(Kind::Talked, Source::Did, visit));
        let seen = add(Kind::Seen, Source::Seen, None);
        add(Kind::Visited, Source::Did, Some(there));
        add(Kind::Hosted, Source::Did, Some(here));
        let places = talks.map(|id| one(&store, id).place);
        assert_eq!(places, [Some(Place::Away), Some(Place::Home), None, Some(Place::Home)]);
        assert_eq!(one(&store, seen).place, Some(Place::Window));
    }

    #[test]
    fn whoever_was_told_twice_is_named_once() {
        let mut store = Store::in_memory().unwrap();
        let (id, friend) = (store.remember(&event(1, Kind::Played, Source::Did), "", None).unwrap(), Uuid::new_v4());
        store.has_told(Uuid::new_v4(), &[id], friend, 2).unwrap();
        store.has_told(Uuid::new_v4(), &[id], friend, 3).unwrap();
        assert_eq!(one(&store, id).told, [friend]);
    }

    #[test]
    fn a_day_reads_as_one_text() {
        let mut store = Store::in_memory().unwrap();
        let hour = 3_600_000;
        let mut add = |at, fact: &str, feeling| {
            let event = Event { fact: fact.into(), feeling, ..event(at, Kind::Played, Source::Did) };
            store.remember(&event, fact, None).unwrap()
        };
        let noon = Local::now().date_naive().and_hms_opt(12, 0, 0).unwrap().and_local_timezone(Local).unwrap();
        let noon = noon.timestamp_millis();
        add(noon - 24 * hour, "ポポと遊んだ", Feeling::Fun);
        add(noon, "ポポが遊びに来た", Feeling::Glad);
        add(noon + 1, "ポポと遊んだ", Feeling::Fun);
        let again = add(noon + 2, "ポポと遊んだ", Feeling::Fun);
        let rest = add(noon + 3, "昼寝をした", Feeling::Calm);
        let read = |store: &Store| {
            let mut texts: Vec<_> = read(store).unwrap().lines.into_iter().map(|line| line.text).collect();
            texts.reverse();
            texts
        };
        let texts = read(&store);
        assert_eq!(texts[0], "ポポと遊んだ。すごくたのしかった。");
        assert_eq!(texts[1], "ポポが遊びに来た。にこにこした。");
        // That it was on the day before does not count.
        assert_eq!(texts[2], "ポポと遊んだ。たのしかった。");
        assert_eq!(texts[3..], ["また、ポポと遊んだ。", "昼寝をした。"]);

        store.correct(again, "ポポとけんかした").unwrap();
        store.correct(rest, "寝てないよ！").unwrap();
        assert_eq!(read(&store)[3..], ["ポポとけんかした。", "寝てないよ！"]);
    }

    #[test]
    fn a_correction_is_one_short_line() {
        assert_eq!(corrected(" 赤い絵を\n描いていた ").as_deref(), Some("赤い絵を 描いていた"));
        assert_eq!(corrected("  "), None);
        assert_eq!(corrected(&"あ".repeat(61)), None);
    }

    /// The shape that `host.ts` reads.
    #[test]
    fn the_window_gets_what_it_expects() {
        let share = serde_json::to_value([Shown::Held { left_ms: 5 }, Shown::Never]).unwrap();
        assert_eq!(share, serde_json::json!([{ "state": "held", "leftMs": 5 }, { "state": "never" }]));
    }
}
