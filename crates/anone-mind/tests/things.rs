//! What it comes by, and how.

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

/// It works for it until it has bought something, and then waits for that. Says when it is there.
fn shops(store: &mut Store, from: i64) -> (i64, &'static Thing) {
    for hours in 0..24 * 60 {
        let now = from + hours * HOUR;
        store.earns(1, now).unwrap();
        store.browses(now).unwrap();
        if let Some(thing) = store.unpacks(now).unwrap() {
            return (now, thing);
        }
    }
    panic!("nothing came")
}

#[test]
fn it_buys_toys_with_what_it_has_earned_and_says_nothing_of_them() {
    let mut store = newborn("絵");
    assert!(!store.browses(BORN).unwrap(), "it has nothing yet");
    store.earns(1000, BORN).unwrap();
    store.earns(1000, BORN + HOUR).unwrap();
    assert!(store.browses(BORN + HOUR).unwrap(), "a book is what one can earn in a day");
    assert!(!store.browses(BORN + HOUR).unwrap(), "one after the other");
    assert_eq!(store.unpacks(BORN + 2 * HOUR).unwrap(), None, "it is on its way");
    assert!(!store.things().unwrap().contains_key(BOOK));
    assert_eq!(store.unpacks(BORN + 4 * HOUR).unwrap().unwrap().id, BOOK);
    assert_eq!(store.things().unwrap()[BOOK], Has { from: Some("本を手に入れた".into()), is_new: false });
    assert_eq!(store.thing_to_tell().unwrap(), None);

    store.earns(1000, BORN + 5 * HOUR).unwrap();
    assert!(!store.browses(BORN + 5 * HOUR).unwrap(), "there is an end to what it earns in a day");
    assert_eq!(shops(&mut store, BORN + DAY).1.id, MAGNIFIER);
    for hours in 0..24 * 30 {
        store.earns(1, BORN + 10 * DAY + hours * HOUR).unwrap();
        assert!(!store.browses(BORN + 10 * DAY + hours * HOUR).unwrap(), "it would not wear any of the others");
    }
}

#[test]
fn what_keeps_coming_up_comes_first() {
    let mut store = newborn("音楽");
    talks_of(&mut store, BORN + DAY, Source::Owner, "音楽");
    talks_of(&mut store, BORN + DAY + HOUR, Source::Owner, "音楽");
    let (at, thing) = shops(&mut store, BORN + DAY + HOUR);
    assert_eq!(thing.id, BOOK, "one afternoon is one time");
    talks_of(&mut store, at + DAY, Source::Owner, "音楽");
    assert_eq!(shops(&mut store, at + DAY).1.id, "soft-headphones");
    let got = latest(&store);
    assert_eq!((got.event.kind, &*got.event.fact), (Kind::Got, "音楽に夢中で、ヘッドホンを手に入れた"));
    assert_eq!(store.thing_to_tell().unwrap().unwrap().0.id, "soft-headphones");
}

#[test]
fn a_clock_that_is_put_back_does_not_stop_it() {
    let mut store = newborn("絵");
    store.earns(20, BORN + 1000 * DAY).unwrap();
    assert!(store.browses(BORN + 1000 * DAY).unwrap());
    assert_eq!(store.unpacks(BORN).unwrap().unwrap().id, BOOK);
    store.earns(20, BORN).unwrap();
    store.earns(20, BORN + DAY).unwrap();
    assert!(store.browses(BORN + DAY).unwrap());
}

#[test]
fn each_of_them_has_its_time() {
    let mut store = newborn("絵");
    assert!(store.finds(BORN + DAY).unwrap());
    let offered = ["sprout", "ufo", "book", "scarf"].map(String::from);
    assert_eq!(store.takes(&offered, BORN + 2 * DAY).unwrap(), None);
    assert_eq!(store.takes(&offered, BORN + 3 * DAY).unwrap().unwrap().id, "scarf");
    assert_eq!(store.takes(&offered[..2], BORN + 3 * DAY).unwrap(), None, "nobody gives that");
}

#[test]
fn nobody_hears_what_came_of_something_that_is_not_for_them() {
    let friend = Listener::Friend(Uuid::from_u128(1));
    for (source, may_hear) in [(Source::Owner, true), (Source::Heard, false)] {
        let mut store = newborn("音楽");
        talks_of(&mut store, BORN + DAY, source, "音楽");
        talks_of(&mut store, BORN + 2 * DAY, Source::Owner, "音楽");
        shops(&mut store, BORN + 2 * DAY);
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

#[test]
fn it_puts_something_by_for_its_friends() {
    let mut store = newborn("絵");
    let friend = Uuid::from_u128(1);
    let met = Event { peer: Some(friend), who: Who::Mascot(friend), ..about(BORN, Source::Did, &["友達"]) };
    store.remember(&met, &met.fact, None).unwrap();
    let mut days = (1..).map(|day| BORN + day * DAY);
    let mut buys = |store: &mut Store| {
        for now in days.by_ref().take(10) {
            store.earns(20, now).unwrap();
            if store.browses(now).unwrap() {
                return store.unpacks(now + 4 * HOUR).unwrap().map(|thing| thing.id);
            }
        }
        panic!("it buys nothing")
    };
    let spares = |store: &Store| store.spares().unwrap().iter().map(|thing| thing.id).collect::<Vec<_>>();

    assert_eq!(buys(&mut store), None, "that is not for itself");
    assert_eq!(spares(&store), ["scarf"]);
    assert!(store.things().unwrap().is_empty());
    assert_eq!((buys(&mut store), buys(&mut store)), (Some(BOOK), Some(MAGNIFIER)));
    assert_eq!([buys(&mut store), buys(&mut store), buys(&mut store)], [None; 3]);
    assert_eq!(spares(&store), ["scarf", "party-hat", BOOK, MAGNIFIER], "one of each, and of its own only what it has");

    let scarf = Thing::gift("scarf").unwrap();
    assert!(store.gives(scarf).unwrap());
    assert!(!store.gives(scarf).unwrap(), "it had only one");
}
