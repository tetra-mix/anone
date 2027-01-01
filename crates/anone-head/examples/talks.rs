//! What it answers to ordinary things that a person says, and how long that takes:
//! `cargo run --release -p anone-head --features llama --example talks -- words.gguf ruri.gguf [manner]`.
//! With `TALKS_IN=long-talks.txt` those of another file, such as talks of five or six turns each.

use anone_head::{feeling_of, for_owner};
use anone_mind::{Event, Feeling, Kind, Source, Store, Who, meaning, model::Stop};
use anone_voice::{
    Before, FLAG, Grounds, Helper, Manner, OFFERS, READER_FLAG, Rank, Scene, listen, reply, serve, serve_reader,
};
use std::{
    path::Path,
    time::{Duration, Instant},
};
use uuid::Uuid;

const DAY_MS: i64 = 24 * 3_600_000;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        [FLAG, model] => serve(Path::new(model)),
        [READER_FLAG, model] => serve_reader(Path::new(model)),
        [words, reader] => show(Path::new(words), Path::new(reader), Manner::Gentle),
        // As in the settings: "kansai".
        [words, reader, manner] => {
            show(Path::new(words), Path::new(reader), serde_json::from_value(manner.into()).expect("a manner"))
        }
        _ => eprintln!("which models?"),
    }
}

fn show(words: &Path, reader: &Path, manner: Manner) {
    let size = std::fs::metadata(words).expect("it is there").len();
    let may_find = OFFERS.iter().any(|offer| offer.bytes == size && offer.replies);
    let now = 100 * DAY_MS;
    let mut store = Store::in_memory().unwrap();
    let reader = Helper::reader(reader).unwrap();
    let means =
        |text: &str| meaning(&mut reader.line(Rank::Person), text, Duration::from_secs(20), &Stop::default()).ok();
    let (me, popo) = (Who::Myself, Who::Mascot(Uuid::from_u128(1)));
    for (ago, who, fact, topics, feeling) in [
        (0, me, "好きな食べものはプリン", ["好きな食べもの", "プリン"], Feeling::Calm),
        (0, me, "好きな色は青", ["好きな色", "青"], Feeling::Calm),
        (0, me, "好きな場所は海", ["好きな場所", "海"], Feeling::Calm),
        (0, me, "ポポとボールで遊んだ", ["遊んだ", "ボール"], Feeling::Fun),
        (1, Who::Owner, "レンと絵の話をした", ["話したこと", "絵"], Feeling::Glad),
        (2, popo, "ポポが、好きな食べものはおにぎりだと言っていた", ["好きな食べもの", "おにぎり"], Feeling::Curious),
    ] {
        let event = Event {
            at: now - ago * DAY_MS - DAY_MS / 24,
            kind: Kind::Talked,
            source: Source::Did,
            who,
            fact: fact.into(),
            topics: topics.map(String::from).into(),
            feeling,
            peer: None,
            visit: None,
            from: vec![],
        };
        let id = store.remember(&event, fact, None).unwrap();
        if let Some(meaning) = means(fact) {
            store.has_read(id, fact, "ruri", &meaning).unwrap();
        }
    }
    let names = ["ポポ".to_string(), "ハル".to_string()];
    let helper = Helper::new(words).unwrap();
    let since = Instant::now();
    listen(manner, &mut helper.line(Rank::Person), &Stop::default());
    println!("ready after {} ms", since.elapsed().as_millis());
    let (mut times, mut sets, mut all) = (vec![], 0, 0);
    let most = std::env::var("TALKS").ok().and_then(|most| most.parse().ok()).unwrap_or(usize::MAX);
    let file = std::env::var("TALKS_IN").map(|file| std::fs::read_to_string(file).expect("a text"));
    let talks = file.unwrap_or_else(|_| include_str!("talks.txt").into());
    for talk in talks.trim_end().split("\n\n").take(most) {
        let mut before: Vec<Before> = vec![];
        for words in talk.lines() {
            let knows = for_owner(&store, words, &names, means(words).as_ref(), now).unwrap();
            let scene = Scene { to: "レン", is_owner: true, manner, last: &[], seed: all };
            let feeling = feeling_of(words);
            let grounds = Grounds {
                may_find,
                own: "ソラ",
                words,
                knows: &knows,
                feeling,
                before: &before,
                names: &names,
                hour: 14,
            };
            let since = Instant::now();
            let answer = reply(&grounds, &scene, &mut helper.line(Rank::Person), &Stop::default());
            times.push(since.elapsed().as_millis());
            (sets, all) = (sets + u32::from(answer.is_set), all + 1);
            let mark = if answer.is_set { " *" } else { "" };
            let refused = if answer.refused.is_empty() { String::new() } else { format!("  not {:?}", answer.refused) };
            println!("{}{words} → {}{mark}{refused}", "  ".repeat(before.len()), answer.text);
            before.push(Before { words: words.into(), answer: answer.text });
        }
    }
    times.sort_unstable();
    println!(
        "{sets} of {all} are set phrases (*), {} ms, at most {} ms",
        times[times.len() / 2],
        times[times.len() - 1]
    );
}
