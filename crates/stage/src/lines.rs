//! What the mascots say. To each other they only talk about what both of them see right now: never about their owners, what
//! was said to one of them, or a message that one carries. That stays so when a model writes the lines.

use anone_behavior::{Activity, Game, Heard, Subject, Temper, Thing, Topic};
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
        Subject::Topic(Topic::Quarrel { count }) => by_turns(QUARRELS, count),
        Subject::Topic(Topic::Played { game, count }) => by_turns(after(game), count),
        Subject::Topic(Topic::About { thing, count }) => by_turns(about(thing), count),
        Subject::Small(count) => by_turns(SMALL_TALK, count),
    }
}

fn by_turns<T: Copy>(all: &[T], count: usize) -> T {
    all[count % all.len()]
}

/// To the other one, to play.
pub fn invite(game: Game, count: usize) -> &'static str {
    let lines: &[&str] = match game {
        Game::Hop => &["ジャンプしよ！", "どっちが高いかな"],
        Game::Chase => &["おいかけっこしよ！", "つかまえてみて！"],
        Game::With(Thing::Ball) => &["ボールしよ！", "いくよー！", "落としたら負けね"],
        Game::With(Thing::Book) => &["いっしょに読も", "この本、見て"],
        Game::With(Thing::Computer) => &["これ見て見て", "いいもの見つけた"],
        Game::With(Thing::Magnifier) => &["ちょっと見せて", "じっとしてて"],
    };
    by_turns(lines, count)
}

/// Not now, and nobody has to mind.
pub fn decline(count: usize) -> &'static str {
    by_turns(&["いまはいいや", "あとでね", "んー、また今度"], count)
}

/// What a mascot says to itself when it begins something, if it says anything.
pub fn mutter(about: Activity) -> &'static str {
    match about {
        Activity::Rest => "ねむい…",
        Activity::Daydream | Activity::Beside => "ぼーっとしよ",
        Activity::Watch => "画面、広いね",
        Activity::Wander => "すみっこ、いいね",
        Activity::With(Thing::Ball) => "ころころ…",
        Activity::With(Thing::Book) => "つづき読も",
        Activity::With(Thing::Computer) => "カタカタしよ",
        Activity::With(Thing::Magnifier) => "なにかないかな",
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
    by_turns(lines, count)
}

fn after(game: Game) -> &'static [Lines] {
    match game {
        Game::Hop => &[
            &["高くとべた！", "見てた！"],
            &["ぴったり！", "もう一回！"],
            &["目がまわる…", "だいじょうぶ？", "だいじょばない"],
        ],
        Game::Chase => {
            &[&["はやい！", "へへ"], &["つかれた…", "ひとやすみ"], &["つかまえた！", "ずるい！", "ずるくない！"]]
        }
        Game::With(Thing::Ball) => &[
            &["つづいたね！", "あとちょっとだった", "もう一回やる？"],
            &["あー、落ちた！", "いまの高すぎ！", "ごめんごめん"],
            &["ナイス！", "そっちもナイス！"],
            &["おでこ痛い…", "まるくなった？", "もとからまるい"],
        ],
        Game::With(Thing::Book) => &[
            &["つづき、気になる", "次のページいい？", "まだ読んでる！"],
            &["この絵、かわいい", "どれどれ", "これ！", "ほんとだ"],
            &["むずかしいね", "字が多いね", "絵だけ見よ"],
            &["犯人、だれだと思う？", "このひと", "えー、うそだ"],
        ],
        Game::With(Thing::Computer) => &[
            &["これ、どうやるの？", "ここ押すんだよ", "おおー"],
            &["ねこの動画だ", "もう一回見よ", "もう一回ね"],
            &["いまの消えた？", "なにも押してないよ", "押したでしょ"],
            &["ゲームしよ", "先にやっていいよ", "やった！"],
        ],
        Game::With(Thing::Magnifier) => &[
            &["目、おっきい！", "そっちもだよ！"],
            &["まつげ、発見！", "それだけ？", "それだけ！"],
            &["ほっぺ、ぷにぷに", "近い近い！", "へへ"],
        ],
    }
}

/// To the one who has it.
fn about(thing: Thing) -> &'static [Lines] {
    match thing {
        Thing::Ball => &[&["いいボールだね", "でしょ"]],
        Thing::Book => &[
            &["なに読んでるの？", "ぼうけんの話", "いいなあ"],
            &["おもしろい？", "いまいいところ", "あとで教えて"],
            &["それ、何ページ？", "3ページめ", "まだまだだね"],
        ],
        Thing::Computer => &[
            &["なにしてるの？", "カタカタしてる", "かっこいい"],
            &["お仕事？", "ごっこ", "ごっこかー"],
            &["それ、おもしろい？", "見る？", "あとで見る"],
        ],
        Thing::Magnifier => &[
            &["なに見てるの？", "ほこり", "ほこりかー"],
            &["探しもの？", "うん、なにか", "なにかって？", "なにか！"],
            &["名探偵だ", "事件はどこかな", "ここは平和だよ"],
        ],
    }
}

/// About nothing, and either of them could begin it.
const QUARRELS: &[Lines] = &[
    &["ちょっと、近い！", "近くないもん", "ふん"],
    &["じろじろ見ないで！", "見てないもん", "ふん"],
    &["いま、まねした？", "そっちこそ", "ふん"],
];

const SMALL_TALK: &[Lines] = &[
    &["すみっこ、いいね", "わかる", "おちつくよね"],
    &["しりとりしよ", "いいよ、りんご", "ごりら", "らっこ", "こあら", "また「ら」だ！"],
    &["なに考えてた？", "なんにも", "いいね"],
    &["じゃんけんしよ", "手がないよ", "じゃあ顔で", "ぐー！"],
    &["画面、広いね", "はしっこ遠いよ", "いつか行こ"],
    &["髪さわっていい？", "だめ！", "ちょっとだけ", "ちょっとならいい"],
    &["にらめっこしよ", "いいよ", "…", "…ぷっ", "勝った！"],
    &["ねむい…", "ぼーっとしよ", "うん"],
    &["雲、食べてみたいな", "わたあめ味かな", "ぜったいそう"],
    &["まる、さんかく", "しかく！", "正解！"],
    &["好きな食べもの、なに？", "プリン", "わかる", "そっちは？", "プリン！"],
    &["ひみつ基地つくろ", "どこに？", "このへん", "もう見えてるよ"],
    &["ものまねします", "どうぞ", "…ねこ！", "似てる！"],
    &["あっちむいて…", "ほい！", "あ、つられた"],
    &["もし飛べたら？", "上から見る", "なにを？", "ここ！"],
    &["なぞなぞです", "はい", "まるくて動くもの", "わたし！", "正解！"],
    &["せーので言お", "なにを？", "せーの", "え、待って"],
    &["いま何時だろ", "おやつの時間", "いつもそれ"],
    &["静かだね", "しゃべっちゃった", "ほんとだ"],
    &["ねえねえ", "なに？", "呼んだだけ", "もう！"],
    &["背、のびた？", "わかる？", "気のせいかも"],
    &["いち、に", "さん、し", "ご！", "そろった！"],
    &["カーソル、はやいね", "つかまえられる？", "むり"],
    &["うた、うたお", "ららら", "るるる", "いい感じ"],
    &["海、見たことある？", "画面でなら", "青いよね", "青い"],
    &["いまのだれの声？", "きみの", "そっか"],
];
