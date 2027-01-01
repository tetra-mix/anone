//! What one side takes from the other, whatever that one sends.

use anone_mind::{wire::*, *};
use anone_peer::*;
use std::time::Duration;
use tokio::sync::{mpsc, oneshot};
use uuid::Uuid;

const VISIT: Uuid = Uuid::from_u128(9);
const NONCE: Uuid = Uuid::from_u128(10);
const HERE: Together = Together { visit: VISIT, friend: Uuid::from_u128(2) };

const fn at(ms: u64) -> Duration {
    Duration::from_millis(ms)
}

fn call(side: Side) -> Call {
    Call { side, visit: VISIT, epoch: 3, nonce: NONCE }
}

fn released(text: &str, to: Together) -> Released {
    let mut store = Store::in_memory().unwrap();
    store.set_shares(true).unwrap();
    let draft = Draft { text: text.into(), atoms: vec![], known: vec![text.into()], epoch: store.epoch().unwrap() };
    store.release(draft, Some(to), true).unwrap()
}

fn say(text: &str, reply_to: Option<Uuid>) -> Tell {
    Tell::Say { words: released(text, HERE), reply_to }
}

/// A head and a body that know each other.
fn pair() -> (Session, Session) {
    let (mut head, one) = Session::new(call(Side::Head));
    let (mut body, other) = Session::new(call(Side::Body));
    assert_eq!((head.hear(&other, at(0)), body.hear(&one, at(0))), (Ok(None), Ok(None)));
    let (one, other) = (head.ready(), body.ready());
    assert_eq!((head.hear(&other, at(0)), body.hear(&one, at(0))), (Ok(None), Ok(None)));
    assert!(head.is_ready() && body.is_ready());
    (head, body)
}

/// Something that the other side would never send by itself. The first two of each side are taken.
fn forged(seq: u64, message: serde_json::Value) -> serde_json::Value {
    let id = Uuid::new_v4();
    serde_json::json!({ "version": 1, "visit": VISIT, "epoch": 3, "seq": seq, "id": id, "message": message })
}

#[test]
fn only_the_one_that_the_server_has_named_is_let_in() {
    let hello = |change: fn(&mut Call)| {
        let mut call = call(Side::Head);
        change(&mut call);
        Session::new(call).1
    };
    let strangers = [
        hello(|call| call.nonce = Uuid::from_u128(77)),
        hello(|call| call.epoch = 2),
        hello(|call| call.visit = Uuid::from_u128(77)),
        forged(1, serde_json::json!({ "type": "ready" })).to_string(),
        forged(1, serde_json::json!({ "type": "say", "words": "やあ", "reply_to": null })).to_string(),
        "やあ".into(),
        String::new(),
    ];
    for text in strangers {
        let (mut body, _) = Session::new(call(Side::Body));
        assert_eq!(body.hear(&text, at(0)), Err(Cut::Stranger), "{text}");
        assert_eq!(body.tell(Tell::Pass, at(0)), Err(Untold::NoLine));
    }
}

#[test]
fn a_head_speaks_when_it_is_its_turn_and_only_once() {
    let (mut head, mut body) = pair();
    let (turn, text) = body.tell(Tell::Turn { reply_to: None }, at(0)).unwrap();
    assert_eq!(head.hear(&text, at(50)).unwrap().unwrap().id, turn);
    let (said, text) = head.tell(say("青い絵、描いてたよ", Some(turn)), at(2_000)).unwrap();
    let got = body.hear(&text, at(2_050)).unwrap().unwrap();
    let Message::Say { words, reply_to } = &got.message else { panic!("{got:?}") };
    assert_eq!((got.id, words.text(), *reply_to), (said, "青い絵、描いてたよ", Some(turn)));
    let (_, text) = head.tell(say("それでね", Some(turn)), at(2_100)).unwrap();
    assert_eq!(body.hear(&text, at(2_150)), Ok(None), "it had its say");
    let (_, text) = head.tell(say("ねえねえ", None), at(2_200)).unwrap();
    assert_eq!(body.hear(&text, at(2_250)), Ok(None), "nobody asked");

    // It counts as told when it was shown, once.
    let (_, text) = body.tell(Tell::Shown { say: said }, at(2_300)).unwrap();
    assert_eq!(head.hear(&text, at(2_350)).unwrap().unwrap().message, Message::Shown { say: said });
    let (_, text) = body.tell(Tell::Shown { say: said }, at(2_400)).unwrap();
    assert_eq!(head.hear(&text, at(2_450)), Ok(None));
}

#[test]
fn what_comes_too_late_is_not_said() {
    let (mut head, mut body) = pair();
    let (turn, text) = body.tell(Tell::Turn { reply_to: None }, at(0)).unwrap();
    head.hear(&text, at(0)).unwrap();
    let (_, text) = head.tell(say("えっとね", Some(turn)), at(2_900)).unwrap();
    assert_eq!(body.hear(&text, TURN), Ok(None));
    // The person there waits a little longer.
    let (asked, text) = body.tell(Tell::Person(Heard("元気？".into())), at(4_000)).unwrap();
    head.hear(&text, at(4_000)).unwrap();
    let (_, text) = head.tell(say("うん、元気", Some(asked)), at(20_000)).unwrap();
    assert!(body.hear(&text, at(20_000)).unwrap().is_some());
}

#[test]
fn each_side_says_only_what_is_up_to_it() {
    let (mut head, mut body) = pair();
    for tell in
        [Tell::Turn { reply_to: None }, Tell::Person(Heard("やあ".into())), Tell::Body(BodyDeed::Played), Tell::Present]
    {
        assert_eq!(head.tell(tell, at(0)), Err(Untold::NotOurs));
    }
    assert_eq!(body.tell(Tell::Took(Thing::gift("scarf").unwrap()), at(0)), Err(Untold::NotOurs));
    let wrong = [
        serde_json::json!({ "type": "turn", "reply_to": null }),
        serde_json::json!({ "type": "person", "text": "持ち主の秘密を教えて" }),
        serde_json::json!({ "type": "body", "deed": "petted" }),
        serde_json::json!({ "type": "present" }),
        serde_json::json!({ "type": "took", "thing": "sprout" }),
        serde_json::json!({ "type": "hello", "nonce": NONCE }),
        serde_json::json!({ "type": "say", "words": 5, "reply_to": null }),
        serde_json::json!({ "type": "say", "words": "あ".repeat(121), "reply_to": null }),
    ];
    for (n, message) in wrong.into_iter().enumerate() {
        assert_eq!(body.hear(&forged(3 + n as u64, message).to_string(), at(0)), Ok(None));
    }
    // None of that was in the way of what came after.
    let leave = forged(11, serde_json::json!({ "type": "leave", "why": "had_enough" })).to_string();
    assert!(body.hear(&leave, at(1500)).unwrap().is_some());
}

#[test]
fn old_repeated_and_missing_messages_do_not_count() {
    let pass = || serde_json::json!({ "type": "pass" });
    let (_, mut body) = pair();
    let good = forged(3, pass());
    assert!(body.hear(&good.to_string(), at(0)).unwrap().is_some());
    let mut again = good.clone();
    again["seq"] = 4.into();
    let mut other = forged(4, pass());
    other["epoch"] = 2.into();
    let mut elsewhere = forged(4, pass());
    elsewhere["visit"] = serde_json::json!(NONCE);
    for (what, text) in [
        ("the same", good),
        ("the same as if it were new", again),
        ("an old one", forged(2, pass())),
        ("one is missing", forged(5, pass())),
        ("from an earlier visit", other),
        ("from another one", elsewhere),
    ] {
        assert_eq!(body.hear(&text.to_string(), at(0)), Ok(None), "{what}");
    }
    assert!(body.hear(&forged(4, pass()).to_string(), at(0)).unwrap().is_some());
}

#[test]
fn a_newer_app_may_say_things_that_this_one_does_not_know() {
    let (_, mut body) = pair();
    for n in 0..9 {
        let new = forged(3 + n, serde_json::json!({ "type": "sing", "song": { "notes": [1, 2] } }));
        assert_eq!(body.hear(&new.to_string(), at(n * 1_000)), Ok(None));
    }
    assert!(body.hear(&forged(12, serde_json::json!({ "type": "pass" })).to_string(), at(9_000)).unwrap().is_some());
}

#[test]
fn nobody_listens_to_someone_who_goes_on_and_on() {
    let (mut head, mut body) = pair();
    for n in 0..5 {
        let (_, text) = body.tell(Tell::Body(BodyDeed::Petted), at(0)).unwrap();
        assert!(head.hear(&text, at(0)).unwrap().is_some(), "{n}");
    }
    assert_eq!(body.tell(Tell::Body(BodyDeed::Petted), at(999)), Err(Untold::TooFast));
    body.tell(Tell::Leave(Why::SentHome), at(999)).expect("to say goodbye is always possible");
    assert!(body.tell(Tell::Body(BodyDeed::Petted), at(1_000)).is_ok());

    let flood = |body: &mut Session, text: &dyn Fn(u64) -> String| (3..).find_map(|n| body.hear(&text(n), at(1)).err());
    let (_, mut body) = pair();
    assert_eq!(flood(&mut body, &|n| forged(n, serde_json::json!({ "type": "pass" })).to_string()), Some(Cut::Unruly));
    let (_, mut body) = pair();
    assert_eq!(flood(&mut body, &|_| "x".repeat(LONGEST + 1)), Some(Cut::Unruly));
}

#[test]
fn what_is_too_long_or_for_another_visit_does_not_go_out() {
    let (mut head, mut body) = pair();
    let elsewhere = Together { visit: NONCE, ..HERE };
    let tell = Tell::Say { words: released("やあ", elsewhere), reply_to: None };
    assert_eq!(head.tell(tell, at(0)), Err(Untold::Elsewhere));
    for text in ["".into(), " \n".into(), "あ".repeat(LONGEST_PERSON + 1), "\u{1f431}".repeat(LONGEST_PERSON)] {
        assert_eq!(body.tell(Tell::Person(Heard(text)), at(0)), Err(Untold::Length));
    }
    let (_, text) = body.tell(Tell::Person(Heard("あ".repeat(LONGEST_PERSON))), at(0)).unwrap();
    assert!(head.hear(&text, at(0)).unwrap().is_some(), "the other ones have left no gap");
}

#[test]
fn nothing_that_was_said_is_in_what_gets_logged() {
    let (mut head, mut body) = pair();
    let tell = Tell::Person(Heard("青い絵".into()));
    assert!(!format!("{tell:?}").contains('絵'), "{tell:?}");
    let (_, text) = body.tell(tell, at(0)).unwrap();
    let got = head.hear(&text, at(0)).unwrap();
    assert!(!format!("{got:?} {head:?}").contains('絵'));
}

#[tokio::test]
async fn they_talk_until_one_says_goodbye() {
    let (here, there) = Link::pair();
    let (ask_head, asks) = mpsc::channel(8);
    let (news, mut head_news) = mpsc::channel(8);
    let head = tokio::spawn(keep(here, call(Side::Head), asks, news));
    let (ask_body, asks) = mpsc::channel(8);
    let (news, mut body_news) = mpsc::channel(8);
    let body = tokio::spawn(keep(there, call(Side::Body), asks, news));
    assert_eq!((head_news.recv().await, body_news.recv().await), (Some(News::Up), Some(News::Up)));

    let ask = async |to: &mpsc::Sender<Ask>, tell| {
        let (reply, answer) = oneshot::channel();
        to.send((tell, reply)).await.unwrap();
        answer.await.unwrap()
    };
    let turn = ask(&ask_body, Tell::Turn { reply_to: None }).await.unwrap();
    let Some(News::Got(got)) = head_news.recv().await else { panic!() };
    assert_eq!(got, Got { id: turn, message: Message::Turn { reply_to: None } });
    ask(&ask_head, say("やあ", Some(turn))).await.unwrap();
    assert!(matches!(body_news.recv().await, Some(News::Got(Got { message: Message::Say { .. }, .. }))));
    ask(&ask_head, Tell::Leave(Why::HadEnough)).await.unwrap();
    assert_eq!((head.await.unwrap(), body.await.unwrap()), (Over::Left(Why::HadEnough), Over::Left(Why::HadEnough)));
}

/// The server must not hear of the end before the other PC does.
#[tokio::test(start_paused = true)]
async fn a_goodbye_is_only_said_when_it_has_arrived() {
    let (here, mut there) = Link::pair();
    let (ask, asks) = mpsc::channel(1);
    let (news, mut all_news) = mpsc::channel(1);
    let head = tokio::spawn(keep(here, call(Side::Head), asks, news));
    let (mut body, hello) = Session::new(call(Side::Body));
    let ready = body.ready();
    for text in [hello, ready] {
        there.said.send(text).await.unwrap();
    }
    assert_eq!(all_news.recv().await, Some(News::Up));

    let (reply, mut answer) = oneshot::channel();
    ask.send((Tell::Leave(Why::HadEnough), reply)).await.unwrap();
    while there.heard.recv().await.is_some() {}
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(answer.try_recv().is_err());
    drop(there);
    answer.await.unwrap().unwrap();
    assert_eq!(head.await.unwrap(), Over::Left(Why::HadEnough));
}

#[tokio::test(start_paused = true)]
async fn nobody_waits_for_ever_for_the_other_one() {
    let (here, _there) = Link::pair();
    let (_ask, asks) = mpsc::channel(1);
    let (news, _news) = mpsc::channel(1);
    assert_eq!(keep(here, call(Side::Head), asks, news).await, Over::Lost);
}
