//! What it says to its own person at home. A model that is good enough, see [`crate::Offer::replies`], finds not only the words, but
//! also what to say. What is to be said of its friends is still found by the rules, because any model makes up more of that.
//! Nothing in here ever leaves this PC or gets remembered.

use crate::{
    check::{MOST, is_japanese, is_kanji},
    samples::replies,
    say::{Say, Scene, Ways, asks_how_it_is, clean, say, set_phrase},
    tone::Manner,
};
use anone_mind::{
    Atom, Feeling, Who,
    model::{Limits, Model, ModelError, Prompt, Stop},
};
use std::time::{Duration, Instant};

/// What they have talked about just before.
#[derive(Clone, Debug, Default)]
pub struct Before {
    /// Empty if it has begun to talk by itself.
    pub words: String,
    pub answer: String,
}

/// What a reply goes by.
pub struct Grounds<'a> {
    /// The model may find what to say. Otherwise it only puts something else in other words.
    pub may_find: bool,
    /// What it is called itself.
    pub own: &'a str,
    pub words: &'a str,
    /// What has come to its mind, the best first.
    pub knows: &'a [Atom],
    pub feeling: Feeling,
    /// The latest at the end.
    pub before: &'a [Before],
    /// What its friends and their people are called.
    pub names: &'a [String],
}

const TRIES: u32 = 3;
/// For all tries together. A person who sees it think waits a little longer than another mascot.
const WITHIN: Duration = Duration::from_secs(10);
/// To start and to read the examples takes several seconds, and more on a slow PC.
const READS_WITHIN: Duration = Duration::from_secs(30);
/// More would not fit in with the examples, and small models lose track anyway.
const MOST_BEFORE: usize = 3;

/// What it says to its own person at home. It does not leave this PC and is nothing to remember, so there is no way to send it.
pub struct Answer {
    pub text: String,
    pub is_set: bool,
    /// What the model has said instead, and was no good. To look at, and never to be shown.
    pub refused: Vec<String>,
}

/// Lets a model that finds replies read the examples ahead. Best as soon as the person begins to write.
pub fn listen(manner: Manner, model: &mut dyn Model, stop: &Stop) {
    let limits = Limits { tokens: 1, within: READS_WITHIN, grammar: None, seed: 0, temperature: 0.0 };
    // If that fails, it only takes longer later.
    let _ = model.complete(&Prompt::new(replies(manner)).open("相手"), &limits, stop);
}

pub fn reply(heard: &Grounds, scene: &Scene, model: &mut dyn Model, stop: &Stop) -> Answer {
    let set = |text: String| Answer { text, is_set: true, refused: vec![] };
    if let Some(words) = needs_care(heard.words) {
        return set(words.into());
    }
    let asks = asks(heard.words);
    let is_named = heard.names.iter().any(|name| !name.is_empty() && heard.words.contains(name.as_str()));
    let is_stranger = !is_named && is_about_someone(heard.words, heard.own);
    if asks && !is_named && !is_stranger && asks_how_it_is(heard.words) {
        return set(scene.manner.is_well(heard.feeling).into());
    }
    let known = heard.knows.first().filter(|atom| asks && !(is_stranger && atom.who() == Who::Myself));
    // What someone else did or likes has to stay as it is.
    let is_strict = is_named || known.is_some_and(|atom| atom.who() != Who::Myself);
    let what = |known| match known {
        Some(atom) => Say::Tell(atom),
        None if asks => Say::DontKnow,
        None => Say::React { words: heard.words, feeling: heard.feeling },
    };
    let has_to_know = asks && (is_strict || (known.is_none() && (is_stranger || asks_for_facts(heard.words))));
    if has_to_know || !heard.may_find {
        let line = say(&what(known), scene, model, &Ways::default(), stop);
        let refused = line.refused.into_iter().map(|(_, text)| text).collect();
        return Answer { text: line.text, is_set: line.is_set, refused };
    }

    let before = &heard.before[heard.before.len().saturating_sub(MOST_BEFORE)..];
    let mut prompt = Prompt::new(replies(scene.manner));
    for one in before {
        if !one.words.is_empty() {
            prompt = prompt.said("相手", &one.words);
        }
        prompt = prompt.said("返事", &one.answer);
    }
    if let Some(atom) = known {
        prompt = prompt.said("おぼえていること", atom.text());
    }
    let prompt = prompt.said("相手", heard.words).open("返事");

    let until = Instant::now() + WITHIN;
    let mut refused = vec![];
    for i in 0..TRIES {
        let within = until.saturating_duration_since(Instant::now());
        if within.is_zero() {
            break;
        }
        let seed = scene.seed.wrapping_mul(31).wrapping_add(i);
        let limits = Limits { tokens: MOST, within, grammar: Some(LETTERS.into()), seed, temperature: 0.6 };
        let text = match model.complete(&prompt, &limits, stop) {
            Ok(text) => whole(&clean(&text)),
            Err(ModelError::Missing | ModelError::Late | ModelError::Stopped | ModelError::Failed) => break,
        };
        if is_fine(&text, heard, known, before, scene) {
            return Answer { text, is_set: false, refused };
        }
        refused.push(text);
    }
    if let Some(text) = scene.manner.greets_back(heard.words) {
        return Answer { text: text.into(), is_set: true, refused };
    }
    Answer { text: set_phrase(&what(known), scene), is_set: true, refused }
}

/// Only what Japanese is written with. Some of these models fall into English otherwise.
const LETTERS: &str = "root ::= \" \"? [ぁ-ゖァ-ヺー一-鿿々、。！？…〜0-9]{1,45} \"\\n\"+";

/// Some things are too heavy for a small model to find words for. These are the same in every manner.
fn needs_care(words: &str) -> Option<&'static str> {
    let has = |all: &[&str]| all.iter().any(|one| words.contains(one));
    if has(&["死にたい", "しにたい", "死のう", "消えたい", "きえたい", "自殺", "生きていたくない", "生きてたくない"])
    {
        return Some("話してくれてありがとう。ひとりでいないで、信じられる人か、いのちの電話に話してね");
    }
    has(&["全部いや", "全部嫌", "全部イヤ", "なにもかもいや", "何もかも嫌", "もう限界", "もうむり", "もう無理"])
        .then_some("そっか…。話したくなったら、ここで聞くよ")
}

fn asks(words: &str) -> bool {
    words.trim_end_matches(['。', '！', '!', ' ', '　', '…']).ends_with(['？', '?'])
        || words.contains("教えて")
        || words.contains("おしえて")
        || ["なに", "何", "だれ", "誰", "いつ", "どこ", "なんで"]
            .iter()
            .any(|ask| words.contains(ask) && words.ends_with(['の', 'ん', 'か', 'は']))
}

/// It has no way to know these unless they have come to its mind, and a model would say something all the same.
fn asks_for_facts(words: &str) -> bool {
    ["天気", "何時", "なんじ", "何曜日", "何日", "ニュース", "覚えて", "おぼえて", "話したこと", "教えて", "おしえて"]
        .iter()
        .any(|ask| words.contains(ask))
}

/// Whether it is about how somebody is or what they do. Only the names of the friends are known here, and there are more people than those.
fn is_about_someone(words: &str, own: &str) -> bool {
    ["さん", "ちゃん", "くん", "君", "先生", "先輩"].iter().any(|title| {
        words.match_indices(title).any(|(at, title)| {
            let (name, rest) = (&words[..at], &words[at + title.len()..]);
            !["皆", "みな", "みんな"].iter().any(|all| name.ends_with(all))
                && (own.is_empty() || !name.ends_with(own))
                && ["は", "って", "、", "元気", "げんき", "の好き"].iter().any(|mark| rest.starts_with(mark))
        })
    })
}

/// As many whole sentences as there is room for.
fn whole(text: &str) -> String {
    let text = text.replace("おはようございます", "おはよう").replace("おやすみなさい", "おやすみ");
    if text.chars().count() <= MOST {
        return text;
    }
    let short: String = text.chars().take(MOST).collect();
    let end = short.char_indices().rfind(|(_, c)| "。！？…".contains(*c));
    end.map_or(String::new(), |(at, c)| clean(&short[..at + c.len_utf8()]))
}

const TIMES: &[&str] = &["昨日", "きのう", "この前", "このまえ", "最近", "さっき", "今朝", "先週", "昔"];
const STIFF: &[&str] = &["です", "ます", "ました", "ません", "ましょう", "ください", "わよ", "わね"];
/// It calls itself ぼく, and is neither a tool nor the one who brings tea.
const NOT_IT: &[&str] =
    &["私", "わたし", "俺", "機械", "ロボット", "人工", "てあげる", "であげる", "お兄ちゃん", "お姉ちゃん"];
const BROKEN: &[&str] = &[
    "をを",
    "にを",
    "でを",
    "がを",
    "のを、",
    "がが",
    "、が",
    "。が",
    "、を",
    "。を",
    "るだよ",
    "ただよ",
    "だだよ",
    "たいだよ",
    "ないだよ",
    "るやで",
    "すやで",
    "んだった",
    "るだね",
    "るだな",
];

/// Far less than what a fact has to pass: nobody minds an odd answer as much as one that says what is not so.
fn is_fine(text: &str, heard: &Grounds, known: Option<&Atom>, before: &[Before], scene: &Scene) -> bool {
    let mut given = format!("{}\n{}\n{}", heard.words, scene.to, known.map_or("", Atom::text));
    for one in before {
        given += &format!("\n{}\n{}", one.words, one.answer);
    }
    let adds = |all: &[&str]| all.iter().any(|one| text.contains(one) && !given.contains(one));
    let is_said = text.chars().any(|c| is_japanese(c) && c.is_alphanumeric());
    let is_new = before.iter().all(|one| one.answer != text) && text != heard.words;
    // Whoever is not there should not be talked about out of nowhere.
    let names = heard.names.iter().any(|name| {
        name.chars().count() > 1 && name != scene.to && text.contains(name.as_str()) && !given.contains(name.as_str())
    });
    let manner_slips = scene.manner.slips().iter().any(|slip| text.contains(slip));
    let polite = adds(STIFF);
    // Who greets wants to be greeted, before anything else.
    let greets =
        [("ただいま", "おかえり"), ("おはよう", "おは"), ("おやすみ", "おやすみ"), ("いってきます", "いってらっしゃ")];
    let leaves_out = scene.manner.greets_back(heard.words).is_some()
        && greets.iter().any(|(one, back)| heard.words.contains(one) && !text.contains(back));
    let breaks_off = text.ends_with(['、', 'を', 'が', 'は']) || text.starts_with(['、', 'を', 'が']);
    if !is_said
        || !is_new
        || names
        || manner_slips
        || polite
        || leaves_out
        || breaks_off
        || adds(NOT_IT)
        || adds(BROKEN)
        || adds(TIMES)
    {
        return false;
    }
    match known {
        Some(atom) => keeps_to(text, atom, heard.words),
        // It was asked nothing, so it has nothing to tell of itself either.
        None => asks(heard.words) || !tells_a_story(text),
    }
}

/// Whether it says what it remembers, and adds nothing but what it thinks of it.
fn keeps_to(text: &str, atom: &Atom, words: &str) -> bool {
    let given = format!("{}{words}", atom.text());
    let plain = "見聞言思気今時好楽嬉食寝遊一緒大行来色落着広静甘";
    let is_told = |one: &str| {
        one.ends_with(['？']) || one.chars().all(|c| !is_kanji(c) || given.contains(c) || plain.contains(c))
    };
    let doubts = ["知らな", "わからな", "わかんな", "おぼえてな", "覚えてな"].iter().any(|no| text.contains(no));
    let katakana = text.split(|c: char| !('ァ'..='ヿ').contains(&c)).filter(|one| one.chars().count() > 1);
    !doubts
        && text.split_inclusive(['。', '！', '？', '…']).all(is_told)
        && katakana.into_iter().all(|one| given.contains(one))
}

fn tells_a_story(text: &str) -> bool {
    let end = text.trim_end_matches(['。', '！', '…', '〜']);
    let did =
        ["ったんだ", "ってたんだ", "てたんだ", "食べたよ", "行ったよ", "見たよ", "してたよ", "ってたよ", "遊んだよ"];
    did.iter().any(|did| end.ends_with(did))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard<'a>(words: &'a str, before: &'a [Before], names: &'a [String]) -> Grounds<'a> {
        Grounds { may_find: true, own: "ソラ", words, knows: &[], feeling: Feeling::Curious, before, names }
    }

    #[test]
    fn nobody_makes_up_how_somebody_is() {
        for words in [
            "ハルさんは元気？",
            "お母さん、いまなにしてる？",
            "ミオちゃん元気？",
            "ミオさんの好きな色は？",
            "先生ってどんな人？",
        ] {
            assert!(asks(words) && is_about_someone(words, "ソラ"), "{words}");
        }
        for words in
            ["たくさん食べていい？", "先輩に謝ったほうがいいかな", "皆さんは元気？", "元気？", "ソラくんは元気？"]
        {
            assert!(!is_about_someone(words, "ソラ"), "{words}");
        }
    }

    #[test]
    fn what_is_wrong_with_a_reply_is_found() {
        let names = ["ポポ".to_string(), "ハル".to_string()];
        let scene = Scene { to: "レン", is_owner: true, manner: Manner::Gentle, last: &[], seed: 0 };
        let fine = |text| is_fine(text, &heard("カレーにしようかな", &[], &names), None, &[], &scene);
        for right in ["いいね、カレー。何入れる？", "カレーいいね。ぼくも食べたいな", "どうしたの？ゆっくりしよう"]
        {
            assert!(fine(right), "{right}");
        }
        for wrong in [
            "",
            "…！",
            "カレーにしようかな",
            "いいですね。何を入れますか",
            "ハルも好きだよ",
            "最近よく食べるね",
            "カレーが好きだだよ",
            "私も食べたいな",
            "カレーを、が食べたい",
            "カレーを作って食べたよ",
        ] {
            assert!(!fine(wrong), "{wrong}");
        }
        let asked = heard("ハルも来る？", &[], &names);
        assert!(is_fine("ハルも来るといいね", &asked, None, &[], &scene));
    }

    #[test]
    fn it_ends_with_a_whole_sentence() {
        assert_eq!(whole("おはようございます！よく寝た？"), "おはよう！よく寝た？");
        let long = format!("{}。{}", "あ".repeat(20), "い".repeat(30));
        assert_eq!(whole(&long), "あ".repeat(20));
        assert_eq!(whole(&"あ".repeat(50)), "");
    }

    #[test]
    fn what_is_heavy_never_gets_to_a_model() {
        assert!(needs_care("もう全部いやになった").is_some() && needs_care("消えたい").is_some());
        assert!(needs_care("雨、いやだなあ").is_none());
        assert!(needs_care("消えたい").unwrap().chars().count() <= MOST);
    }
}
