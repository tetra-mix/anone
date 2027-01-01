//! The manners there are to choose from: what a set phrase sounds like in each of them, and how to tell what a line in one of
//! them would be in plain words. The checks only know plain words.

use anone_mind::Feeling;
use serde::{Deserialize, Serialize};

/// How it talks. What it says does not depend on that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Manner {
    #[default]
    Gentle,
    Lively,
    /// Few words.
    Shy,
    /// It takes its time.
    Easygoing,
    /// Curt, and kind all the same.
    Blunt,
    /// As in Osaka.
    Kansai,
}

/// What ends a sentence on something that has happened, and on what something is. The first of each is for the one who did it.
struct Ends {
    did: [&'static str; 2],
    is: [&'static str; 2],
    /// After うれしい and the like, and after しょんぼり.
    feels: [&'static str; 2],
}

impl Manner {
    pub const ALL: [Self; 6] = [Self::Gentle, Self::Lively, Self::Shy, Self::Easygoing, Self::Blunt, Self::Kansai];

    /// To choose by.
    pub fn sample(self) -> String {
        self.tell("ボールで遊んだ", true, false, Some("たのしい"), usize::MAX)
    }

    fn ends(self) -> Ends {
        let (did, is, feels) = match self {
            Self::Gentle => (["ね", "よ"], ["だね", "だよ"], ["", ""]),
            Self::Lively => (["ね！", "よ！"], ["だね！", "だよ！"], ["！", "…"]),
            Self::Shy => (["ね", ""], ["だね", ""], ["", ""]),
            Self::Easygoing => (["ねえ", "よお"], ["だねえ", "だよお"], ["なあ", "だあ"]),
            Self::Blunt => (["な", "ぞ"], ["だな", "だ"], ["ぞ", "だ"]),
            Self::Kansai => (["なあ", "で"], ["やなあ", "やで"], ["わ", "や"]),
        };
        Ends { did, is, feels }
    }

    /// A fact as this one tells it. `felt` comes after it if it is short enough.
    pub(crate) fn tell(self, fact: &str, is_verb: bool, is_shared: bool, felt: Option<&str>, most: usize) -> String {
        let ends = self.ends();
        let end = (if is_verb { ends.did } else { ends.is })[usize::from(!is_shared)];
        let fact =
            if self == Self::Kansai { fact.replace("って言ってた", "って言うてた") } else { fact.into() };
        let line = format!("{fact}{end}");
        let Some(felt) = felt else { return line };
        let stop = if line.ends_with('！') { "" } else { "。" };
        let feels = ends.feels[usize::from(felt == "しょんぼり")];
        let all = format!("{line}{stop}{felt}{feels}");
        if all.chars().count() > most { line } else { all }
    }

    pub(crate) fn nods(self, feeling: Feeling) -> &'static [&'static str] {
        use Feeling::*;
        match (self, feeling) {
            (Self::Gentle, Glad) => &["わあ、よかったね", "いいね、いいね"],
            (Self::Gentle, Fun) => &["いいなあ、たのしそう", "あはは、いいね"],
            (Self::Gentle, Curious) => &["へえ、気になる", "えっ、そうなの？", "ふうん、もっと聞きたいな"],
            (Self::Gentle, Lonely) => &["そっかあ。ちょっとさみしいね", "そっかあ"],
            (Self::Gentle, Sorry) => &["そっか、ざんねんだったね", "そっかあ、うん"],
            (Self::Gentle, Calm) => &["へえ、そうなんだ", "うんうん", "ふうん"],
            (Self::Lively, Glad) => &["わあ！よかったね！", "いいねいいね！"],
            (Self::Lively, Fun) => &["いいなあ！たのしそう！", "あはは！いいね！"],
            (Self::Lively, Curious) => &["えっ、そうなの？", "へえ！気になる！", "なになに？"],
            (Self::Lively, Lonely) => &["ええっ、さみしいよ！", "そっかあ…"],
            (Self::Lively, Sorry) => &["ええっ、ざんねん！", "そっかあ…"],
            (Self::Lively, Calm) => &["へえ！そうなんだ！", "うんうん！", "そっか！"],
            (Self::Shy, Glad) => &["…よかったね", "うん、いいね"],
            (Self::Shy, Fun) => &["…たのしそう", "いいな…"],
            (Self::Shy, Curious) => &["…気になる", "…そうなの？", "ふうん…"],
            (Self::Shy, Lonely) => &["…さみしいね", "そっか…"],
            (Self::Shy, Sorry) => &["…ざんねん", "そっか…"],
            (Self::Shy, Calm) => &["…そうなんだ", "うん…", "…ふうん"],
            (Self::Easygoing, Glad) => &["わあ、よかったねえ", "いいねえ"],
            (Self::Easygoing, Fun) => &["たのしそうだねえ", "ふふ、いいなあ"],
            (Self::Easygoing, Curious) => &["へええ、気になるなあ", "そうなのお？", "ふうん、いいねえ"],
            (Self::Easygoing, Lonely) => &["そっかあ。さみしいねえ", "そっかあ"],
            (Self::Easygoing, Sorry) => &["ありゃあ、ざんねんだねえ", "そっかあ"],
            (Self::Easygoing, Calm) => &["へええ、そうなんだあ", "うんうん、そっかあ", "ふうん"],
            (Self::Blunt, Glad) => &["よかったな", "やるな"],
            (Self::Blunt, Fun) => &["たのしそうだな", "いいな、それ"],
            (Self::Blunt, Curious) => &["へえ、気になるな", "そうなのか？", "ふうん"],
            (Self::Blunt, Lonely) => &["そうか。さみしいな", "そうか…"],
            (Self::Blunt, Sorry) => &["そうか。ざんねんだな", "まあ、気にするな"],
            (Self::Blunt, Calm) => &["そうか", "ああ", "ふうん"],
            (Self::Kansai, Glad) => &["よかったやん", "ええやん、ええやん"],
            (Self::Kansai, Fun) => &["たのしそうやん", "ええなあ、それ"],
            (Self::Kansai, Curious) => &["へえ、気になるわ", "えっ、そうなん？", "ほんまに？"],
            (Self::Kansai, Lonely) => &["そうかあ。さみしいなあ", "そうなんや…"],
            (Self::Kansai, Sorry) => &["そうかあ、ざんねんやなあ", "ありゃあ、そうなんや"],
            (Self::Kansai, Calm) => &["へえ、そうなんや", "せやなあ", "ふうん"],
        }
    }

    /// `{}` is what it asks about. Whoever hears it knows a question by its mark.
    pub(crate) fn asks(self, for_favorite: bool) -> &'static [&'static str] {
        match (self, for_favorite) {
            (Self::Gentle, true) => &["ねえ、{}ってある？", "{}、ある？"],
            (Self::Gentle, false) => &["ねえ、{}って好き？", "{}、好き？"],
            (Self::Lively, true) => &["ねえねえ、{}ってある？", "{}ってなあに？"],
            (Self::Lively, false) => &["ねえねえ、{}って好き？", "{}、好き？"],
            (Self::Shy, true) => &["…{}、ある？", "{}って、ある…？"],
            (Self::Shy, false) => &["…{}、好き？", "{}、好き…？"],
            (Self::Easygoing, true) => &["ねえねえ、{}ってあるのお？", "{}、あるかなあ？"],
            (Self::Easygoing, false) => &["ねえねえ、{}って好きかなあ？", "{}、好きなのお？"],
            (Self::Blunt, true) => &["{}、あるか？", "なあ、{}はあるのか？"],
            (Self::Blunt, false) => &["{}、好きか？", "なあ、{}は好きか？"],
            (Self::Kansai, true) => &["なあ、{}ってあるん？", "{}、なんかある？"],
            (Self::Kansai, false) => &["なあ、{}って好きなん？", "{}、好きなん？"],
        }
    }

    /// The other one has to know it for a greeting, and that goes by a few words. See `is_greeting` in anone-head.
    pub(crate) fn greets(self) -> &'static [&'static str] {
        match self {
            Self::Gentle => &["やっほー、{}", "{}、こんにちは", "あそぼ"],
            Self::Lively => &["やっほー、{}！", "{}！あそぼ！", "やっほー！"],
            Self::Shy => &["…やあ、{}", "{}、こんにちは…", "…あそぼ"],
            Self::Easygoing => &["やっほー、{}", "{}、こんにちはあ", "あそぼうよお"],
            Self::Blunt => &["やあ、{}", "{}、あそぼうぜ"],
            Self::Kansai => &["やあ、{}", "{}、あそぼうや", "やっほー、{}"],
        }
    }

    /// To what one says every day, and what has only one right answer. None: it is something else.
    pub(crate) fn greets_back(self, words: &str) -> Option<&'static str> {
        let words = words.trim_end_matches(['。', '！', '!', '〜', 'ー', ' ', '　']);
        let which = ["ただいま", "おはよう", "おやすみ", "いってきます"].iter().position(|one| words.ends_with(one))?;
        Some(
            match self {
                Self::Gentle => ["おかえり", "おはよう", "おやすみ。また明日ね", "いってらっしゃい"],
                Self::Lively => ["おかえり！", "おはよう！", "おやすみ！また明日ね！", "いってらっしゃい！"],
                Self::Shy => ["…おかえり", "…おはよ", "…おやすみ", "…いってらっしゃい"],
                Self::Easygoing => ["おかえりい", "おはよお", "おやすみい。また明日ねえ", "いってらっしゃあい"],
                Self::Blunt => ["おう、おかえり", "おう、おはよう", "おやすみ。またな", "気をつけてな"],
                Self::Kansai => ["おかえり", "おはようさん", "おやすみ。また明日な", "いってらっしゃい"],
            }[which],
        )
    }

    pub(crate) fn greets_owner(self) -> &'static [&'static str] {
        match self {
            Self::Gentle => &["やっほー", "ねえねえ", "あ、いた"],
            Self::Lively => &["やっほー！", "ねえねえ！", "あ、いた！"],
            Self::Shy => &["…ねえ", "…あ、いた"],
            Self::Easygoing => &["やっほー", "ねえねえ", "あ、いたあ"],
            Self::Blunt => &["よう", "なあ", "お、いたな"],
            Self::Kansai => &["やっほー", "なあなあ", "あ、おった"],
        }
    }

    pub(crate) fn does_not_know(self) -> &'static [&'static str] {
        match self {
            Self::Gentle => &["わかんない", "うーん、わかんないや", "おぼえてないや"],
            Self::Lively => &["わかんない！", "うーん、わかんないや！", "おぼえてない！"],
            Self::Shy => &["…わかんない", "…おぼえてない"],
            Self::Easygoing => &["わかんないなあ", "うーん、わかんないやあ", "おぼえてないなあ"],
            Self::Blunt => &["わからん", "さあな", "おぼえてないな"],
            Self::Kansai => &["わからへん", "知らんなあ", "おぼえてへんわ"],
        }
    }

    pub(crate) fn leaves(self) -> &'static [&'static str] {
        match self {
            Self::Gentle => &["またね", "ばいばい", "じゃあね"],
            Self::Lively => &["またね！", "ばいばい！", "じゃあね！"],
            Self::Shy => &["…またね", "…ばいばい"],
            Self::Easygoing => &["またねえ", "ばいばあい", "じゃあねえ"],
            Self::Blunt => &["またな", "じゃあな"],
            Self::Kansai => &["ほなな", "またなあ", "ほな、また"],
        }
    }

    /// When someone asks how it is.
    pub(crate) fn is_well(self, feeling: Feeling) -> &'static str {
        use Feeling::*;
        match (self, feeling) {
            (Self::Gentle, Glad) => "うん、いい気分",
            (Self::Gentle, Fun) => "うん、たのしいよ",
            (Self::Gentle, Curious) => "うん。いろいろ気になってる",
            (Self::Gentle, Lonely) => "ちょっとさみしい",
            (Self::Gentle, Sorry) => "うーん、しょんぼり",
            (Self::Gentle, Calm) => "うん、ふつう",
            (Self::Lively, Glad) => "うん！いい気分！",
            (Self::Lively, Fun) => "うん！たのしいよ！",
            (Self::Lively, Curious) => "うん！いろいろ気になってる！",
            (Self::Lively, Lonely) => "ちょっとさみしいよ！",
            (Self::Lively, Sorry) => "ううん、しょんぼり…",
            (Self::Lively, Calm) => "うん、元気！",
            (Self::Shy, Glad) => "…いい気分",
            (Self::Shy, Fun) => "…たのしい",
            (Self::Shy, Curious) => "…いろいろ、気になる",
            (Self::Shy, Lonely) => "…ちょっと、さみしい",
            (Self::Shy, Sorry) => "…しょんぼり",
            (Self::Shy, Calm) => "…ふつう",
            (Self::Easygoing, Glad) => "うん、いい気分だよお",
            (Self::Easygoing, Fun) => "うん、たのしいなあ",
            (Self::Easygoing, Curious) => "うん、いろいろ気になるなあ",
            (Self::Easygoing, Lonely) => "ちょっとさみしいなあ",
            (Self::Easygoing, Sorry) => "うーん、しょんぼりだあ",
            (Self::Easygoing, Calm) => "うん、ふつうだよお",
            (Self::Blunt, Glad) => "ああ、いい気分だ",
            (Self::Blunt, Fun) => "ああ、たのしいぞ",
            (Self::Blunt, Curious) => "ああ。いろいろ気になるな",
            (Self::Blunt, Lonely) => "ちょっとさみしいな",
            (Self::Blunt, Sorry) => "…しょんぼりだ",
            (Self::Blunt, Calm) => "ふつうだ",
            (Self::Kansai, Glad) => "うん、ええ気分や",
            (Self::Kansai, Fun) => "うん、たのしいで",
            (Self::Kansai, Curious) => "うん、いろいろ気になるわ",
            (Self::Kansai, Lonely) => "ちょっとさみしいわ",
            (Self::Kansai, Sorry) => "うーん、しょんぼりや",
            (Self::Kansai, Calm) => "うん、ふつうや",
        }
    }

    /// The same line as the gentle one would end it. What it says stays, also when that is wrong. `known` is what does not come
    /// from the manner.
    pub(crate) fn plain(self, text: &str, known: &str) -> String {
        let (words, ends) = self.own_words();
        let mut text = text.to_string();
        for (own, plain) in words.iter().filter(|(own, _)| !known.contains(own)) {
            text = text.replace(own, plain);
        }
        let mut all = String::new();
        for part in text.split_inclusive(|c: char| !c.is_alphanumeric()) {
            let clause = part.trim_end_matches(|c: char| !c.is_alphanumeric());
            let found = ends.iter().find_map(|(own, plain)| Some((clause.strip_suffix(own)?, plain)));
            match found {
                Some((rest, plain)) => all.extend([rest, plain]),
                None => all.push_str(clause),
            }
            all.push_str(&part[clause.len()..]);
        }
        all
    }

    /// What small models make of it, and nobody says.
    pub(crate) fn slips(self) -> &'static [&'static str] {
        match self {
            Self::Kansai => &[
                "たてん",
                "だてん",
                "だってん",
                "たってん",
                "いやって",
                "いやね",
                "いやなあ",
                "らねん",
                "たでた",
                "だでた",
                "たでう",
                "だでう",
                "たで気",
                "だで気",
                "たでさ",
                "たでち",
                "たでし",
            ],
            _ => &[],
        }
    }

    /// Anywhere, and at the end of a clause. Of the latter the first one that fits counts.
    fn own_words(self) -> (Words, Words) {
        match self {
            Self::Gentle | Self::Lively | Self::Shy => (&[], &[]),
            Self::Easygoing => (
                &[("んーとね", "えっと"), ("んっとね", "えっと")],
                &[
                    ("よお", "よ"),
                    ("よぉ", "よ"),
                    ("よー", "よ"),
                    ("のお", "の"),
                    ("のぉ", "の"),
                    ("のー", "の"),
                    ("だあ", "だ"),
                    ("だぁ", "だ"),
                    ("だー", "だ"),
                    ("たあ", "た"),
                    ("たぁ", "た"),
                    ("たー", "た"),
                    ("ねえ", "ね"),
                    ("ねぇ", "ね"),
                    ("ねー", "ね"),
                ],
            ),
            Self::Blunt => (
                &[],
                &[
                    ("だとさ", "だって"),
                    ("ってさ", "って"),
                    ("ってよ", "って"),
                    ("ぞ", "よ"),
                    ("ぜ", "よ"),
                    ("だな", "だね"),
                    ("たな", "たね"),
                    ("るな", "るなあ"),
                    ("いな", "いなあ"),
                ],
            ),
            Self::Kansai => (
                &[
                    ("言うて", "言って"),
                    ("言うとった", "言ってた"),
                    ("ゆうて", "言って"),
                    ("いうて", "言って"),
                    ("やって言", "って言"),
                    ("んどった", "んでた"),
                    ("とった", "てた"),
                    ("んどる", "んでる"),
                    ("てもうた", "ちゃった"),
                    ("てもた", "ちゃった"),
                    ("でもた", "じゃった"),
                    ("へんかった", "なかった"),
                    ("んかった", "なかった"),
                    ("めっちゃ", ""),
                    ("ほんま", "ほんと"),
                ],
                &[
                    ("やねんて", "なんだって"),
                    ("ねんて", "んだって"),
                    ("てんて", "たんだって"),
                    ("でんて", "だんだって"),
                    ("やって", "だって"),
                    ("やて", "だって"),
                    ("やねん", "なんだ"),
                    ("やんな", "ね"),
                    ("やんか", "じゃない"),
                    ("んねん", "んだ"),
                    ("ねん", "んだ"),
                    ("てん", "たんだ"),
                    ("でん", "だんだ"),
                    ("やで", "だよ"),
                    ("たで", "たよ"),
                    ("だで", "だよ"),
                    ("るで", "るよ"),
                    ("しいで", "しいよ"),
                    ("やわあ", "だよ"),
                    ("やわ", "だよ"),
                    ("わあ", ""),
                    ("わ", ""),
                    ("やなあ", "だね"),
                    ("やな", "だね"),
                    ("やね", "だね"),
                    ("たなあ", "たね"),
                    ("だなあ", "だね"),
                    ("たな", "たね"),
                    ("だな", "だね"),
                    ("がな", "がね"),
                    ("でな", "でね"),
                    ("るな", "るなあ"),
                    ("いな", "いなあ"),
                    ("そうや", "そうだ"),
                    ("んや", "んだ"),
                    ("りや", "りだ"),
                    ("きや", "きだ"),
                ],
            ),
        }
    }
}

type Words = &'static [(&'static str, &'static str)];
