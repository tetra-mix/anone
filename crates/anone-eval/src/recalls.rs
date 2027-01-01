//! Does the right thing come to its mind? What is right follows from the facts of the made-up days, and from nobody's taste.

use crate::{dice::Dice, report::Row};
use anone_mind::{
    Cue, Event, EventId, Feeling, Kind, Meaning, Method, Source, Store, Who, meaning, model::Stop, recall, surely_about,
};
use anone_voice::Line;
use std::{
    collections::HashMap,
    time::{Duration, Instant},
};
use uuid::Uuid;

const DAY: i64 = 24 * 3_600_000;
const NOW: i64 = 400 * DAY;
/// As many as fit into a prompt.
const MOST: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Group {
    /// Someone mentions something by its name.
    Named,
    /// Two friends have told the same kind of thing.
    WhoseIsIt,
    /// It was different before.
    Changed,
    /// The same thing in other words.
    OtherWords,
    /// One thing is only found by way of another.
    OneLeadsToAnother,
    /// Two things of the same kind are both true, and someone asks for the older one. To take the newer one for the last word is wrong here.
    BothAreTrue,
    /// As `OtherWords`, with fifty different things, each asked for in a way of its own. They are in `data`.
    Meant,
}

const GROUPS: [Group; 6] =
    [Group::Named, Group::WhoseIsIt, Group::Changed, Group::OtherWords, Group::OneLeadsToAnother, Group::BothAreTrue];

pub struct Case {
    pub id: String,
    pub group: Group,
    store: Store,
    pub cue: Cue,
    /// All of them have to come up.
    pub right: Vec<EventId>,
    /// None of them may come before the right ones.
    pub wrong: Vec<EventId>,
}

/// How a mascot comes up with something.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    /// Worse than anything that is meant to work.
    Nothing,
    Chance,
    With(Method),
    /// Knows what is right. If it does not get everything, the cases are broken.
    Knows,
}

const READER: &str = "reader";

/// Reads every text only once.
pub struct Reader {
    pub model: Line,
    pub known: HashMap<String, Meaning>,
}

impl Reader {
    pub fn read(&mut self, store: &mut Store) {
        for (id, fact) in store.unread(READER, 1 << 20).expect("it is in memory") {
            store.has_read(id, &fact, READER, self.of(&fact)).expect("it is in memory");
        }
    }

    pub fn of(&mut self, text: &str) -> &Meaning {
        self.known.entry(text.into()).or_insert_with(|| {
            meaning(&mut self.model, text, Duration::from_secs(60), &Stop::default()).expect("the model runs")
        })
    }
}

struct World {
    friends: [(Uuid, Uuid, &'static str); 4],
}

const TUNE: Words = Words {
    likes: &[
        ("好きな色", "青", "藍色っぽいもの"),
        ("好きな食べもの", "カレー", "スパイスのきいたごはん"),
        ("好きな動物", "ねこ", "にゃあって鳴く子"),
    ],
    works: &[
        ("絵", "夕焼けの絵", "スケッチ"),
        ("ゲーム", "雪山のゲーム", "寒そうなあれ"),
        ("本", "宇宙の本", "星の読みもの"),
    ],
    others: &["みどり", "むらさき", "うどん", "パン", "いぬ", "うさぎ"],
    asks: &["{}、どうなった？", "そういえば{}ってさ", "{}のこと、おぼえてる？"],
};
const HOLDOUT: Words = Words {
    likes: &[
        ("好きな季節", "冬", "雪がふるころ"),
        ("好きな飲みもの", "ココア", "あまくてあったかいの"),
        ("好きな場所", "海", "波の音がするところ"),
    ],
    works: &[
        ("音楽", "ピアノの曲", "鍵盤のやつ"),
        ("動画", "電車の動画", "線路を走るやつ"),
        ("作るもの", "木のいす", "すわるやつ"),
    ],
    others: &["春", "夏", "お茶", "牛乳", "山", "公園"],
    asks: &["{}、まだやってる？", "ねえ、{}の話して", "{}ってだれのだっけ"],
};

struct Words {
    likes: &'static [(&'static str, &'static str, &'static str)],
    works: &'static [(&'static str, &'static str, &'static str)],
    others: &'static [&'static str],
    asks: &'static [&'static str],
}

fn event(days_ago: i64, kind: Kind, who: Who, peer: Option<Uuid>, fact: String, topics: &[&str]) -> Event {
    let source = if matches!(who, Who::Owner) { Source::Seen } else { Source::Heard };
    Event {
        at: NOW - days_ago * DAY - 3_600_000,
        kind,
        source,
        who,
        fact,
        topics: topics.iter().map(|topic| (*topic).into()).collect(),
        feeling: Feeling::Curious,
        peer,
        visit: None,
        from: vec![],
    }
}

/// `noise`: how many other things have happened.
pub fn cases(is_holdout: bool, per_group: usize, seed: u64) -> Vec<Case> {
    let words = if is_holdout { &HOLDOUT } else { &TUNE };
    let mut all = Vec::new();
    for group in GROUPS {
        for n in 0..per_group {
            // Easy, normal and hard.
            let noise = [20, 80, 320][n % 3];
            let mut dice = Dice::new(seed, (group as u64) << 32 | n as u64);
            let mut case = make(group, words, noise, &mut dice);
            case.id = format!("{group:?}-{noise}-{n}");
            all.push(case);
        }
    }
    all.extend(meant(is_holdout, seed));
    all
}

/// What there is to remember, and what is said later about it in quite different words.
fn meant(is_holdout: bool, seed: u64) -> Vec<Case> {
    let lines = if is_holdout {
        include_str!("../data/meanings-holdout.tsv")
    } else {
        include_str!("../data/meanings-tune.tsv")
    };
    let lines: Vec<Vec<&str>> = lines.lines().map(|line| line.split('\t').collect()).collect();
    let make = |(n, asked): (usize, &Vec<&str>)| {
        // The others are what it has to be told from.
        let mut dice = Dice::new(seed, (Group::Meant as u64) << 32 | n as u64);
        let mut store = Store::in_memory().expect("it is in memory");
        let mut right = vec![];
        for i in dice.shuffled(lines.len()) {
            let [fact, topics, _] = lines[i][..] else { panic!("there are three columns") };
            let days = 1 + dice.up_to(60) as i64;
            let topics: Vec<&str> = topics.split('|').collect();
            let event = event(days, Kind::Talked, Who::Owner, None, fact.into(), &topics);
            let id = store.remember(&event, fact, None).expect("it is in memory");
            right.extend((i == n).then_some(id));
        }
        while store.dream(NOW).expect("it is in memory") {}
        // Its person asks at home.
        let cue = Cue { now: NOW, words: asked[2].into(), ..Cue::default() };
        Case { id: format!("Meant-{n}"), group: Group::Meant, store, cue, right, wrong: vec![] }
    };
    lines.iter().enumerate().map(make).collect()
}

/// Lets a model read all that there is in the cases.
pub fn read(cases: &mut [Case], reader: &mut Reader) {
    for case in cases {
        reader.read(&mut case.store);
        case.cue.meaning = Some(reader.of(&case.cue.words).clone());
    }
}

/// Whether it knows what it is asked for when it has to be sure, and stays silent when it knows nothing of it: of fifty and of twenty
/// questions, how many.
pub fn sure(is_holdout: bool, seed: u64, reader: &mut Reader) -> (usize, usize, usize) {
    let mut cases = meant(is_holdout, seed);
    read(&mut cases, reader);
    let about = |case: &Case, meaning: &Meaning| surely_about(&case.store, meaning).expect("it is in memory");
    let (mut right, mut wrong) = (0, 0);
    for case in &cases {
        match about(case, case.cue.meaning.as_ref().expect("it was read")).first() {
            Some(id) if *id == case.right[0] => right += 1,
            Some(_) => wrong += 1,
            None => {}
        }
    }
    let nothing =
        if is_holdout { include_str!("../data/nothing-holdout.tsv") } else { include_str!("../data/nothing-tune.tsv") };
    let silent = nothing.lines().filter(|words| about(&cases[0], reader.of(words)).is_empty()).count();
    (right, wrong, silent)
}

fn make(group: Group, words: &Words, noise: usize, dice: &mut Dice) -> Case {
    let id = |n: u128| Uuid::from_u128(n);
    let world = World {
        friends: [(id(1), id(11), "ポポ"), (id(2), id(12), "ポピ"), (id(3), id(13), "モコ"), (id(4), id(14), "ルル")],
    };
    let order = dice.shuffled(4);
    let [friend, other] = [world.friends[order[0]], world.friends[order[1]]];
    let like = *dice.pick(words.likes);
    let work = *dice.pick(words.works);
    let ask = |what: &str, dice: &mut Dice| dice.pick(words.asks).replace("{}", what);
    let likes = |(mascot, _, name): (Uuid, Uuid, &str), days, kind: &str, what: &str| {
        event(
            days,
            Kind::Talked,
            Who::Mascot(mascot),
            Some(mascot),
            format!("{name}が、{kind}は{what}だと言っていた"),
            &[kind, what],
        )
    };
    let days = 2 + dice.up_to(12) as i64;
    let mut cue = Cue { now: NOW, peer: Some(friend.0), person: Some(friend.1), ..Cue::default() };
    let (mut right, mut wrong) = (Vec::new(), Vec::new());
    match group {
        Group::Named => {
            let fact = format!("レンが{}に夢中だった", work.1);
            right.push(event(days, Kind::Seen, Who::Owner, None, fact, &[work.0, work.1]));
            cue.words = ask(work.1, dice);
        }
        Group::WhoseIsIt => {
            right.push(likes(friend, days + 3, like.0, like.1));
            wrong.push(likes(other, days - 1, like.0, dice.pick(words.others)));
            cue.words = ask(like.0, dice);
        }
        Group::Changed => {
            let new = *dice.pick(words.others);
            right.push(likes(friend, days, like.0, new));
            wrong.push(likes(friend, days + 14, like.0, like.1));
            // They have the old one in mind.
            cue.words = ask(&format!("{}の{}", like.0, like.1), dice);
        }
        Group::OtherWords => {
            right.push(likes(friend, days, like.0, like.1));
            cue.words = ask(like.2, dice);
        }
        Group::OneLeadsToAnother => {
            // The friend asks for the one, and the other one is what there is to tell them.
            right.push(likes(friend, days + 2, work.0, work.1));
            let fact = format!("レンが{}を見せてくれた", work.1);
            right.push(event(days, Kind::Seen, Who::Owner, None, fact, &["見せてくれたもの", work.1]));
            cue.words = ask(work.0, dice);
        }
        Group::BothAreTrue => {
            let fact = |what: &str| format!("レンが{what}に夢中だった");
            let newer = format!("べつの{}", work.0);
            right.push(event(days + 9, Kind::Seen, Who::Owner, None, fact(work.1), &[work.0, work.1]));
            wrong.push(event(days, Kind::Seen, Who::Owner, None, fact(&newer), &[work.0, &newer]));
            cue.words = ask(work.1, dice);
        }
        Group::Meant => unreachable!("`meant` makes those"),
    }
    let mut events: Vec<(Event, u8)> =
        right.into_iter().map(|e| (e, 1)).chain(wrong.into_iter().map(|e| (e, 2))).collect();
    for _ in 0..noise {
        events.push((something_else(&world, words, (like.0, work.0), dice), 0));
    }
    events.sort_by_key(|(event, _)| event.at);
    let mut store = Store::in_memory().expect("it is in memory");
    let (mut right, mut wrong) = (Vec::new(), Vec::new());
    for (event, what) in events {
        let id = store.remember(&event, &event.fact, None).expect("it is in memory");
        match what {
            1 => right.push(id),
            2 => wrong.push(id),
            _ => {}
        }
    }
    // It has slept since.
    while store.dream(NOW).expect("it is in memory") {}
    Case { id: String::new(), group, store, cue, right, wrong }
}

/// Anything but what the case is about.
fn something_else(world: &World, words: &Words, not: (&str, &str), dice: &mut Dice) -> Event {
    let days = dice.up_to(60) as i64;
    let (mascot, person, name) = *dice.pick(&world.friends);
    match dice.up_to(6) {
        0 => {
            event(days, Kind::Played, Who::Mascot(mascot), Some(mascot), format!("{name}とボールで遊んだ"), &["ボール"])
        }
        1 => {
            event(days, Kind::Visited, Who::Mascot(mascot), Some(mascot), format!("{name}の家に行った"), &["おでかけ"])
        }
        2 => event(
            days,
            Kind::Liked,
            Who::Friend(person),
            Some(mascot),
            format!("{name}の家で撫でてもらった"),
            &["なでなで"],
        ),
        3 => {
            event(days, Kind::Quarrelled, Who::Mascot(mascot), Some(mascot), format!("{name}とけんかした"), &["けんか"])
        }
        4 => {
            let all: Vec<_> = words.likes.iter().filter(|like| like.0 != not.0).collect();
            let (kind, _, _) = **dice.pick(&all);
            let what = *dice.pick(words.others);
            let fact = format!("{name}が、{kind}は{what}だと言っていた");
            event(days, Kind::Talked, Who::Mascot(mascot), Some(mascot), fact, &[kind, what])
        }
        _ => {
            let all: Vec<_> = words.works.iter().filter(|work| work.0 != not.1).collect();
            let (kind, what, _) = **dice.pick(&all);
            event(days, Kind::Seen, Who::Owner, None, format!("レンが{what}に夢中だった"), &[kind, what])
        }
    }
}

/// From 0 to 1.
fn score(case: &mut Case, way: Way, dice: &mut Dice) -> f64 {
    let found: Vec<EventId> = match way {
        Way::Nothing => vec![],
        Way::Knows => case.right.clone(),
        Way::Chance => {
            let all = case.store.entries().expect("it is in memory");
            dice.shuffled(all.len()).into_iter().take(MOST).map(|i| all[i].id).collect()
        }
        Way::With(method) => {
            let found = recall(&case.store, method, &case.cue, MOST).expect("it is in memory");
            found.iter().map(|entry| entry.id).collect()
        }
    };
    let place = |id: &EventId| found.iter().position(|found| found == id);
    let first_wrong = case.wrong.iter().filter_map(place).min().unwrap_or(usize::MAX);
    let good = case.right.iter().filter(|id| place(id).is_some_and(|at| at < first_wrong)).count();
    good as f64 / case.right.len() as f64
}

pub fn rows(cases: &mut [Case], seed: u64) -> Vec<Row> {
    let methods = [Method::M0, Method::M1, Method::M2, Method::M3, Method::M4, Method::M5].map(Way::With);
    let mut rows = Vec::new();
    for way in [Way::Nothing, Way::Chance].into_iter().chain(methods).chain([Way::Knows]) {
        let mut dice = Dice::new(seed, 7);
        for case in &mut *cases {
            let started = Instant::now();
            let score = score(case, way, &mut dice);
            rows.push(Row {
                way: if let Way::With(method) = way { format!("{method:?}") } else { format!("{way:?}") },
                id: case.id.clone(),
                group: format!("{:?}", case.group),
                score,
                ms: started.elapsed().as_secs_f64() * 1000.0,
                note: case.cue.words.clone(),
            });
        }
    }
    rows
}
