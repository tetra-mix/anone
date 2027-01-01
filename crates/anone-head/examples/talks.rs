//! An experiment: what the present version answers. `talks -- cases.json model.gguf reader.gguf`

use anone_head::{feeling_of, for_owner};
use anone_mind::{model::Stop, *};
use anone_voice::{FLAG, READER_FLAG, Helper, Manner, Rank, Scene, Ways, answer, serve, serve_reader};
use serde_json::json;
use std::{path::Path, time::Instant};
use uuid::Uuid;

const DAY: i64 = 24 * 3_600_000;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args[0] == FLAG {
        return serve(Path::new(&args[1]));
    }
    if args[0] == READER_FLAG {
        return serve_reader(Path::new(&args[1]));
    }
    let reader = Helper::reader(Path::new(&args[2])).unwrap();
    let now = 1_800_000_000_000;
    let mut store = Store::in_memory().unwrap();
    let (popo, me) = (Who::Mascot(Uuid::from_u128(1)), Who::Myself);
    let all = [
        (0, me, Source::Did, "好きな食べものはプリン", vec!["好きな食べもの", "プリン"], Feeling::Calm),
        (0, me, Source::Did, "好きな色は青", vec!["好きな色", "青"], Feeling::Calm),
        (0, me, Source::Did, "好きな場所は海", vec!["好きな場所", "海"], Feeling::Calm),
        (0, me, Source::Did, "ポポとボールで遊んだ", vec!["ボール"], Feeling::Fun),
        (1, Who::Owner, Source::Owner, "レンと絵の話をした", vec!["話したこと", "絵"], Feeling::Glad),
        (2, popo, Source::Heard, "ポポが、好きな食べものはおにぎりだと言っていた", vec!["好きな食べもの", "おにぎり"], Feeling::Curious),
    ];
    let read = |text: &str| {
        let mut model = reader.line(Rank::Person);
        meaning(&mut model, text, std::time::Duration::from_secs(20), &Stop::default()).ok()
    };
    for (ago, who, source, fact, topics, feeling) in all {
        let topics = topics.into_iter().map(String::from).collect();
        let event = Event { at: now - ago * DAY - 3_600_000, kind: Kind::Talked, source, who, fact: fact.into(), topics, feeling, peer: None, visit: None, from: vec![] };
        let id = store.remember(&event, fact, None).unwrap();
        if let Some(meaning) = read(fact) {
            store.has_read(id, fact, "ruri", &meaning).unwrap();
        }
    }
    let cases: Vec<(String, Vec<String>)> = serde_json::from_str(&std::fs::read_to_string(&args[0]).unwrap()).unwrap();
    let helper = Helper::new(Path::new(&args[1])).unwrap();
    helper.warm_up();
    let mut model = helper.line(Rank::Person);
    anone_voice::rehearse(Manner::Gentle, &mut helper.line(Rank::Thought), &Stop::default());
    for (kind, turns) in cases {
        for (i, words) in turns.iter().enumerate() {
            let knows = for_owner(&store, words, read(words).as_ref(), now).unwrap();
            let scene = Scene { to: "レン", is_owner: true, manner: Manner::Gentle, last: &[], seed: 7 + i as u32 };
            let since = Instant::now();
            let said = answer(words, &knows, feeling_of(words), &scene, &mut model, &Ways::default(), &Stop::default());
            let knows: Vec<_> = knows.iter().map(|a| a.text().to_string()).collect();
            println!("{}", json!({"kind": kind, "turn": i, "words": words, "knows": knows, "text": said.text, "set": said.is_set, "ms": since.elapsed().as_millis() as u64}));
        }
    }
}
