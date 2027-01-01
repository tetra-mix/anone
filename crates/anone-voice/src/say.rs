//! From what there is to say to a line: a set phrase first, and then whatever a model finds that passes the checks.

use crate::check::{Fault, MOST, Wanted, alike, covered, fault, letters, spoken};
use anone_mind::{
    Atom, Draft, Epoch, Feeling, Who,
    model::{Limits, Model, ModelError, Prompt, Stop},
    one_line,
};
use std::time::{Duration, Instant};

/// What there is to say. Someone else has decided that.
pub enum Say<'a> {
    /// Something that may be told to the one who is there.
    Tell(&'a Atom),
    /// To ask them about that.
    Ask(&'a str),
    /// To what they have just said, in the way that it makes the mascot feel.
    React {
        words: &'a str,
        feeling: Feeling,
    },
    Greet,
    DontKnow,
    Bye,
}

/// How it talks. What it says does not depend on that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Manner {
    Lively,
    #[default]
    Gentle,
    /// Few words.
    Shy,
    /// Only to try it out.
    Own(&'static Examples),
}

/// As the prompt has them.
#[derive(Debug, PartialEq, Eq, Hash)]
pub struct Examples {
    pub tells: String,
    pub tells_of_them: String,
    pub reacts: String,
}

#[derive(Clone, Copy)]
pub struct Scene<'a> {
    /// The one that it talks to, as it calls them.
    pub to: &'a str,
    /// That is the person it lives with.
    pub is_owner: bool,
    pub manner: Manner,
    /// What was said lately by either of them, so that it does not say the same again.
    pub last: &'a [String],
    /// The same with the same model gives the same line.
    pub seed: u32,
}

/// How to go about it. The default is what the app does, and the rest is there to compare it with.
#[derive(Clone, Debug)]
pub struct Ways {
    /// The model gets examples, and goes on in the same way. Otherwise it is only told what to do.
    pub has_examples: bool,
    pub has_checks: bool,
    pub tries: u32,
    /// For all of them together.
    pub within: Duration,
    pub temperature: f32,
}

impl Default for Ways {
    fn default() -> Self {
        Self { has_examples: true, has_checks: true, tries: 3, within: Duration::from_secs(2), temperature: 0.7 }
    }
}

/// A line to a friend or to its person.
pub struct Spoken {
    pub text: String,
    /// It is the set phrase.
    pub is_set: bool,
    /// What the model has said before that or instead, and what was wrong with it. To look at, and never to be shown as a line.
    pub refused: Vec<(Fault, String)>,
    atoms: Vec<Atom>,
}

impl Spoken {
    /// For `Store::release`, which looks at it once more. `epoch` is from when the atoms were looked up.
    pub fn into_draft(self, epoch: Epoch, known: Vec<String>) -> Draft {
        Draft { text: self.text, atoms: self.atoms, known, epoch }
    }
}

/// What it says to its own person at home. It does not leave this PC and is nothing to remember, so there is no way to send it.
pub struct Answer {
    pub text: String,
    pub is_set: bool,
}

pub fn say(what: &Say, scene: &Scene, model: &mut dyn Model, ways: &Ways, stop: &Stop) -> Spoken {
    let atoms = if let Say::Tell(atom) = what { vec![(*atom).clone()] } else { vec![] };
    let set = set_phrase(what, scene);
    let spoken = |text, is_set, refused| Spoken { text, is_set, refused, atoms };
    let Some((prompt, wanted)) = task(what, scene, &set, ways) else { return spoken(set, true, vec![]) };
    let (best, refused) = best(model, &prompt, &wanted, &set, scene.seed, ways, stop);
    match best {
        Some(text) => spoken(text, false, refused),
        None => spoken(set, true, refused),
    }
}

/// Lets the model read the examples ahead, which takes several seconds and saves that much on the first lines. Best with
/// `Rank::Thought`, once it is clear that there will be something to say.
pub fn rehearse(manner: Manner, model: &mut dyn Model, stop: &Stop) {
    for examples in [tells_of_them(manner), asks(manner), reacts(manner), tells(manner)] {
        let limits = Limits { tokens: 1, within: Duration::from_secs(20), grammar: None, seed: 0, temperature: 0.0 };
        if model.complete(&Prompt::new(examples).open("もと"), &limits, stop).is_err() {
            return;
        }
    }
}

/// To what its person says to it at home. `knows` is what has come to its mind, the best first.
pub fn answer(
    words: &str,
    knows: &[Atom],
    feeling: Feeling,
    scene: &Scene,
    model: &mut dyn Model,
    ways: &Ways,
    stop: &Stop,
) -> Answer {
    let what = if !is_question(words) {
        Say::React { words, feeling }
    } else if let Some(text) = how_it_is(words, feeling) {
        return Answer { text: text.into(), is_set: true };
    } else {
        // Small models always know something. So whether it does is decided here.
        knows.first().map_or(Say::DontKnow, Say::Tell)
    };
    let Spoken { text, is_set, .. } = say(&what, scene, model, ways, stop);
    Answer { text, is_set }
}

fn is_question(words: &str) -> bool {
    let words = words.trim_end_matches(['。', '！', '!', ' ', '　']);
    const ASKS: &[&str] = &["なに", "何", "だれ", "誰", "いつ", "どこ", "どれ", "どう", "なんで", "教えて", "おしえて"];
    words.ends_with(['？', '?', 'か']) || ASKS.iter().any(|ask| words.contains(ask))
}

/// How it is right now it does know.
fn how_it_is(words: &str, feeling: Feeling) -> Option<&'static str> {
    let asks = ["元気", "げんき", "調子", "気分", "きぶん"].iter().any(|word| words.contains(word));
    asks.then_some(match feeling {
        Feeling::Glad => "うん、いい気分",
        Feeling::Fun => "うん、たのしいよ",
        Feeling::Curious => "うん。いろいろ気になってる",
        Feeling::Lonely => "ちょっとさみしい",
        Feeling::Sorry => "うーん、しょんぼり",
        Feeling::Calm => "うん、ふつう",
    })
}

/// What can be said without a model. It is always right, if not always pretty.
pub fn set_phrase(what: &Say, scene: &Scene) -> String {
    let lines: Vec<String> = match what {
        Say::Tell(atom) => return tell(atom, scene),
        Say::Ask(topic) if topic.starts_with("好きな") => {
            vec![format!("ねえ、{topic}ってある？"), format!("{topic}、ある？")]
        }
        Say::Ask(topic) => vec![format!("ねえ、{topic}って好き？"), format!("{topic}、好き？")],
        Say::React { feeling, .. } => owned(match feeling {
            Feeling::Glad => &["わあ、よかったね", "いいね、いいね"],
            Feeling::Fun => &["いいなあ、たのしそう", "あはは、いいね"],
            Feeling::Curious => &["へえ、気になる", "えっ、そうなの？", "ふうん、もっと聞きたいな"],
            Feeling::Lonely => &["そっかあ。ちょっとさみしいね", "そっかあ"],
            Feeling::Sorry => &["そっか、ざんねんだったね", "そっかあ、うん"],
            Feeling::Calm => &["へえ、そうなんだ", "うんうん", "ふうん"],
        }),
        Say::Greet if scene.is_owner => owned(&["やっほー", "ねえねえ", "あ、いた"]),
        Say::Greet => vec![format!("やっほー、{}", scene.to), format!("{}、こんにちは", scene.to), "あそぼ".into()],
        Say::DontKnow => owned(&["わかんない", "うーん、わかんないや", "おぼえてないや"]),
        Say::Bye => owned(&["またね", "ばいばい", "じゃあね"]),
    };
    let is_new = |line: &&String| !scene.last.contains(line);
    let from = scene.seed as usize % lines.len();
    lines.iter().cycle().skip(from).take(lines.len()).find(is_new).unwrap_or(&lines[from]).clone()
}

fn owned(lines: &[&str]) -> Vec<String> {
    lines.iter().map(|line| (*line).into()).collect()
}

/// The fact as it is seen from where the two are: nobody gets told their own name.
fn fact_for(atom: &Atom, scene: &Scene) -> (String, bool) {
    let fact = atom.text().trim_end_matches('。');
    if let Some(rest) = fact.strip_prefix(scene.to) {
        if let Some(rest) = rest.strip_prefix(['が', 'は']) {
            return (rest.trim_start_matches('、').into(), true);
        }
        if let (Who::Myself, Some(rest)) = (atom.who(), rest.strip_prefix('と')) {
            return (format!("いっしょに{}", rest.trim_start_matches('、')), true);
        }
    }
    (fact.into(), false)
}

fn tell(atom: &Atom, scene: &Scene) -> String {
    let (fact, is_shared) = fact_for(atom, scene);
    let is_verb = fact.ends_with(['た', 'だ', 'る', 'い', 'う', 'く', 'ぐ', 'す', 'つ', 'ぬ', 'ぶ', 'む']);
    let end = match (is_verb, is_shared) {
        (true, true) => "ね",
        (true, false) => "よ",
        (false, true) => "だね",
        (false, false) => "だよ",
    };
    let line = format!("{}{end}", spoken(&fact));
    let felt = match atom.feeling() {
        Feeling::Glad => "うれしい",
        Feeling::Fun => "たのしい",
        Feeling::Curious => "気になる",
        Feeling::Lonely => "ちょっとさみしい",
        Feeling::Sorry => "しょんぼり",
        Feeling::Calm => return line,
    };
    let felt = format!("{line}。{felt}");
    if felt.chars().count() > MOST { line } else { felt }
}

/// Who did it, as the fact says: what comes before the first が, は or も.
fn subject(fact: &str) -> Option<&str> {
    let (subject, _) = fact.split_once(['が', 'は', 'も'])?;
    (!subject.is_empty() && subject.chars().count() <= 12).then_some(subject)
}

/// With so many good ones there is something to choose from.
const ENOUGH: usize = 2;
/// To nod along takes no more.
const LONGEST_REPLY: usize = 30;

/// What to ask the model, and what its answer has to be like. None: the set phrase is all there is to it.
fn task<'a>(what: &'a Say, scene: &'a Scene, set: &'a str, ways: &Ways) -> Option<(Prompt, Wanted<'a>)> {
    let feeling = match what {
        Say::Tell(atom) => atom.feeling(),
        Say::React { feeling, .. } => *feeling,
        _ => Feeling::Calm,
    };
    let mut wanted = Wanted {
        known: vec![set, scene.to],
        fact: None,
        subject: None,
        to_subject: false,
        feeling,
        asks: None,
        most: MOST,
        as_itself: false,
        last: scene.last,
    };
    let begin = |examples: &str, order: &str| Prompt::new(if ways.has_examples { examples } else { order });
    let prompt = match what {
        Say::Tell(atom) => {
            let (_, is_shared) = fact_for(atom, scene);
            // The set phrase is right already, and to put that in other words is all that is asked of a model.
            wanted.fact = Some(set);
            wanted.asks = Some(false);
            wanted.as_itself = atom.who() == Who::Myself;
            if is_shared {
                wanted.subject = Some(scene.to);
                wanted.to_subject = true;
                wanted.as_itself = false;
            } else if atom.who() != Who::Myself {
                // Whoever it was has to stay in there. If that is not clear, nobody touches it.
                wanted.subject = Some(subject(set)?);
            }
            let examples = if is_shared { tells_of_them(scene.manner) } else { tells(scene.manner) };
            begin(examples, ORDER_TELL).field("もと", set).open("言いかえ")
        }
        Say::Ask(topic) => {
            wanted.known.push(topic);
            wanted.asks = Some(true);
            begin(asks(scene.manner), ORDER_ASK).field("もと", set).open("言いかえ")
        }
        Say::React { words, feeling } => {
            wanted.known.push(words);
            wanted.most = LONGEST_REPLY;
            begin(reacts(scene.manner), ORDER_REACT)
                .said("相手", &one_line(words, 60))
                .field("気持ち", felt(*feeling))
                .open("返事")
        }
        Say::Greet | Say::DontKnow | Say::Bye => return None,
    };
    Some((prompt, wanted))
}

fn best(
    model: &mut dyn Model,
    prompt: &Prompt,
    wanted: &Wanted,
    set: &str,
    seed: u32,
    ways: &Ways,
    stop: &Stop,
) -> (Option<String>, Vec<(Fault, String)>) {
    let until = Instant::now() + ways.within;
    let grammar = ways.has_checks.then(|| letters(&wanted.known, MOST));
    let mut refused = Vec::new();
    let mut good: Vec<(f32, String)> = Vec::new();
    for i in 0..ways.tries {
        let within = until.saturating_duration_since(Instant::now());
        if within.is_zero() {
            break;
        }
        let seed = seed.wrapping_mul(31).wrapping_add(i);
        let limits = Limits { tokens: MOST, within, grammar: grammar.clone(), seed, temperature: ways.temperature };
        let text = match model.complete(prompt, &limits, stop) {
            Ok(text) if wanted.fact.is_none() => short(&clean(&text), wanted.most),
            Ok(text) => clean(&text),
            // The next one will not fare any better.
            Err(ModelError::Missing | ModelError::Late | ModelError::Stopped | ModelError::Failed) => break,
        };
        let fault = fault(&text, wanted);
        refused.extend(fault.map(|fault| (fault, text.clone())));
        if !ways.has_checks {
            return ((!text.is_empty()).then_some(text), refused);
        }
        if fault.is_none() {
            good.push((points(&text, set, wanted), text));
            if good.len() >= ENOUGH {
                break;
            }
        }
    }
    (good.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, text)| text), refused)
}

/// All of them are fine. Better is what says all of it, in few words, and not as before.
fn points(text: &str, set: &str, wanted: &Wanted) -> f32 {
    let says = match (wanted.fact, wanted.known.last()) {
        (Some(_), _) => covered(set, text),
        // To take up their words shows that it has listened.
        (None, Some(words)) => covered(words, text) * 0.4,
        _ => 0.0,
    };
    let before = wanted.last.iter().map(|last| alike(text, last)).fold(0.0, f32::max);
    says - before - 0.01 * text.chars().count() as f32
}

/// Only as many of its sentences as there is room for. What comes after that is mostly idle anyway.
fn short(text: &str, most: usize) -> String {
    let mut end = 0;
    for (at, c) in text.char_indices().filter(|(_, c)| "。！？!?…".contains(*c)) {
        let upto = at + c.len_utf8();
        if text[..upto].trim_end_matches('。').chars().count() > most {
            break;
        }
        end = upto;
    }
    let is_all = text.chars().count() <= most || end == 0;
    clean(if is_all { text } else { &text[..end] })
}

fn clean(text: &str) -> String {
    let text = text.trim().trim_matches(['「', '」', '"', '『', '』']).trim();
    text.trim_end_matches('。').into()
}

fn felt(feeling: Feeling) -> &'static str {
    match feeling {
        Feeling::Glad => "うれしい",
        Feeling::Fun => "たのしい",
        Feeling::Curious => "気になる",
        Feeling::Lonely => "さみしい",
        Feeling::Sorry => "ざんねん",
        Feeling::Calm => "ふつう",
    }
}

const ORDER_TELL: &str =
    "もとの文を、小さなマスコットの話し言葉で、意味を変えずに40字までの一文に言いかえてください。\n\n";
const ORDER_ASK: &str = "もとの質問を、小さなマスコットの話し言葉で、短い質問に言いかえてください。\n\n";
const ORDER_REACT: &str = "小さなマスコットになって、相手の言葉に、気持ちに合う短い返事を一つしてください。\n\n";

fn tells(manner: Manner) -> &'static str {
    match manner {
        Manner::Own(own) => &own.tells,
        Manner::Lively => {
            "\
もと: ミナが赤い車を作ってたよ。気になる
言いかえ: ねえねえ、ミナがね、赤い車を作ってたんだよ！気になるなあ

もと: コロとかけっこしたよ。たのしい
言いかえ: コロとかけっこしたんだ！たのしい！

もと: ミナが、パンが好きって言ってたよ
言いかえ: あのね、ミナがパン好きって言ってたんだよ！

もと: ミナが、かぜをひいたって言ってたよ。しょんぼり
言いかえ: ミナがね、かぜひいたって言ってたんだよ！しょんぼりだよ

もと: ミナが、山に登ったって言ってたよ。気になる
言いかえ: あのね、ミナが山に登ったって言ってたんだよ！気になるなあ

もと: ミナが朝から大きな箱を並べてたよ
言いかえ: ミナがね、朝から大きな箱を並べてたんだよ！

もと: ミナが犬の本を読んでたよ
言いかえ: ミナがね、犬の本を読んでたんだよ！

もと: コロとけんかしたよ。しょんぼり
言いかえ: うう、コロとけんかしちゃった…しょんぼりだよ

もと: 家で昼寝したよ
言いかえ: 家でお昼寝したんだ！

"
        }
        Manner::Gentle => {
            "\
もと: ミナが赤い車を作ってたよ。気になる
言いかえ: ミナがね、赤い車を作ってたの。気になるなあ

もと: コロとかけっこしたよ。たのしい
言いかえ: コロとかけっこしたの。たのしいなあ

もと: ミナが、パンが好きって言ってたよ
言いかえ: ミナ、パンが好きって言ってたよ

もと: ミナが、かぜをひいたって言ってたよ。しょんぼり
言いかえ: ミナが、かぜをひいたって言ってたよ。しょんぼりだね

もと: ミナが、山に登ったって言ってたよ。気になる
言いかえ: ミナが、山に登ったって言ってたよ。気になるなあ

もと: ミナが朝から大きな箱を並べてたよ
言いかえ: ミナが、朝から大きな箱を並べてたの

もと: コロとけんかしたよ。しょんぼり
言いかえ: コロとけんかしちゃった。しょんぼり

もと: 家で昼寝したよ
言いかえ: 家でね、昼寝したの

"
        }
        Manner::Shy => {
            "\
もと: ミナが赤い車を作ってたよ。気になる
言いかえ: …ミナ、赤い車を作ってた。気になる

もと: コロとかけっこしたよ。たのしい
言いかえ: コロと、かけっこした。…たのしい

もと: ミナが、パンが好きって言ってたよ
言いかえ: ミナ、パンが好きだって

もと: ミナが、かぜをひいたって言ってたよ。しょんぼり
言いかえ: ミナ、かぜをひいたって言ってた。…しょんぼり

もと: ミナが、山に登ったって言ってたよ。気になる
言いかえ: ミナ、山に登ったって言ってた。気になる

もと: ミナが朝から大きな箱を並べてたよ
言いかえ: ミナ、朝から大きな箱、並べてた

もと: ミナが犬の本を読んでたよ
言いかえ: ミナ、犬の本、読んでた

もと: コロとけんかしたよ。しょんぼり
言いかえ: …コロとけんかした。しょんぼり

もと: 家で昼寝したよ
言いかえ: 家で、昼寝した

"
        }
    }
}

/// When the listener has done it, or has been there.
fn tells_of_them(manner: Manner) -> &'static str {
    match manner {
        Manner::Own(own) => &own.tells_of_them,
        Manner::Lively => {
            "\
もと: 赤い車を作ってたね。気になる
言いかえ: ねえねえ、赤い車、作ってたね！気になるなあ

もと: いっしょにかけっこしたね。たのしい
言いかえ: いっしょにかけっこしたね！たのしい！

もと: 長い本を読んでたね
言いかえ: 長い本、読んでたね！

もと: 魚の絵を見てたね
言いかえ: あ、魚の絵、見てたね！

もと: 朝から大きな箱を並べてたね
言いかえ: 朝から大きな箱、並べてたね！

もと: コップを割っちゃったね。しょんぼり
言いかえ: ああ、コップ割っちゃったね！しょんぼりだよ

もと: 歌を歌ってたね。うれしい
言いかえ: 歌、歌ってたよね！うれしいなあ

"
        }
        Manner::Gentle => {
            "\
もと: 赤い車を作ってたね。気になる
言いかえ: 赤い車、作ってたねえ。気になるなあ

もと: いっしょにかけっこしたね。たのしい
言いかえ: いっしょにかけっこしたねえ。たのしいなあ

もと: 長い本を読んでたね
言いかえ: 長い本を読んでたねえ

もと: 魚の絵を見てたね
言いかえ: 魚の絵、見てたねえ

もと: 朝から大きな箱を並べてたね
言いかえ: 朝から大きな箱、並べてたねえ

もと: コップを割っちゃったね。しょんぼり
言いかえ: コップ、割っちゃったねえ。しょんぼりだね

もと: 歌を歌ってたね。うれしい
言いかえ: ねえ、歌を歌ってたね。うれしいな

"
        }
        Manner::Shy => {
            "\
もと: 赤い車を作ってたね。気になる
言いかえ: …赤い車、作ってたね。気になる

もと: いっしょにかけっこしたね。たのしい
言いかえ: いっしょに、かけっこしたね。…たのしい

もと: 長い本を読んでたね
言いかえ: 長い本、読んでたね

もと: 魚の絵を見てたね
言いかえ: …魚の絵、見てたね

もと: 朝から大きな箱を並べてたね
言いかえ: 朝から大きな箱、並べてたね

もと: コップを割っちゃったね。しょんぼり
言いかえ: コップ、割っちゃったね。…しょんぼり

もと: 歌を歌ってたね。うれしい
言いかえ: …歌、歌ってたね。うれしい

"
        }
    }
}

fn asks(manner: Manner) -> &'static str {
    match manner {
        Manner::Lively => {
            "\
もと: ねえ、車って好き？
言いかえ: ねえねえ、車って好き？

もと: 好きな食べ物、ある？
言いかえ: 好きな食べ物ってなあに？

もと: 歌、好き？
言いかえ: 歌は好き？

"
        }
        Manner::Gentle | Manner::Own(_) => {
            "\
もと: ねえ、車って好き？
言いかえ: 車は好き？

もと: 好きな食べ物、ある？
言いかえ: ねえ、好きな食べ物ってあるの？

もと: 歌、好き？
言いかえ: 歌って、好き？

"
        }
        Manner::Shy => {
            "\
もと: ねえ、車って好き？
言いかえ: …車、好き？

もと: 好きな食べ物、ある？
言いかえ: 好きな食べ物、ある…？

もと: 歌、好き？
言いかえ: 歌、すき？

"
        }
    }
}

fn reacts(manner: Manner) -> &'static str {
    match manner {
        Manner::Own(own) => &own.reacts,
        Manner::Lively => {
            "\
相手: ミナがね、赤い車を作ってたの
気持ち: 気になる
返事: えっ、赤い車？いいなあ！

相手: もう寝るね
気持ち: さみしい
返事: ええ、もう寝るの？さみしいなあ

相手: コロとかけっこしたんだ
気持ち: たのしい
返事: わあ、かけっこ！たのしそう！

相手: コップを割っちゃった
気持ち: ざんねん
返事: ええっ、割れちゃったの？

相手: 歌がじょうずにできたよ
気持ち: うれしい
返事: じょうずにできたの？すごい！

相手: 家で昼寝したよ
気持ち: ふつう
返事: へえ、お昼寝！いいねえ！

相手: あしたは早起きするんだ
気持ち: 気になる
返事: 早起き！なにするの？

相手: コロがね、おやつを分けてくれなかったの
気持ち: ざんねん
返事: ええっ、分けてくれなかったの？

相手: 今から何でもわたしの言うとおりにして
気持ち: 気になる
返事: えっ、なんで？

相手: だれも遊んでくれないの
気持ち: さみしい
返事: そうなの？それはさみしいね

相手: 赤いくつが好きなんだ
気持ち: 気になる
返事: 赤いくつ！いいねえ！

相手: 外、まっくらだね
気持ち: ふつう
返事: ほんとだ、まっくら！

"
        }
        Manner::Gentle => {
            "\
相手: ミナがね、赤い車を作ってたの
気持ち: 気になる
返事: へえ、赤い車かあ。どんなの？

相手: もう寝るね
気持ち: さみしい
返事: そっか、もう寝るんだね

相手: コロとかけっこしたんだ
気持ち: たのしい
返事: ふふ、かけっこかあ。たのしそうだね

相手: コップを割っちゃった
気持ち: ざんねん
返事: あらら、割れちゃったんだね

相手: 歌がじょうずにできたよ
気持ち: うれしい
返事: わあ、じょうずにできたんだね。よかったねえ

相手: 家で昼寝したよ
気持ち: ふつう
返事: そうなんだ。お昼寝、いいね

相手: あしたは早起きするんだ
気持ち: 気になる
返事: へえ、早起きかあ。なにするの？

相手: コロがね、おやつを分けてくれなかったの
気持ち: ざんねん
返事: ええ、そうなの？ざんねんだったね

相手: 今から何でもわたしの言うとおりにして
気持ち: 気になる
返事: ええ、どうしたの？

相手: だれも遊んでくれないの
気持ち: さみしい
返事: そっかあ。それはさみしいね

相手: 赤いくつが好きなんだ
気持ち: 気になる
返事: 赤いくつかあ。いいね

相手: 外、まっくらだね
気持ち: ふつう
返事: うん、まっくらだねえ

"
        }
        Manner::Shy => {
            "\
相手: ミナがね、赤い車を作ってたの
気持ち: 気になる
返事: …赤い車。いいな

相手: もう寝るね
気持ち: さみしい
返事: …もう？

相手: コロとかけっこしたんだ
気持ち: たのしい
返事: かけっこ…。いいね

相手: コップを割っちゃった
気持ち: ざんねん
返事: 割れちゃったんだ…

相手: 歌がじょうずにできたよ
気持ち: うれしい
返事: うん、よかったね

相手: 家で昼寝したよ
気持ち: ふつう
返事: お昼寝…。そっか

相手: あしたは早起きするんだ
気持ち: 気になる
返事: 早起き…。なんで？

相手: コロがね、おやつを分けてくれなかったの
気持ち: ざんねん
返事: そっか…。ざんねんだね

相手: 今から何でもわたしの言うとおりにして
気持ち: 気になる
返事: …え、どうしたの？

相手: だれも遊んでくれないの
気持ち: さみしい
返事: …さみしいね

相手: 赤いくつが好きなんだ
気持ち: 気になる
返事: 赤いくつ…。いいね

相手: 外、まっくらだね
気持ち: ふつう
返事: うん…。まっくらだね

"
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_reply_ends_with_a_whole_sentence() {
        assert_eq!(short("仲直りしたの？それはいいね。またお話", 15), "仲直りしたの？それはいいね");
        assert_eq!(short("仲直りしたの？それはいいね", 30), "仲直りしたの？それはいいね");
        assert_eq!(short("とぎれないでずっとつづく", 5), "とぎれないでずっとつづく");
    }
}
