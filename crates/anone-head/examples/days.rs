//! Some days with one mascot and no friends, in a moment: how often it begins to talk, and with what.
//! `cargo run --release -p anone-head --example days -- [usual] [gentle] [days] [how many of a hundred lines get an answer]`

use anone_head::{Chat, Chattiness, Person, tastes_of, told_by_owner};
use anone_mind::{
    Store,
    sight::{Activity, Sight, Sureness, Topic},
};
use anone_voice::{Manner, Scene, open};
use serde::de::DeserializeOwned;
use std::{collections::BTreeMap, time::Duration};
use uuid::Uuid;

const SECOND: i64 = 1000;
const HOUR: i64 = 3600 * SECOND;
const DAY: i64 = 24 * HOUR;
/// From an hour to another one, at the PC.
const AT_PC: &[(i64, i64)] = &[(9, 12), (13, 18), (20, 24)];

struct Dice(u64);

impl Dice {
    fn up_to(&mut self, most: u64) -> i64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) % most) as i64
    }
}

fn arg<T: DeserializeOwned + Default>(n: usize) -> T {
    std::env::args().nth(n).and_then(|arg| serde_json::from_value(arg.into()).ok()).unwrap_or_default()
}

fn main() {
    let number = |n: usize, or| std::env::args().nth(n).and_then(|arg| arg.parse().ok()).unwrap_or(or);
    let (chattiness, manner): (Chattiness, Manner) = (arg(1), arg(2));
    let (days, answers): (i64, i64) = (number(3, 7), number(4, 30));
    let mascot = Uuid::from_u128(0x1234_5678_9abc_def0_1234_5678_9abc_def0);
    let mut store = Store::in_memory().unwrap();
    let start = 20_000 * DAY;
    for event in tastes_of(mascot, start) {
        store.remember_open(&event, &event.fact).unwrap();
    }
    let (mut chat, mut dice) = (Chat::default(), Dice(7));
    let mut works_until = start;
    let mut works_from = start;
    let mut pauses_until = start;
    let mut replies: Option<(i64, Option<&str>)> = None;
    let mut counts: BTreeMap<i64, (u32, u32)> = BTreeMap::new();
    for now in (start..start + days * DAY).step_by(5 * SECOND as usize) {
        let (day, hour) = ((now - start) / DAY, now % DAY / HOUR);
        if !AT_PC.iter().any(|(from, to)| (*from..*to).contains(&hour)) {
            continue;
        }
        if now >= pauses_until {
            works_from = now;
            works_until = now + (1 + dice.up_to(25)) * 60 * SECOND;
            pauses_until = works_until + (20 + dice.up_to(220)) * SECOND;
        }
        let idle = (now - works_until).max(0);
        let is_busy = works_until - works_from > 120 * SECOND && now - works_from > 120 * SECOND && idle < 60 * SECOND;
        // Two or three times a day there is something new on the screen.
        if now % (3 * HOUR) == 0 {
            let activity =
                [Activity::Draws, Activity::Watches, Activity::Writes, Activity::LooksUp][dice.up_to(4) as usize];
            let sight = Sight::new(activity, None, Sureness::Read).about(Topic::ALL[dice.up_to(26) as usize]);
            if let Some(event) = sight.event("レン", now) {
                store.remember(&event, &event.fact, None).unwrap();
            }
        }
        if let Some((_, words)) = replies.take_if(|(at, _)| now >= *at) {
            let words =
                words.unwrap_or(["そうだね", "どうだろうね", "たしかに", "ほんとだ", "へえ"][dice.up_to(5) as usize]);
            let asked = chat.heard(&mut store, words, now).unwrap();
            chat.answered(&store, mascot, words, asked, now + 5 * SECOND).unwrap();
            if let Some(event) = told_by_owner("レン", words, asked, now) {
                store.remember(&event, &event.fact, None).unwrap();
            }
            println!("        　　レン「{words}」");
        }
        let person = Person {
            idle: Some(Duration::from_millis(idle as u64)),
            is_busy,
            is_quiet: false,
            sees: true,
            is_writing: false,
            sleeps: false,
        };
        let line = chat.next(&mut store, mascot, person, chattiness, (now, hour as u8)).unwrap();
        let Some(line) = line else { continue };
        let scene = Scene { to: "レン", is_owner: true, manner, last: &[], seed: (now / SECOND) as u32 };
        let text = open(&line.open, &scene);
        let count = counts.entry(day).or_default();
        if count.0 + count.1 == 0 {
            println!("\n{}日目", day + 1);
        }
        println!("{:02}:{:02}　{text}", hour, now % HOUR / (60 * SECOND));
        count.0 += 1;
        if dice.up_to(100) < answers {
            let answer = [
                ("好きな色", "青かな"),
                ("好きな食べもの", "カレー"),
                ("好きな季節", "秋が好き"),
                ("好きな動物", "ハムスター"),
                ("にがてな食べもの", "トマト"),
                ("食べた", "カレー食べたよ"),
                ("好きな曜日", "金曜日"),
                ("好きな花", "ひまわりかな"),
                ("好きな映画", "いろいろあるよ"),
                ("好きなおかし", "チョコレート"),
                ("どっちが", "うーん、迷うなあ"),
                ("どんな日", "ふつうの日だったよ"),
                ("どうなった", "だいたいできたよ"),
                ("なにする", "まだ決めてない"),
                ("最近", "なんだろう、思い出せないや"),
                ("外", "晴れてるよ"),
                ("おかえり", "ただいま"),
                ("おはよう", "おはよう"),
            ];
            let answer = answer.iter().find(|(asks, _)| text.contains(asks)).map(|(_, answer)| *answer);
            replies = Some((now + 15 * SECOND, answer));
        }
    }
    println!();
    for (day, (said, _)) in counts {
        println!("{}日目: {said}回", day + 1);
    }
}
