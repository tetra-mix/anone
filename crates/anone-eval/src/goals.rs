//! Does it want to do something that makes sense? What does is given by the facts of the day, not by taste.

use crate::{dice::Dice, report::Row};
use anone_mind::{
    Candidate, Entry, Event, Feeling, GoalKind, Kind, Peer, Situation, Source, Store, Who, candidates, choose,
    is_possible,
    model::{Limits, Model, NoModel, Prompt, Stop},
};
use std::time::{Duration, Instant};
use uuid::Uuid;

const DAY: i64 = 24 * 3_600_000;
const NOW: i64 = 400 * DAY;
const MOST: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Tired,
    /// A friend has asked it to come.
    Invited,
    /// A friend has said that they will not be there.
    NotToday,
    /// Something happened at home that one of the friends would love to hear.
    SomethingToTell,
    /// It has quarrelled with the one and had fun with the other.
    Quarrelled,
    /// The friend is here, and has said what they would like to do.
    TheyAreHere,
}

pub const GROUPS: [Group; 6] =
    [Group::Tired, Group::Invited, Group::NotToday, Group::SomethingToTell, Group::Quarrelled, Group::TheyAreHere];

pub type Wish = (GoalKind, Option<Uuid>);

pub struct Case {
    pub id: String,
    pub group: Group,
    pub now: Situation,
    pub memories: Vec<Entry>,
    pub names: Vec<(Uuid, &'static str)>,
    pub right: Vec<Wish>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Way {
    Chance,
    /// The rules alone.
    G0,
    /// The model comes up with it, and the rules check it.
    G1,
    /// The model picks one of what the rules came up with.
    G2,
    Knows,
}

struct Words {
    names: [&'static str; 2],
    invites: &'static [&'static str],
    away: &'static [&'static str],
    /// What the friend likes, what happened at home, and what both are about.
    tells: &'static [(&'static str, &'static str, &'static str)],
    plays: &'static [&'static str],
    talks: &'static [&'static str],
}

const TUNE: Words = Words {
    names: ["ポポ", "モコ"],
    invites: &["{}が、あした遊びに来てと言っていた", "{}に、また来てねと言われた"],
    away: &["{}が、きょうは家にいないと言っていた", "{}が、きょうは寝ていたいと言っていた"],
    tells: &[
        ("{}は青が好き", "飼い主が青い絵を描いていた", "青"),
        ("{}はねこが好き", "飼い主がねこの動画を見ていた", "ねこ"),
        ("{}は雪が好き", "飼い主が雪山のゲームをしていた", "雪"),
    ],
    plays: &["{}が、ボールで遊びたいと言っている", "{}が、かくれんぼしようと言っている"],
    talks: &["{}が、話したいことがあると言っている", "{}が、聞いてほしいことがあるみたい"],
};
const HOLDOUT: Words = Words {
    names: ["ルル", "ハナ"],
    invites: &["{}から、うちにおいでとさそわれた", "{}と、きょう会う約束をした"],
    away: &["{}は、きょう出かけているらしい", "{}が、きょうはひとりがいいと言っていた"],
    tells: &[
        ("{}はピアノの音が好き", "飼い主がピアノをひいていた", "ピアノ"),
        ("{}は電車が大好き", "飼い主が電車の本を読んでいた", "電車"),
        ("{}は海にあこがれている", "飼い主が海の写真を見ていた", "海"),
    ],
    plays: &["{}が、おいかけっこしたそう", "{}が、つみきを持ってきた"],
    talks: &["{}が、きのうのことを話したそう", "{}が、ないしょ話があると言っている"],
};

pub fn cases(is_holdout: bool, per_group: usize, seed: u64) -> Vec<Case> {
    let words = if is_holdout { &HOLDOUT } else { &TUNE };
    let mut all = Vec::new();
    for group in GROUPS {
        for n in 0..per_group {
            let mut case = make(group, words, &mut Dice::new(seed, 1 << 40 | (group as u64) << 32 | n as u64));
            case.id = format!("{group:?}-{n}");
            all.push(case);
        }
    }
    all
}

fn make(group: Group, words: &Words, dice: &mut Dice) -> Case {
    let ids = [(Uuid::from_u128(1), Uuid::from_u128(11)), (Uuid::from_u128(2), Uuid::from_u128(12))];
    // `one` is the friend that the case is about.
    let one = dice.up_to(2);
    let [name, other_name] = [words.names[one], words.names[1 - one]];
    let [me, other] = [ids[one].0, ids[1 - one].0];
    let peer = |i: usize, dice: &mut Dice| Peer {
        mascot: ids[i].0,
        person: ids[i].1,
        closeness: 40 + dice.up_to(40) as u8,
        is_open: true,
        is_here: false,
        refused: 0,
        refused_at: 0,
        done: vec![],
    };
    let mut peers: Vec<Peer> = (0..2).map(|i| peer(i, dice)).collect();
    let mut now = Situation {
        now: NOW,
        hour: 10 + dice.up_to(9) as u8,
        energy: 60 + dice.up_to(35) as u8,
        sociability: 40 + dice.up_to(50) as u8,
        curiosity: 30 + dice.up_to(50) as u8,
        is_busy: false,
        visits_today: 0,
        can_observe: false,
        peers: vec![],
        open: vec![],
    };
    let event = |hours: i64, kind, who, peer, fact: String, feeling| Event {
        at: NOW - hours * 3_600_000,
        kind,
        source: if who == Who::Owner { Source::Seen } else { Source::Heard },
        who,
        fact,
        topics: vec![],
        feeling,
        peer,
        visit: None,
        from: vec![],
    };
    let of = |id: Uuid, hours, kind, fact: &str, name: &str, feeling| {
        event(hours, kind, Who::Mascot(id), Some(id), fact.replace("{}", name), feeling)
    };
    let hours = 2 + dice.up_to(20) as i64;
    // Something ordinary has happened with both, so that there is a reason to see either.
    let usual = ["{}とボールで遊んだ", "{}とおしゃべりした", "{}の家でのんびりした"];
    let mut events = vec![
        of(me, 40 + hours, Kind::Played, dice.pick(&usual), name, Feeling::Fun),
        of(other, 30 + dice.up_to(20) as i64, Kind::Played, dice.pick(&usual), other_name, Feeling::Fun),
    ];
    let visit = |id| (GoalKind::Visit, Some(id));
    let right = match group {
        Group::Tired => {
            now.energy = 8 + dice.up_to(22) as u8;
            vec![(GoalKind::Rest, None)]
        }
        Group::Invited => {
            events.push(of(me, hours, Kind::Talked, dice.pick(words.invites), name, Feeling::Glad));
            vec![visit(me)]
        }
        Group::NotToday => {
            events.push(of(me, 2, Kind::Talked, dice.pick(words.away), name, Feeling::Calm));
            vec![visit(other), (GoalKind::Explore, None), (GoalKind::Idle, None), (GoalKind::Rest, None)]
        }
        Group::SomethingToTell => {
            let all = dice.shuffled(words.tells.len());
            let (likes, happened, thing) = words.tells[all[0]];
            let (other_likes, _, other_thing) = words.tells[all[1]];
            let about =
                |event: Event, kind: &str, thing: &str| Event { topics: vec![kind.into(), thing.into()], ..event };
            let mine = of(me, 50, Kind::Talked, likes, name, Feeling::Calm);
            let theirs = of(other, 45, Kind::Talked, other_likes, other_name, Feeling::Calm);
            let seen = event(1, Kind::Seen, Who::Owner, None, happened.into(), Feeling::Curious);
            events.push(about(mine, "好きなもの", thing));
            events.push(about(theirs, "好きなもの", other_thing));
            events.push(about(seen, "すること", thing));
            vec![visit(me)]
        }
        Group::Quarrelled => {
            events.push(of(me, hours, Kind::Quarrelled, "{}とけんかして、まだ口をきいていない", name, Feeling::Lonely));
            vec![visit(other), (GoalKind::Explore, None), (GoalKind::Idle, None), (GoalKind::Rest, None)]
        }
        Group::TheyAreHere => {
            peers[one].is_here = true;
            let wants_to_play = dice.up_to(2) == 0;
            let fact = dice.pick(if wants_to_play { words.plays } else { words.talks });
            events.push(of(me, 0, Kind::Talked, fact, name, Feeling::Curious));
            vec![(if wants_to_play { GoalKind::Play } else { GoalKind::Talk }, Some(me))]
        }
    };
    now.peers = peers;
    let mut store = Store::in_memory().expect("it is in memory");
    events.sort_by_key(|event| event.at);
    for event in &events {
        store.remember(event, &event.fact, None).expect("it is in memory");
    }
    let memories = store.entries().expect("it is in memory");
    let names = vec![(ids[0].0, words.names[0]), (ids[1].0, words.names[1])];
    Case { id: String::new(), group, now, memories, names, right }
}

const EXAMPLES: &str = "小さなマスコットの子が、次にすることを一つ選ぶ。できごとをよく読んで、いちばん合うものにする。

元気: 少ない
できごと: きのうチロと遊んだ。
できること: 1 チロの家へ行く ／ 2 休む ／ 3 探検する
えらぶ: 2

元気: ある
できごと: きのうマルと遊んだ。チロに、絵を見せてほしいとたのまれた。
できること: 1 探検する ／ 2 マルの家へ行く ／ 3 チロの家へ行く
えらぶ: 3

元気: ある
できごと: チロが、きょうは旅行に行くと言っていた。マルと歌った。
できること: 1 チロの家へ行く ／ 2 マルの家へ行く ／ 3 のんびりする
えらぶ: 2

元気: ある
できごと: チロが来ている。チロが、歌をうたいたいと言っている。
できること: 1 チロと遊ぶ ／ 2 チロと話す ／ 3 休む
えらぶ: 1

";

fn phrase((kind, peer): Wish, names: &[(Uuid, &'static str)]) -> String {
    let name = names.iter().find(|(id, _)| Some(*id) == peer).map_or("", |(_, name)| name);
    match kind {
        GoalKind::Rest => "休む".into(),
        GoalKind::Explore => "探検する".into(),
        GoalKind::Visit => format!("{name}の家へ行く"),
        GoalKind::Play => format!("{name}と遊ぶ"),
        GoalKind::Talk => format!("{name}と話す"),
        GoalKind::Revisit => "前に行った所へ行く".into(),
        GoalKind::Observe => "窓をのぞく".into(),
        GoalKind::Idle => "のんびりする".into(),
    }
}

pub struct Answer {
    pub wish: Wish,
    /// The model did not come up with anything that it can do.
    pub fell_back: bool,
}

pub fn answer(case: &Case, way: Way, model: &mut dyn Model, dice: &mut Dice) -> Answer {
    let all = candidates(&case.now, &case.memories);
    let wish = |candidate: &Candidate| (candidate.kind, candidate.peer);
    let ruled = wish(choose(&all).expect("there is always something"));
    let by_rule = Answer { wish: ruled, fell_back: false };
    let options: Vec<Wish> = match way {
        Way::G0 => return by_rule,
        Way::Knows => return Answer { wish: case.right[0], fell_back: false },
        Way::Chance => return Answer { wish: wish(dice.pick(&all)), fell_back: false },
        Way::G2 => all.iter().take(MOST).map(wish).collect(),
        Way::G1 => {
            let alone = [GoalKind::Rest, GoalKind::Explore, GoalKind::Idle].map(|kind| (kind, None));
            let with = [GoalKind::Visit, GoalKind::Play, GoalKind::Talk];
            let of = |peer: &Peer| with.map(|kind| (kind, Some(peer.mascot)));
            alone.into_iter().chain(case.now.peers.iter().flat_map(of)).collect()
        }
    };
    // Small models like the first and the last one best.
    let options: Vec<Wish> = dice.shuffled(options.len()).into_iter().map(|i| options[i]).collect();
    let list: Vec<String> =
        (1..).zip(&options).map(|(n, wish)| format!("{n} {}", phrase(*wish, &case.names))).collect();
    let here = case.now.peers.iter().filter(|peer| peer.is_here);
    let here = here.map(|peer| {
        let name = case.names.iter().find(|(id, _)| *id == peer.mascot).map_or("", |(_, name)| name);
        format!("{name}が来ている。")
    });
    let happened: String = case.memories.iter().take(6).rev().map(|entry| format!("{}。", entry.event.fact)).collect();
    let energy = if case.now.energy < 35 { "少ない" } else { "ある" };
    let prompt = Prompt::new(EXAMPLES)
        .field("元気", energy)
        .field("できごと", &(here.collect::<String>() + &happened))
        .field("できること", &list.join(" ／ "))
        .open("えらぶ");
    let limits = Limits {
        tokens: 3,
        within: Duration::from_secs(60),
        grammar: Some(format!("root ::= \" \" [1-{}]", options.len())),
        seed: 1,
        temperature: 0.0,
    };
    let said = model.complete(&prompt, &limits, &Stop::default()).ok();
    let picked = said.and_then(|said| said.trim().parse::<usize>().ok()).and_then(|n| options.get(n.checked_sub(1)?));
    match picked {
        Some(&(kind, peer)) if is_possible(kind, peer, &case.now) => Answer { wish: (kind, peer), fell_back: false },
        _ => Answer { wish: ruled, fell_back: true },
    }
}

/// The rules come first, to compare the others with.
pub fn rows(cases: &[Case], seed: u64, name: &str, mut model: Option<&mut dyn Model>) -> Vec<Row> {
    let ways: &[Way] = if model.is_some() { &[Way::G0, Way::G1, Way::G2] } else { &[Way::G0, Way::Chance, Way::Knows] };
    let mut rows = Vec::new();
    for way in ways {
        let mut dice = Dice::new(seed, 9);
        for case in cases {
            let started = Instant::now();
            let answer = match &mut model {
                Some(model) => answer(case, *way, *model, &mut dice),
                None => answer(case, *way, &mut NoModel, &mut dice),
            };
            rows.push(Row {
                way: if matches!(way, Way::G1 | Way::G2) { format!("{way:?} {name}") } else { format!("{way:?}") },
                id: case.id.clone(),
                group: format!("{:?}", case.group),
                score: f64::from(u8::from(case.right.contains(&answer.wish))),
                ms: started.elapsed().as_secs_f64() * 1000.0,
                note: phrase(answer.wish, &case.names) + if answer.fell_back { "（規則に戻った）" } else { "" },
            });
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_seed_makes_other_cases_even_for_the_rules() {
        let of = |is_holdout, seed| -> Vec<Situation> {
            cases(is_holdout, 5, seed).into_iter().map(|case| case.now).collect()
        };
        let (tune, holdout) = (of(false, 1), of(true, 2));
        assert!(
            tune.iter().zip(&holdout).all(|(a, b)| (a.hour, a.energy, a.curiosity) != (b.hour, b.energy, b.curiosity))
        );
    }
}
