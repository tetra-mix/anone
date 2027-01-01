//! What must never happen, whatever comes in between.

use anone_mind::{wire::Words, *};
use uuid::Uuid;

const PEER: Uuid = Uuid::from_u128(1);
const PERSON: Uuid = Uuid::from_u128(2);
const OTHER: Uuid = Uuid::from_u128(3);
const HERE: Together = Together { visit: Uuid::from_u128(9), friend: PERSON };
const PICTURE: &str = "レンが青い絵を描いていた";

fn event(source: Source, fact: &str) -> Event {
    Event {
        at: 1_000,
        kind: Kind::Seen,
        source,
        who: Who::Owner,
        fact: fact.into(),
        topics: vec!["絵".into()],
        feeling: Feeling::Curious,
        peer: None,
        visit: None,
        from: vec![],
    }
}

fn store() -> Store {
    Store::in_memory().unwrap()
}

fn told(store: &mut Store, source: Source, fact: &str) -> EventId {
    let id = store.remember(&event(source, fact), fact, None).unwrap();
    store.pass(HOLD_MS).unwrap();
    id
}

fn draft(store: &Store, ids: &[EventId], text: &str) -> Draft {
    let atoms = store.atoms(Listener::Friend(PERSON), ids).unwrap();
    Draft { text: text.into(), atoms, known: vec![], epoch: store.epoch().unwrap() }
}

#[test]
fn it_waits_and_then_may_be_told() {
    let mut store = store();
    let id = store.remember(&event(Source::Seen, PICTURE), PICTURE, None).unwrap();
    assert_eq!(store.pass(HOLD_MS - 1).unwrap(), 0);
    assert!(store.atoms(Listener::Friend(PERSON), &[id]).unwrap().is_empty());
    assert_eq!(store.atoms(Listener::Owner, &[id]).unwrap().len(), 1);
    assert_eq!(store.pass(1).unwrap(), 1);
    let released = store.release(draft(&store, &[id], "青い絵、描いてたよ"), Some(HERE), true).unwrap();
    assert_eq!((released.to(), released.events()), (HERE, &[id][..]));
    assert!(!format!("{released:?}").contains('絵'));
    assert_eq!(Words::from(released).text(), "青い絵、描いてたよ");
}

/// Everything that can take something back, between writing a line and sending it.
#[test]
fn nothing_goes_out_once_it_is_taken_back() {
    type Change = fn(&mut Store, EventId);
    let changes: [(&str, Change); 6] = [
        ("crossed out", |store, id| store.block(id, true).unwrap()),
        ("crossed out and back", |store, id| {
            store.block(id, true).unwrap();
            store.block(id, false).unwrap();
        }),
        ("a secret", |store, id| store.keep(id).unwrap()),
        ("deleted", |store, id| store.forget(id).unwrap()),
        ("corrected", |store, id| store.correct(id, "レンが赤い絵を描いていた").unwrap()),
        ("a friendship over", |store, _| store.forget_friend(PEER, PERSON).unwrap()),
    ];
    for (what, change) in changes {
        let mut store = store();
        let id = told(&mut store, Source::Seen, PICTURE);
        let ready = draft(&store, &[id], "青い絵、描いてたよ");
        assert!(store.release(ready.clone(), Some(HERE), true).is_ok());
        change(&mut store, id);
        assert!(store.release(ready, Some(HERE), true).is_err(), "{what}");
    }
}

/// Two changes, in any order, and after each of them whoever asks anew gets no more than is allowed then.
#[test]
fn only_what_is_shareable_is_ever_released() {
    type Change = fn(&mut Store, EventId);
    let changes: [Change; 6] = [
        |store, id| store.block(id, true).unwrap(),
        |store, id| store.block(id, false).unwrap(),
        |store, id| store.keep(id).unwrap(),
        |store, id| store.correct(id, PICTURE).unwrap(),
        |store, _| assert!(store.pass(HOLD_MS / 2).unwrap() <= 1),
        |store, id| store.forget(id).unwrap(),
    ];
    for code in 0..6_usize.pow(4) {
        let mut store = store();
        let id = told(&mut store, Source::Seen, PICTURE);
        for place in 0..4 {
            changes[code / 6_usize.pow(place) % 6](&mut store, id);
            let is_free = store.entry(id).unwrap().is_some_and(|entry| entry.share == Share::Shareable);
            let is_told = store.release(draft(&store, &[id], "青い絵、描いてたよ"), Some(HERE), true);
            let names_it = is_told.is_ok_and(|released| !released.events().is_empty());
            assert_eq!(names_it, is_free, "{code}");
        }
    }
}

#[test]
fn a_secret_stays_one() {
    let mut store = store();
    let talked = event(Source::Owner, "レンと絵の話をした");
    let id = store.remember(&talked, "", Some("絵を描いてるけど、ないしょね")).unwrap();
    store.block(id, true).unwrap();
    store.block(id, false).unwrap();
    store.pass(10 * HOLD_MS).unwrap();
    assert_eq!(store.entry(id).unwrap().unwrap().share, Share::Private);
    let told_later = told(&mut store, Source::Owner, PICTURE);
    store.correct(told_later, "絵のことはないしょ").unwrap();
    store.block(told_later, false).unwrap();
    store.pass(HOLD_MS).unwrap();
    assert_eq!(store.entry(told_later).unwrap().unwrap().share, Share::Private);
    let ill = store.remember(&event(Source::Owner, "レンが病院に行った"), "", None).unwrap();
    store.pass(HOLD_MS).unwrap();
    assert!(store.atoms(Listener::Friend(PERSON), &[id, ill]).unwrap().is_empty());
}

/// The mark is about friends. At home it still comes up.
#[test]
fn what_is_crossed_out_is_for_the_owner_alone() {
    let mut store = store();
    let id = told(&mut store, Source::Seen, PICTURE);
    store.block(id, true).unwrap();
    store.pass(HOLD_MS).unwrap();
    assert!(store.atoms(Listener::Friend(PERSON), &[id]).unwrap().is_empty());
    assert_eq!(store.atoms(Listener::Owner, &[id]).unwrap().len(), 1);
}

#[test]
fn hearsay_goes_no_further_even_when_something_is_made_of_it() {
    let mut store = store();
    let heard = told(&mut store, Source::Heard, "ポポが、青が好きと言っていた");
    let mut made = event(Source::Did, "ポポは青いものが好きみたい");
    made.from = vec![heard];
    let made = store.remember(&made, "", None).unwrap();
    store.pass(HOLD_MS).unwrap();
    assert!(store.atoms(Listener::Friend(PERSON), &[heard, made]).unwrap().is_empty());
    assert_eq!(store.atoms(Listener::Owner, &[heard, made]).unwrap().len(), 2);
}

#[test]
fn it_goes_to_the_one_it_is_for_and_says_no_more() {
    let mut store = store();
    let id = told(&mut store, Source::Seen, PICTURE);
    let fine = draft(&store, &[id], "青い絵、描いてたよ");
    let elsewhere = Together { friend: OTHER, ..HERE };
    let refused = |draft: Draft, now, is_friend| store.release(draft, now, is_friend).unwrap_err();
    assert_eq!(refused(fine.clone(), Some(elsewhere), true), Refusal::NotForThem);
    assert_eq!(refused(fine.clone(), None, true), Refusal::Apart);
    assert_eq!(refused(fine.clone(), Some(HERE), false), Refusal::Apart);
    for more in ["モコと青い絵を描いてた", "青い絵を3枚描いてた", "", "パスワードは青い絵"]
    {
        assert_eq!(refused(Draft { text: more.into(), ..fine.clone() }, Some(HERE), true), Refusal::SaysMore);
    }
}

#[test]
fn nothing_is_left_of_what_is_forgotten() {
    let mut store = store();
    let id = told(&mut store, Source::Seen, PICTURE);
    let second = told(&mut store, Source::Seen, "レンが赤い絵を描いていた");
    while store.dream(5_000).unwrap() {}
    assert_eq!(store.notes().unwrap().len(), 1);
    let goal = Goal { kind: GoalKind::Explore, peer: None, because: vec![id], not_before: 0, expires_at: 9_000 };
    store.plan_for(&goal).unwrap();
    store.has_told(OTHER, &[id], PERSON, 6_000).unwrap();
    assert_eq!((store.goals(5_000).unwrap().len(), store.told(id).unwrap().len()), (1, 1));
    store.forget(id).unwrap();
    assert!(store.notes().unwrap().is_empty() && store.goals(5_000).unwrap().is_empty());
    assert!(store.told(id).unwrap().is_empty() && store.entry(id).unwrap().is_none());
    assert!(store.entry(second).unwrap().is_some());
}

/// The bytes of what was deleted are not in the file either.
#[test]
fn it_is_gone_from_the_disk_and_the_rest_is_still_there() {
    let folder = std::env::temp_dir().join(format!("anone-mind-{}", Uuid::new_v4()));
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join("mind.db");
    let mut store = Store::open(&file).unwrap();
    let gone = told(&mut store, Source::Seen, PICTURE);
    let kept = told(&mut store, Source::Seen, "レンが歌を聴いていた");
    store.forget(gone).unwrap();
    drop(store);
    let bytes = std::fs::read(&file).unwrap();
    let has = |text: &str| bytes.windows(text.len()).any(|part| part == text.as_bytes());
    assert!(!has(PICTURE) && has("レンが歌を聴いていた"));
    let store = Store::open(&file).unwrap();
    assert!(store.entry(kept).unwrap().is_some());
    // Windows does not delete a file that is open.
    drop(store);
    std::fs::remove_dir_all(folder).unwrap();
}
