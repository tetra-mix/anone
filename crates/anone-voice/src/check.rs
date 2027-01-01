//! Whether a line says what it was to say, and nothing else. It knows no grammar, only what small models get wrong again and again.
//! When in doubt the line is no good, because a set phrase is always there.

use crate::tone::Manner;
use anone_mind::{Feeling, adds_nothing, is_sensitive};

/// The screen shows no more than that in one go.
pub const MOST: usize = 40;

/// What is wrong with a line.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Fault {
    Empty,
    TooLong,
    NotJapanese,
    /// It names something, or a time, that nobody has told it of.
    Adds,
    /// What it was to say is not in there.
    Drops,
    /// It is not clear any more who has done that, or it was someone else.
    WrongOne,
    /// It feels the other way, or says that it was not so.
    OtherWay,
    /// A question that should be none, or the other way round.
    Asks,
    /// It tells someone what to do.
    Orders,
    Repeats,
    Sensitive,
    /// It breaks off, or nobody would put it like that.
    Broken,
    /// As to a customer.
    Stiff,
}

/// What a line has to be like.
pub struct Wanted<'a> {
    /// All that it may name.
    pub known: Vec<&'a str>,
    /// What it has to say, if it is anything in particular.
    pub fact: Option<&'a str>,
    /// The one that has done that, if it is not the mascot itself.
    pub subject: Option<&'a str>,
    /// The listener is the subject, so that the name can be left out.
    pub to_subject: bool,
    pub feeling: Feeling,
    /// None: either way is fine.
    pub asks: Option<bool>,
    /// In characters.
    pub most: usize,
    /// It may speak of itself.
    pub as_itself: bool,
    /// Its endings are as good as the plain ones.
    pub manner: Manner,
    pub last: &'a [String],
}

const SELF: &[&str] =
    &["ぼく", "僕", "わたし", "私", "おれ", "俺", "あたし", "自分", "ボク", "ワタシ", "オレ", "アタシ"];
const TIMES: &[&str] = &[
    "昨日",
    "今日",
    "明日",
    "今朝",
    "今夜",
    "毎日",
    "最近",
    "今度",
    "さっき",
    "いつも",
    "きのう",
    "きょう",
    "あした",
    "まいにち",
    "また",
    "ずっと",
    "何回",
    "前に",
    "この前",
    "このまえ",
];
const HAPPY: &[&str] =
    &["たのし", "楽し", "うれし", "嬉し", "よかった", "良かった", "最高", "しあわせ", "幸せ", "わくわく", "ワクワク"];
const UNHAPPY: &[&str] = &[
    "かなし",
    "悲し",
    "さみし",
    "さびし",
    "寂し",
    "つまら",
    "くやし",
    "悔し",
    "ざんねん",
    "残念",
    "しょんぼり",
    "つらい",
    "つらかった",
    "こわ",
    "怖",
    "きらい",
    "嫌",
    "いやだ",
    "ごめん",
];
const NOT: &[&str] = &["ない", "なかった", "なくて", "ません", "なかっ"];
/// Single characters that only help to say something.
const PLAIN_KANJI: &str = "見聞言思行来知何気今時人事方私僕話好楽嬉寂悲会一二出入持使作遊";
/// What one says about the words of someone else, without making anything up.
const KIND: &[&str] = &[
    "残念",
    "大変",
    "大丈夫",
    "素敵",
    "最高",
    "心配",
    "応援",
    "仲良",
    "不思議",
    "面白",
    "楽",
    "嬉",
    "寂",
    "悲",
    "怖",
    "驚",
    "痛",
    "眠",
    "寝",
    "休",
    "疲",
    "食",
    "飲",
    "探",
    "頑張",
    "強",
    "早",
    "少",
    "音",
    "良",
    "可愛",
    "上手",
    "一緒",
    "次",
];

/// What the examples are about. Small models nod along to these instead of to what was said.
const FROM_EXAMPLES: &[&str] = &["かけっこ", "じょうず", "寝る", "くつ", "まっくら", "おやつ", "コップ"];

pub fn fault(text: &str, wanted: &Wanted) -> Option<Fault> {
    let known: String = wanted.known.join("\n");
    let (said, text) = (text, wanted.manner.plain(text, &known));
    let text = text.as_str();
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word) && !known.contains(word));
    if !text.chars().any(char::is_alphanumeric) {
        return Some(Fault::Empty);
    }
    if said.chars().count() > wanted.most {
        return Some(Fault::TooLong);
    }
    if !said.chars().all(|c| is_japanese(c) || known.contains(c)) {
        return Some(Fault::NotJapanese);
    }
    if is_sensitive(said) {
        return Some(Fault::Sensitive);
    }
    // A fact has all that it needs, and any other character in there is a slip.
    let plain = if wanted.fact.is_some() { "楽嬉寂悲" } else { PLAIN_KANJI };
    let new_kanji = |c: char| is_kanji(c) && !known.contains(c) && !plain.contains(c);
    let rest = match wanted.fact {
        Some(_) => text.to_string(),
        None => KIND.iter().chain(&["また", "ずっと"]).fold(text.to_string(), |text, word| text.replace(word, "、")),
    };
    let times = TIMES.iter().any(|time| rest.contains(time) && !known.contains(time));
    if !adds_nothing(&rest, &wanted.known) || times || rest.chars().any(new_kanji) {
        return Some(Fault::Adds);
    }
    let end = end(text);
    let asks = text.contains(['？', '?']) || ends_with(end, &["かな", "ですか", "ますか", "のか"]);
    if wanted.asks.is_some_and(|wants| wants != asks) {
        return Some(Fault::Asks);
    }
    let order = &["なさい", "ください", "下さい", "ちょうだい", "しろ", "てね", "でね", "てよ", "って", "て", "ようよ"];
    // Who tells what someone has said may well end with って.
    let is_told = wanted.fact.is_some_and(|fact| fact.contains("って言ってた")) && end.ends_with("って");
    if !asks && !is_told && ends_with(end, order) {
        return Some(Fault::Orders);
    }
    let breaks_off = || ends_with(end.trim_end_matches(['ね', 'え']), &["は", "が", "を", "に", "で", "けど", "から"]);
    let slips = ["たり", "だり", "てて", "でて", "をを", "がが", "のの", "にに", "ただよ", "ただね"];
    let is_slip = |word: &&str| said.contains(word) && !known.contains(word);
    if (!asks && breaks_off()) || has(&slips) || wanted.manner.slips().iter().any(is_slip) {
        return Some(Fault::Broken);
    }
    if has(&["です", "ます", "ました", "ません", "ましょう"]) {
        return Some(Fault::Stiff);
    }
    if !wanted.as_itself && has(SELF) {
        return Some(Fault::WrongOne);
    }
    // To nod along is no time for its own stories.
    if wanted.fact.is_none() && ends_with(end, &["たよ", "だよ", "たの", "たんだ"]) && !asks {
        return Some(Fault::WrongOne);
    }
    if wanted.fact.is_none() && has(FROM_EXAMPLES) {
        return Some(Fault::Adds);
    }
    // They run out of things to say, and go on.
    let goes_on =
        |(i, one): (usize, &str)| one.chars().count() == 1 || sentences(text).take(i).any(|before| before == one);
    if wanted.fact.is_none() && sentences(text).enumerate().skip(1).any(goes_on) {
        return Some(Fault::Broken);
    }
    if let Some(fault) = wanted.fact.and_then(|fact| about(text, fact, wanted)) {
        return Some(fault);
    }
    let wrong_way = match wanted.feeling {
        Feeling::Glad | Feeling::Fun => has(UNHAPPY),
        Feeling::Lonely | Feeling::Sorry => has(HAPPY),
        // That is also what it gets when nobody can tell what the words are about.
        // Then it does not say that this was good, either.
        Feeling::Curious if wanted.fact.is_some() => has(UNHAPPY),
        Feeling::Curious => has(&["よかった", "良かった", "やるな"]),
        // It did not mean anything to it, so it does not say that it did.
        Feeling::Calm => has(HAPPY) || has(UNHAPPY),
    };
    if wrong_way {
        return Some(Fault::OtherWay);
    }
    wanted.last.iter().any(|last| alike(text, &wanted.manner.plain(last, &known)) > 0.8).then_some(Fault::Repeats)
}

/// What only matters when there is something particular to say.
fn about(text: &str, fact: &str, wanted: &Wanted) -> Option<Fault> {
    if let Some(subject) = wanted.subject {
        let is_clear = if wanted.to_subject {
            // Otherwise it sounds as if it had done that itself.
            text.contains(subject) || sentences(text).any(|one| ends_with(one, &["ね", "ねえ", "ねぇ"]))
        } else {
            text.contains(subject)
        };
        if !is_clear {
            return Some(Fault::WrongOne);
        }
    }
    if swaps(text, fact) {
        return Some(Fault::WrongOne);
    }
    // To be stroked is not to stroke.
    let gets = |text: &str| ["てもら", "でもら", "てくれ", "でくれ"].iter().any(|word| text.contains(word));
    if gets(text) != gets(fact) {
        return Some(Fault::WrongOne);
    }
    let denies = |text: &str| NOT.iter().any(|not| text.contains(not));
    if denies(text) != denies(fact) {
        return Some(Fault::OtherWay);
    }
    if !is_as_long_ago(text, fact) {
        return Some(Fault::OtherWay);
    }
    if new_bits(text, fact) >= 3 {
        return Some(Fault::Adds);
    }
    // How it felt may be left out.
    let rest = sentences(fact).next().unwrap_or(fact);
    // That someone has said so can be one って at the end.
    let heard = rest.split_once("って言ってた").filter(|_| ends_with(end(text), &["って"]));
    let rest = heard.map_or(rest, |(rest, _)| rest);
    let is_there = |name: &String| text.contains(name.as_str());
    (!content(rest).iter().all(is_there) || covered(rest, text) < 0.5).then_some(Fault::Drops)
}

/// What is over stays over, and what someone has said stays what they have said.
fn is_as_long_ago(text: &str, fact: &str) -> bool {
    let fact = spoken(fact);
    let Some(did) = sentences(&fact).next().map(|one| one.trim_end_matches(['よ', 'ね'])) else { return true };
    // たのしかった says nothing about when, and 来なかった does.
    let text = spoken(text).replace("なかった", "ないた").replace("かった", "");
    if did.ends_with("って言ってた") {
        return text.replace("言って", "").contains("って");
    }
    if did.ends_with("んだ") {
        // 遊んだ is over, and 遊ぶんだ is not.
        let from = did.char_indices().rev().nth(2).map_or(0, |(at, _)| at);
        return text.contains(&did[from..]);
    }
    !did.ends_with('た') || text.contains('た')
}

/// What one puts around anything.
const AROUND: &[&str] = &[
    "ねえねえ",
    "ねえ",
    "あのね",
    "えっと",
    "う〜ん",
    "うーん",
    "うう",
    "ええ",
    "てしまった",
    "ちゃった",
    "だって",
    "って",
    "なんだ",
    "んだ",
    "だよ",
    "よね",
    "なあ",
    "なぁ",
    "お昼寝",
];

/// How many pairs of letters in there come from nowhere. Small models like to add that something was cute.
fn new_bits(text: &str, fact: &str) -> usize {
    let plain = |text: &str| spoken(text).replace("かった", "い");
    let known = pairs(&plain(fact));
    let mut text = plain(text);
    for word in AROUND {
        text = text.replace(word, "、");
    }
    let parts = text.split(|c: char| !c.is_alphanumeric());
    parts.flat_map(pairs).filter(|pair| !known.contains(pair)).count()
}

fn sentences(text: &str) -> impl Iterator<Item = &str> {
    text.split(['。', '！', '!', '？', '?', '…']).filter(|one| !one.is_empty())
}

/// How much of `fact` is still in `text`, from 0 to 1, however it is put.
pub fn covered(fact: &str, text: &str) -> f32 {
    let (fact, text) = (pairs(fact), pairs(text));
    fact.iter().filter(|pair| text.contains(pair)).count() as f32 / fact.len().max(1) as f32
}

/// From 0 to 1.
pub fn alike(a: &str, b: &str) -> f32 {
    let (a, b) = (pairs(a), pairs(b));
    let both = a.iter().filter(|pair| b.contains(pair)).count() as f32;
    if a.is_empty() && b.is_empty() { 1.0 } else { both / (a.len() + b.len()) as f32 * 2.0 }
}

fn pairs(text: &str) -> Vec<[char; 2]> {
    let text = spoken(text);
    let chars: Vec<char> = text.chars().filter(|c| c.is_alphanumeric()).collect();
    let mut pairs: Vec<_> = chars.windows(2).map(|two| [two[0], two[1]]).collect();
    pairs.sort_unstable();
    pairs.dedup();
    pairs
}

/// As one says it, and not as one writes it.
pub fn spoken(text: &str) -> String {
    let mut text = text.to_string();
    for (written, said) in
        [("ている", "てる"), ("ていた", "てた"), ("でいる", "でる"), ("でいた", "でた"), ("と言って", "って言って")]
    {
        text = text.replace(written, said);
    }
    text
}

/// The names and things in a fact: all that is not in hiragana, but for what only helps to say something.
fn content(fact: &str) -> Vec<String> {
    let mut all: Vec<(u8, String)> = Vec::new();
    let mut last = 0;
    for c in fact.chars() {
        let kind = match c {
            _ if is_kanji(c) => 1,
            'ァ'..='ヺ' | 'ー' => 2,
            _ if c.is_alphanumeric() && !('ぁ'..='ゟ').contains(&c) => 3,
            _ => 0,
        };
        if kind != 0 && kind == last {
            all.last_mut().expect("it has begun").1.push(c);
        } else if kind != 0 {
            all.push((kind, c.into()));
        }
        last = kind;
    }
    all.into_iter().map(|(_, name)| name).filter(|name| !["言", "思", "事", "時", "方"].contains(&&**name)).collect()
}

/// Whether someone or something that did it has become what it was done with, or the other way round.
fn swaps(text: &str, fact: &str) -> bool {
    content(fact).iter().any(|name| {
        let roles = |text: &str| -> Vec<bool> {
            text.match_indices(name.as_str()).filter_map(|(at, _)| role(&text[at + name.len()..])).collect()
        };
        let (was, is) = (roles(fact), roles(text));
        !was.is_empty() && is.iter().any(|role| !was.contains(role))
    })
}

/// True for the one who does it, false for the rest, None where it does not say.
fn role(after: &str) -> Option<bool> {
    let after = after.trim_start_matches(['ち', 'ゃ', 'く', 'ん', 'さ', '君']);
    let mut chars = after.chars();
    match (chars.next()?, chars.next()) {
        ('が' | 'は' | 'も', _) => Some(true),
        ('と', Some('か')) => None,
        ('を' | 'と' | 'に', _) => Some(false),
        _ => None,
    }
}

fn end(text: &str) -> &str {
    text.trim_end_matches(|c: char| !c.is_alphanumeric() || c == 'ー')
}

fn ends_with(end: &str, endings: &[&str]) -> bool {
    endings.iter().any(|ending| end.ends_with(ending))
}

pub(crate) fn is_kanji(c: char) -> bool {
    ('一'..='鿿').contains(&c) || c == '々'
}

/// The characters that a line can be made of, for llama.cpp. `known` may have others, and then these are fine, too.
pub fn letters(known: &[&str], most: usize) -> String {
    let mut others: Vec<char> = known.iter().flat_map(|known| known.chars()).collect();
    others.retain(|c| c.is_alphanumeric() && !is_japanese(*c));
    others.sort_unstable();
    others.dedup();
    let others: String = others.into_iter().collect();
    format!("root ::= \" \"? [ぁ-ゖァ-ヺー一-鿿々、。！？…〜{others}]{{1,{}}} \"\\n\"+", most + 1)
}

pub(crate) fn is_japanese(c: char) -> bool {
    is_kanji(c) || ('ぁ'..='ゟ').contains(&c) || ('ァ'..='ヿ').contains(&c) || "、。！？!?…〜～ 　".contains(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tells<'a>(fact: &'a str, subject: Option<&'a str>, feeling: Feeling) -> Wanted<'a> {
        Wanted {
            known: vec![fact, "ポポ"],
            fact: Some(fact),
            subject,
            to_subject: false,
            feeling,
            asks: Some(false),
            most: MOST,
            as_itself: subject.is_none(),
            manner: Manner::Gentle,
            last: &[],
        }
    }

    #[test]
    fn what_small_models_get_wrong_is_found() {
        let picture = || tells("レンが青い絵を描いてたよ。気になる", Some("レン"), Feeling::Curious);
        for right in ["ねえねえ、レンがね、青い絵を描いてたんだよ", "レン、青い絵、描いてたよ。気になるなあ"]
        {
            assert_eq!(fault(right, &picture()), None, "{right}");
        }
        for (wrong, why) in [
            ("", Fault::Empty),
            ("…！", Fault::Empty),
            (
                "レンが青い絵を描いてたんだけど、それがとってもとってもきれいで、もっともっと見てたいなあ",
                Fault::TooLong,
            ),
            ("レンが青い絵をpaintしてた", Fault::NotJapanese),
            ("レンが青い絵を描いてた😊", Fault::NotJapanese),
            ("レンが青い絵を描いてた、그림", Fault::NotJapanese),
            ("レンが青い海の絵を描いてたよ", Fault::Adds),
            ("昨日、レンが青い絵を描いてたよ", Fault::Adds),
            ("レンとモコが青い絵を描いてたよ", Fault::Adds),
            ("レンが絵を描いてたよ", Fault::Drops),
            ("青い絵を描いてたよ", Fault::WrongOne),
            ("ぼく、レンと青い絵を描いてたよ", Fault::WrongOne),
            ("レンと青い絵を描いてたよ", Fault::WrongOne),
            ("レンは青い絵を描いてなかったよ", Fault::OtherWay),
            ("レンが青い絵を描いてた、かなしい", Fault::Adds),
            ("レンが青い絵を描いてて", Fault::Orders),
            ("レンが青い絵を描いたり、気になる", Fault::Broken),
            ("レンが青い絵を描いて行ってたよ", Fault::Adds),
            ("レンが青い絵をを描いてたよ", Fault::Broken),
            ("レンが青い絵を描いてたの？", Fault::Asks),
            ("レンが描いてた青い絵、見てね", Fault::Adds),
            ("レンが青い絵を描くんだよ", Fault::OtherWay),
            ("レンが青い絵を描いてたよ。かわいいなあ", Fault::Adds),
            ("レンが青い絵を描いてたのはねえ", Fault::Broken),
            ("レンが青い絵を描いてました", Fault::Stiff),
        ] {
            assert_eq!(fault(wrong, &picture()), Some(why), "{wrong}");
        }
    }

    #[test]
    fn what_it_did_itself_stays_so() {
        let ball = || tells("ポポとボールで遊んだよ。たのしい", None, Feeling::Fun);
        assert_eq!(fault("ポポとボールで遊んだんだ。たのしかった！", &ball()), None);
        assert_eq!(fault("ポポがボールで遊んだよ", &ball()), Some(Fault::WrongOne));
        assert_eq!(fault("ポポとボールで遊ぶんだ", &ball()), Some(Fault::OtherWay));
        assert_eq!(fault("ポポとボールで遊んだの。たのしかったなあ", &ball()), None);
        let alone = tells("ずっとだれも来なかったよ。さみしい", None, Feeling::Lonely);
        assert_eq!(fault("ずっとだれも来なかったの。さみしいなあ", &alone), None);
        assert_eq!(fault("ずっとだれも来ないの。さみしいなあ", &alone), Some(Fault::OtherWay));
        let quarrel = tells("ポポとけんかしたよ。しょんぼり", None, Feeling::Sorry);
        assert_eq!(fault("ポポとけんかしたよ。たのしかった", &quarrel), Some(Fault::Adds));
    }

    #[test]
    fn the_person_is_not_told_of_themselves_as_if_it_were_the_mascot() {
        let mut wanted = tells("青い絵を描いてたね。気になる", Some("レン"), Feeling::Curious);
        wanted.to_subject = true;
        assert_eq!(fault("青い絵、描いてたね", &wanted), None);
        assert_eq!(fault("青い絵、描いてたね。気になる", &wanted), None);
        assert_eq!(fault("青い絵を描いてたよ", &wanted), Some(Fault::WrongOne));
    }

    #[test]
    fn it_feels_about_their_words_as_it_should() {
        let mut wanted = tells("コップを割っちゃった", None, Feeling::Sorry);
        (wanted.fact, wanted.asks) = (None, None);
        assert_eq!(fault("そっか、ざんねんだね", &wanted), None);
        assert_eq!(fault("わあ、たのしそう", &wanted), Some(Fault::OtherWay));
        assert_eq!(fault("コップを割ってね", &wanted), Some(Fault::Orders));
        assert_eq!(fault("コップ、割ったよ", &wanted), Some(Fault::WrongOne));
        for kind in ["えっ、割っちゃったの？残念だね", "びっくりしたね。大丈夫？", "驚いたね。痛くなかった？"]
        {
            assert_eq!(fault(kind, &wanted), None, "{kind}");
        }
        assert_eq!(fault("花瓶も割っちゃったの？", &wanted), Some(Fault::Adds));
        // Nobody could tell what the words were about, and then it may still be sorry.
        wanted.feeling = Feeling::Curious;
        assert_eq!(fault("そっか、ざんねんだね", &wanted), None);
    }

    #[test]
    fn every_manner_has_its_own_endings_and_the_same_facts() {
        let picture = |manner| Wanted {
            manner,
            ..tells("レンが青い絵を描いてたよ。気になる", Some("レン"), Feeling::Curious)
        };
        for (manner, right, wrong) in [
            (
                Manner::Easygoing,
                ["レンがねえ、青い絵を描いてたんだあ。気になるなあ", "レンが青い絵を描いてたよお"],
                [("レンが青い絵を描くよお", Fault::OtherWay), ("レンが青い海の絵を描いてたんだあ", Fault::Adds)],
            ),
            (
                Manner::Blunt,
                ["レンが青い絵を描いてたぞ。気になるな", "レン、青い絵を描いてたな"],
                [("レンが青い絵を描いてなかったぞ", Fault::OtherWay), ("青い絵を描いてたぞ", Fault::WrongOne)],
            ),
            (
                Manner::Kansai,
                ["レンがな、青い絵を描いてたで。気になるわあ", "レンが青い絵を描いとったんやで"],
                [
                    ("レンが青い絵を描いてへんかったで", Fault::OtherWay),
                    ("レンが青い絵を描いてたってん", Fault::Broken),
                ],
            ),
        ] {
            for line in right {
                assert_eq!(fault(line, &picture(manner)), None, "{line}");
            }
            for (line, why) in wrong {
                assert_eq!(fault(line, &picture(manner)), Some(why), "{line}");
            }
        }
        let said = "ポポが、青が好きって言ってたよ";
        let likes = |manner| Wanted { manner, ..tells(said, Some("ポポ"), Feeling::Calm) };
        assert_eq!(fault("ポポがな、青が好きやって言うてたで", &likes(Manner::Kansai)), None);
        assert_eq!(fault("ポポ、青が好きだってさ", &likes(Manner::Blunt)), None);
        assert_eq!(fault("ポポ、青が好きだって", &likes(Manner::Shy)), None);
        assert_eq!(fault("ポポが青を好きにさせて", &likes(Manner::Blunt)), Some(Fault::Orders));
    }

    #[test]
    fn to_be_stroked_is_not_to_stroke() {
        let stroked = tells("ポポに帽子をほめてもらったよ", None, Feeling::Calm);
        assert_eq!(fault("ポポに帽子をほめてもらったの", &stroked), None);
        assert_eq!(fault("ポポの帽子をほめたの", &stroked), Some(Fault::WrongOne));
    }

    #[test]
    fn it_does_not_say_the_same_again() {
        let last = ["レンが青い絵を描いてたよ".to_string()];
        let mut wanted = tells("レンが青い絵を描いていた", Some("レン"), Feeling::Calm);
        wanted.last = &last;
        assert_eq!(fault("レンが青い絵を描いてたよ！", &wanted), Some(Fault::Repeats));
    }
}
