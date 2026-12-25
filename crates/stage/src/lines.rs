//! What the mascots say. To each other they only talk about what both of them see right now: never about their owners, what
//! was said to one of them, or a message that one carries. That stays so when a model writes the lines.

use anone_behavior::{Activity, Heard, Subject, Temper, Topic};
use anone_core::types::{Tale, TaleKind};

/// Said by turns. The first line is by the one who begins.
pub type Lines = &'static [&'static str];

pub fn of(subject: Subject) -> Lines {
    match subject {
        Subject::Topic(Topic::FirstVisit) => &["おじゃまします", "いらっしゃい！"],
        Subject::Topic(Topic::VisitAgain) => &["また来たよ", "おかえり…じゃないや"],
        Subject::Topic(Topic::Pin) => &["見て、もらった！", "いいなあ"],
        Subject::Topic(Topic::LeavesSoon) => &[LEAVES, "え、もう？", "また来る！"],
        Subject::Topic(Topic::CameBack) => &["あ、来てたの？", "おじゃましてるよ", "ゆっくりしてって"],
        Subject::Topic(Topic::MadeUp) => &["このまえは、ごめん", "もういいよ", "へへ"],
        Subject::Topic(Topic::Quarrel { count }) => QUARRELS[count % QUARRELS.len()],
        Subject::Topic(Topic::Played { count }) => AFTER_PLAY[count % AFTER_PLAY.len()],
        Subject::Topic(Topic::Chased { count }) => AFTER_CHASE[count % AFTER_CHASE.len()],
        Subject::Small(count) => SMALL_TALK[count % SMALL_TALK.len()],
    }
}

/// What a mascot says to itself when it begins something, if it says anything.
pub fn mutter(about: Activity) -> &'static str {
    match about {
        Activity::Rest => "ねむい…",
        Activity::Daydream | Activity::Beside => "ぼーっとしよ",
        Activity::Watch => "画面、広いね",
        Activity::Wander => "すみっこ、いいね",
    }
}

/// To the person, before it goes out. Where to is for them to find out.
pub const GOODBYE: &str = "ちょっと行ってくる";

/// To its own person, about where it was. Only what has really happened there, and nothing that would make anyone feel bad.
pub fn tale(tale: &Tale) -> String {
    let Tale { host_name: host, host_mascot_name: mascot, .. } = tale;
    match tale.kind {
        TaleKind::Played => format!("{mascot}と遊んだ！"),
        TaleKind::Petted => format!("{host}に撫でてもらった"),
        TaleKind::Pin => format!("これ、{host}にもらった"),
        TaleKind::Quarrelled => format!("{mascot}とけんかした"),
        TaleKind::MadeUp => format!("{mascot}と仲直りした"),
        TaleKind::HostSlept => format!("{mascot}、寝てた"),
        TaleKind::HostOut => format!("{mascot}、いなかった"),
        TaleKind::Busy => format!("{host}、忙しそうだった"),
        TaleKind::Late => format!("{host}、夜ふかししてた"),
        TaleKind::Message => format!("{host}から伝言だよ"),
    }
}

/// To the person, before they tell it anything. The write bubble says the same.
pub const LOOSE_TONGUE: &str = "わたし、口が軽いよ";

/// By a guest that finds only the cushion, and before it goes home again.
pub const NOBODY_HOME: &str = "あれ、いないの？";
pub const LEAVES: &str = "そろそろ帰るね";

/// The first thing that a mascot ever says, to the person who has called it.
pub fn who_is_there(temper: Temper) -> &'static str {
    match temper {
        Temper::Outgoing => "ねえ、だれ！？",
        Temper::Reserved => "…だれ？",
        Temper::Curious => "ここどこ？ だれ？",
        Temper::Warm => "おはよう。だれ？",
        Temper::Anxious => "だ、だれ…？",
        Temper::Proper => "はじめまして。だれ？",
        Temper::Sleepy => "ふあ…だれ？",
    }
}

/// To the person, who spoke to everyone here. It does not know what was said, so it does not act as if it did.
pub fn answer(heard: Heard, count: usize) -> &'static str {
    let lines: &[&str] = if heard.is_question {
        &["さあ…", "どうだろ", "なんだろね"]
    } else {
        &["うん", "へえ", "そっか"]
    };
    lines[count % lines.len()]
}

const AFTER_PLAY: &[Lines] =
    &[&["高くとべた！", "見てた！"], &["ぴったり！", "もう一回！"], &["目がまわる…", "だいじょうぶ？"]];

const AFTER_CHASE: &[Lines] = &[&["はやい！", "へへ"], &["つかれた…", "ひとやすみ"]];

/// About nothing, and either of them could begin it.
const QUARRELS: &[Lines] = &[
    &["ちょっと、近い！", "近くないもん", "ふん"],
    &["じろじろ見ないで！", "見てないもん", "ふん"],
    &["いま、まねした？", "そっちこそ", "ふん"],
];

const SMALL_TALK: &[Lines] = &[
    &["すみっこ、いいね", "わかる"],
    &["なに考えてた？", "なんにも", "いいね"],
    &["画面、広いね", "はしっこ遠いよ"],
    &["髪さわっていい？", "だめ！"],
    &["ねむい…", "ぼーっとしよ"],
    &["にらめっこしよ", "…", "負けた！"],
];
