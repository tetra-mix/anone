//! From what there is to say to a line: a set phrase first, and then whatever a model finds that passes the checks.

use crate::{
    check::{Fault, MOST, Wanted, alike, covered, fault, letters, spoken},
    samples::{asks, reacts, tells, tells_of_them},
    tone::Manner,
};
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
    // The model starts from the plain words, whatever it is to make of them. That is also what the checks compare with.
    let plain = set_phrase(what, &Scene { manner: Manner::Gentle, ..*scene });
    let Some((prompt, wanted)) = task(what, scene, &plain, ways) else { return spoken(set, true, vec![]) };
    let (best, refused) = best(model, &prompt, &wanted, &plain, scene.seed, ways, stop);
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
    } else if asks_how_it_is(words) {
        return Answer { text: scene.manner.is_well(feeling).into(), is_set: true };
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
fn asks_how_it_is(words: &str) -> bool {
    ["元気", "げんき", "調子", "気分", "きぶん"].iter().any(|word| words.contains(word))
}

/// What can be said without a model. It is always right, if not always pretty.
pub fn set_phrase(what: &Say, scene: &Scene) -> String {
    let manner = scene.manner;
    let lines = match what {
        Say::Tell(atom) => return tell(atom, scene),
        Say::Ask(topic) => filled(manner.asks(topic.starts_with("好きな")), topic),
        Say::React { feeling, .. } => filled(manner.nods(*feeling), ""),
        Say::Greet if scene.is_owner => filled(manner.greets_owner(), ""),
        Say::Greet => filled(manner.greets(), scene.to),
        Say::DontKnow => filled(manner.does_not_know(), ""),
        Say::Bye => filled(manner.leaves(), ""),
    };
    let is_new = |line: &&String| !scene.last.contains(line);
    let from = scene.seed as usize % lines.len();
    lines.iter().cycle().skip(from).take(lines.len()).find(is_new).unwrap_or(&lines[from]).clone()
}

fn filled(lines: &[&str], with: &str) -> Vec<String> {
    lines.iter().map(|line| line.replace("{}", with)).collect()
}

/// The fact as it is seen from where the two are: nobody gets told their own name.
pub(crate) fn fact_for(atom: &Atom, scene: &Scene) -> (String, bool) {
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
    let felt = match atom.feeling() {
        Feeling::Glad => Some("うれしい"),
        Feeling::Fun => Some("たのしい"),
        Feeling::Curious => Some("気になる"),
        Feeling::Lonely => Some("ちょっとさみしい"),
        Feeling::Sorry => Some("しょんぼり"),
        Feeling::Calm => None,
    };
    scene.manner.tell(&spoken(&fact), is_verb(&fact), is_shared, felt, MOST)
}

/// Not with ぬ: what ends like that is a dog.
pub(crate) fn is_verb(fact: &str) -> bool {
    fact.ends_with(['た', 'だ', 'る', 'い', 'う', 'く', 'ぐ', 'す', 'つ', 'ぶ', 'む'])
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
        manner: scene.manner,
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

/// All of them are fine. Better is what says all of it, in few words, in its own manner, and not as before.
fn points(text: &str, set: &str, wanted: &Wanted) -> f32 {
    let (said, text) = (text, wanted.manner.plain(text, set));
    let text = text.as_str();
    let sounds = if said == text { 0.0 } else { 0.5 };
    let says = match (wanted.fact, wanted.known.last()) {
        (Some(_), _) => covered(set, text),
        // To take up their words shows that it has listened.
        (None, Some(words)) => covered(words, text) * 0.4,
        _ => 0.0,
    };
    let before = wanted.last.iter().map(|last| alike(text, last)).fold(0.0, f32::max);
    says + sounds - before - 0.01 * text.chars().count() as f32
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
