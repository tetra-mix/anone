//! What it comes to wear, and how.

use anone_mind::*;
use uuid::Uuid;

const HOUR: i64 = 3_600_000;
const DAY: i64 = 24 * HOUR;
const BORN: i64 = 100 * DAY;

fn about(at: i64, source: Source, topics: &[&str]) -> Event {
    Event {
        at,
        kind: Kind::Talked,
        source,
        who: Who::Myself,
        fact: topics.join("と"),
        topics: topics.iter().map(|topic| (*topic).into()).collect(),
        feeling: Feeling::Calm,
        peer: None,
        visit: None,
        from: vec![],
    }
}

fn newborn(likes: &str) -> Store {
    let mut store = Store::in_memory().unwrap();
    let event = about(BORN, Source::Did, &["好きなこと", likes]);
    store.remember_open(&event, &event.fact).unwrap();
    store
}

fn talks_of(store: &mut Store, at: i64, source: Source, topic: &str) -> EventId {
    store.remember(&about(at, source, &["話したこと", topic]), "", None).unwrap()
}

fn latest(store: &Store) -> Entry {
    store.entries().unwrap().remove(0)
}

#[test]
fn whoever_has_no_friends_finds_something_in_the_first_days() {
    let mut store = newborn("絵");
    assert!(!store.finds(BORN + HOUR).unwrap(), "it has only just come");
    assert!(store.could_find(BORN + DAY).unwrap());
    assert!(store.finds(BORN + DAY).unwrap());
    assert_eq!(store.things().unwrap()["sprout"].from.as_deref(), Some("おさんぽでふたばを見つけた"));
    assert!(!store.finds(BORN + 30 * DAY).unwrap(), "there is one of each");
}

#[test]
fn what_keeps_coming_up_brings_something() {
    let mut store = newborn("音楽");
    talks_of(&mut store, BORN + DAY, Source::Owner, "音楽");
    talks_of(&mut store, BORN + DAY + HOUR, Source::Owner, "音楽");
    assert!(!store.takes_to(BORN + DAY + HOUR).unwrap(), "one afternoon is one time");
    talks_of(&mut store, BORN + 2 * DAY, Source::Owner, "音楽");
    assert!(store.takes_to(BORN + 2 * DAY).unwrap());
    let got = latest(&store);
    assert_eq!((got.event.kind, &*got.event.fact), (Kind::Got, "音楽に夢中で、ヘッドホンを手に入れた"));
}

#[test]
fn each_of_them_has_its_time() {
    let mut store = newborn("絵");
    assert!(store.finds(BORN + DAY).unwrap());
    assert_eq!(store.wants_from_friend(BORN + 2 * DAY).unwrap(), None);
    assert_eq!(store.wants_from_friend(BORN + 3 * DAY).unwrap().unwrap().id, "scarf");
}

#[test]
fn nobody_hears_what_came_of_something_that_is_not_for_them() {
    let friend = Listener::Friend(Uuid::from_u128(1));
    for (source, may_hear) in [(Source::Owner, true), (Source::Heard, false)] {
        let mut store = newborn("音楽");
        store.set_shares(true).unwrap();
        talks_of(&mut store, BORN + DAY, source, "音楽");
        talks_of(&mut store, BORN + 2 * DAY, Source::Owner, "音楽");
        assert!(store.takes_to(BORN + 2 * DAY).unwrap());
        store.pass(HOLD_MS).unwrap();
        assert_eq!(!store.atoms(friend, &[latest(&store).id]).unwrap().is_empty(), may_hear);
    }
}

#[test]
fn nothing_is_taken_away() {
    let mut store = newborn("絵");
    store.keep_thing("crown").unwrap();
    store.keep_thing("beanie").unwrap();
    assert_eq!(
        store.things().unwrap().into_iter().collect::<Vec<_>>(),
        [("crown".to_string(), Has { from: None, is_new: false })]
    );
    assert!(store.finds(BORN + DAY).unwrap(), "what it wore before is nothing new");

    store.tidy(BORN + 1000 * DAY).unwrap();
    assert!(store.things().unwrap()["sprout"].from.is_some(), "it still knows after years");
    store.forget(latest(&store).id).unwrap();
    assert_eq!(store.things().unwrap()["sprout"].from, None);
}

#[test]
fn it_is_new_until_its_person_has_looked_at_it() {
    let mut store = newborn("絵");
    store.keep_thing("crown").unwrap();
    assert_eq!(store.thing_to_tell().unwrap(), None);
    store.finds(BORN + DAY).unwrap();
    let (thing, event) = store.thing_to_tell().unwrap().unwrap();
    assert_eq!((thing.id, event), ("sprout", Some(latest(&store).id)));

    store.told_of_thing("sprout").unwrap();
    assert_eq!(store.thing_to_tell().unwrap(), None);
    assert!(store.things().unwrap()["sprout"].is_new);
    store.has_seen_thing("sprout").unwrap();
    store.told_of_thing("sprout").unwrap();
    assert!(!store.things().unwrap()["sprout"].is_new);
}
