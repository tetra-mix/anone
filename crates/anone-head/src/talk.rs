//! What a mascot has to say next. Rules decide that, from what it may tell to whoever is there. Words come later.

use crate::tastes::{kind_in, kinds, own, things_in};
use anone_mind::{
    Atom, Cue, Entry, Error, Event, EventId, Feeling, Kind, Listener, Meaning, Method, Source, Store, Who,
    keeps_secret, recall, surely_about,
};
use anone_voice::Say;
use std::collections::HashSet;
use uuid::Uuid;

/// What came to its mind by then is as much as it looks through.
const MOST_IDEAS: usize = 12;
/// Of six lines. The others are for the other one.
const MOST_LINES: usize = 3;
const DAY_MS: i64 = 24 * 3_600_000;

/// What it is going to say. It owns what [`Say`] borrows.
#[derive(Debug)]
pub enum Next {
    Tell(Atom),
    Ask(&'static str),
    React { words: String, feeling: Feeling },
    Greet,
    DontKnow,
}

impl Next {
    pub fn say(&self) -> Say<'_> {
        match self {
            Self::Tell(atom) => Say::Tell(atom),
            Self::Ask(topic) => Say::Ask(topic),
            Self::React { words, feeling } => Say::React { words, feeling: *feeling },
            Self::Greet => Say::Greet,
            Self::DontKnow => Say::DontKnow,
        }
    }

    /// What the words may name besides what the atoms say.
    pub fn known(&self, to: &str) -> Vec<String> {
        let more = match self {
            Self::Ask(topic) => topic.to_string(),
            Self::React { words, .. } => words.clone(),
            _ => String::new(),
        };
        vec![to.into(), more]
    }
}

/// The one that it talks with during a visit.
#[derive(Clone, Debug)]
pub struct Partner {
    pub mascot: Uuid,
    pub mascot_name: String,
    /// Their person, for whom the policy decides.
    pub person: Uuid,
}

/// From hello to goodbye, which can be several talks.
pub struct Talk {
    pub with: Partner,
    /// What either of them has said lately.
    pub last: Vec<String>,
    /// The guest was told that it may take something home, and has not said what.
    pub may_take: bool,
    told: HashSet<EventId>,
    asked: HashSet<&'static str>,
    /// What it has just asked for.
    waits_for: Option<&'static str>,
    lines: usize,
    has_greeted: bool,
    has_reacted: bool,
    /// One question is enough for one talk.
    has_asked: bool,
}

impl Talk {
    pub fn new(with: Partner) -> Self {
        Self {
            with,
            last: vec![],
            may_take: false,
            told: HashSet::new(),
            asked: HashSet::new(),
            waits_for: None,
            lines: 0,
            has_greeted: false,
            has_reacted: false,
            has_asked: false,
        }
    }

    /// They talk again after a while.
    pub fn begin_again(&mut self) {
        (self.lines, self.has_reacted, self.has_asked, self.waits_for) = (0, false, false, None);
    }

    /// What it has in mind before it speaks, for a model to tell what that means.
    pub fn cue(&self, store: &Store, heard: Option<&str>) -> Result<String, Error> {
        match heard.filter(|words| says_something(words) || is_question(words)) {
            Some(words) => Ok(words.into()),
            None => self.likes(store),
        }
    }

    /// `meaning`: that of its `cue`. None: it has nothing more to say, which is fine.
    pub fn next(
        &mut self,
        store: &Store,
        heard: Option<&str>,
        meaning: Option<&Meaning>,
        now: i64,
    ) -> Result<Option<Next>, Error> {
        if self.lines >= MOST_LINES {
            return Ok(None);
        }
        let next = self.think(store, heard, meaning, now)?;
        self.lines += usize::from(next.is_some());
        match &next {
            Some(Next::Tell(atom)) => drop(self.told.insert(atom.event())),
            Some(Next::Ask(kind)) => {
                self.asked.insert(kind);
                self.has_asked = true;
                self.waits_for = Some(kind);
            }
            _ => {}
        }
        Ok(next)
    }

    fn think(
        &mut self,
        store: &Store,
        heard: Option<&str>,
        meaning: Option<&Meaning>,
        now: i64,
    ) -> Result<Option<Next>, Error> {
        if heard.is_none_or(is_greeting) && !self.has_greeted {
            self.has_greeted = true;
            return Ok(Some(Next::Greet));
        }
        // It may look like a mere nod, and still be about something that it knows.
        if let Some(words) = heard.filter(|words| !says_something(words))
            && let Some(Next::Tell(atom)) = self.answer(store, words, meaning)?
        {
            return Ok(Some(Next::Tell(atom)));
        }
        // To a mere "oh, really?" there is nothing to say. It goes on with its own things.
        if let Some(words) = heard.filter(|words| says_something(words)) {
            if let Some(answer) = self.answer(store, words, meaning)? {
                return Ok(Some(answer));
            }
            // To nod along to everything would be all that it ever does.
            if !self.has_reacted {
                self.has_reacted = true;
                return Ok(Some(Next::React { words: words.into(), feeling: feeling_of(words) }));
            }
        }
        if let Some(atom) = self.news(store, heard, meaning, now)? {
            return Ok(Some(Next::Tell(atom)));
        }
        if self.has_asked { Ok(None) } else { self.wonders(store) }
    }

    /// To a question. None if it is none.
    fn answer(&self, store: &Store, words: &str, meaning: Option<&Meaning>) -> Result<Option<Next>, Error> {
        if !is_question(words) {
            return Ok(None);
        }
        let to = Listener::Friend(self.with.person);
        let Some(kind) = kind_in(words) else {
            // Most of what comes to its mind is not for them.
            for id in knows_about(store, words, meaning)? {
                if let Some(atom) = store.atoms(to, &[id])?.pop() {
                    return Ok(Some(Next::Tell(atom)));
                }
            }
            return Ok(Some(Next::DontKnow));
        };
        let is_it =
            |entry: &&Entry| entry.event.who == Who::Myself && entry.event.topics.first().is_some_and(|t| t == kind);
        let Some(id) = store.entries()?.iter().find(is_it).map(|entry| entry.id) else {
            return Ok(Some(Next::DontKnow));
        };
        let atom = store.atoms(to, &[id])?.pop();
        Ok(Some(atom.map_or(Next::DontKnow, Next::Tell)))
    }

    /// What they like, as far as it knows. That is what it thinks of when it sees them.
    fn likes(&self, store: &Store) -> Result<String, Error> {
        let all = store.entries()?;
        let theirs = all.iter().filter(|entry| entry.event.who == Who::Mascot(self.with.mascot));
        Ok(theirs.flat_map(|entry| entry.event.topics.iter().skip(1).cloned()).collect::<Vec<_>>().join(" "))
    }

    /// The best of what has happened that they have not heard yet.
    fn news(
        &self,
        store: &Store,
        heard: Option<&str>,
        meaning: Option<&Meaning>,
        now: i64,
    ) -> Result<Option<Atom>, Error> {
        let words = format!("{} {}", self.likes(store)?, heard.unwrap_or_default());
        let (peer, person) = (Some(self.with.mascot), Some(self.with.person));
        let cue = Cue { now, peer, person, words, meaning: meaning.cloned() };
        for entry in recall(store, Method::M5, &cue, MOST_IDEAS)? {
            let is_taste =
                entry.event.who == Who::Myself && entry.event.topics.first().is_some_and(|t| kinds().any(|k| k == t));
            let is_old = now - entry.event.at > 7 * DAY_MS;
            // They were there themselves.
            let is_known = entry.event.peer == Some(self.with.mascot) || self.told.contains(&entry.id);
            if is_taste || is_old || is_known || store.told(entry.id)?.iter().any(|(who, _)| *who == self.with.person) {
                continue;
            }
            if let Some(atom) = store.atoms(Listener::Friend(self.with.person), &[entry.id])?.pop() {
                return Ok(Some(atom));
            }
        }
        Ok(None)
    }

    /// Something that it does not know of them yet.
    fn wonders(&self, store: &Store) -> Result<Option<Next>, Error> {
        let all = store.entries()?;
        let knows = |kind: &str| {
            all.iter().any(|entry| {
                entry.event.who == Who::Mascot(self.with.mascot)
                    && entry.event.topics.first().is_some_and(|t| t == kind)
            })
        };
        // From somewhere else with each friend, and always from the same place with the same one.
        let from = self.with.mascot.as_bytes()[15] as usize;
        let mut kinds = kinds().cycle().skip(from % kinds().count()).take(kinds().count());
        Ok(kinds.find(|kind| !self.asked.contains(kind) && !knows(kind)).map(Next::Ask))
    }

    /// What there is to remember of what the other one has just said. Only what it knows words for.
    pub fn hears(&mut self, words: &str, visit: Uuid, now: i64) -> Option<Event> {
        let waited_for = self.waits_for.take();
        let name = &self.with.mascot_name;
        let all = things_in(words);
        let likes = waited_for.and_then(|kind| all.iter().find(|(of, _)| *of == kind));
        let (fact, topics) = if let Some((kind, thing)) = likes {
            (format!("{name}が、{kind}は{thing}だと言っていた"), vec![kind.to_string(), thing.to_string()])
        } else {
            // Of a blue picture, the picture.
            let (_, thing) = all.last().filter(|_| !is_question(words))?;
            let topics = all.iter().rev().take(3).map(|(_, thing)| thing.to_string());
            (format!("{name}と{thing}の話をした"), ["話したこと".to_string()].into_iter().chain(topics).collect())
        };
        Some(Event {
            at: now,
            kind: Kind::Talked,
            source: Source::Heard,
            who: Who::Mascot(self.with.mascot),
            fact,
            topics,
            feeling: Feeling::Curious,
            peer: Some(self.with.mascot),
            visit: Some(visit),
            from: vec![],
        })
    }
}

fn is_greeting(words: &str) -> bool {
    ["こんにちは", "やっほー", "あそぼ", "やあ", "おじゃまします"].iter().any(|hello| words.contains(hello))
}

pub fn is_question(words: &str) -> bool {
    words.trim_end().ends_with(['？', '?'])
}

/// More than a nod.
fn says_something(words: &str) -> bool {
    const LONGEST_NOD: usize = 13;
    !things_in(words).is_empty() || kind_in(words).is_some() || words.chars().count() > LONGEST_NOD
}

/// How what someone says makes it feel. That only goes by a few words, and being curious is never wrong.
pub fn feeling_of(words: &str) -> Feeling {
    // To calm down is not to fall.
    let words = words.replace("落ち着", "");
    let has = |all: &[&str]| all.iter().any(|word| words.contains(word));
    let sorry =
        ["けんか", "しょんぼり", "落ち", "割れ", "割っ", "失敗", "ざんねん", "かなし", "悲し", "つかれ", "疲れ"];
    if has(&sorry) {
        Feeling::Sorry
    } else if has(&["帰る", "帰ら", "さみし", "ひとり", "留守"]) {
        Feeling::Lonely
    } else if has(&["遊ん", "遊ぼ", "たのし", "楽し"]) {
        Feeling::Fun
    } else if has(&["うれし", "嬉し", "できた", "ほめ", "仲直り", "もらった"]) {
        Feeling::Glad
    } else {
        Feeling::Curious
    }
}

/// What it was born with is the first thing that it knows of itself.
pub fn tastes_of(mascot: Uuid, now: i64) -> Vec<Event> {
    let event = |(kind, thing): (&str, &str)| Event {
        at: now,
        kind: Kind::Talked,
        source: Source::Did,
        who: Who::Myself,
        fact: format!("{kind}は{thing}"),
        topics: vec![kind.into(), thing.into()],
        feeling: Feeling::Calm,
        peer: None,
        visit: None,
        from: vec![],
    };
    own(mascot).into_iter().map(event).collect()
}

/// What its person has told it, as far as it has words for that. None if they want it to stay between them. `asked`: what it has just
/// asked them for. Then a short answer is one, also in words that it does not know.
pub fn told_by_owner(owner: &str, words: &str, asked: Option<&str>, now: i64) -> Option<Event> {
    if keeps_secret(words) || is_question(words) {
        return None;
    }
    let all = things_in(words);
    let of_it = all.iter().find(|(kind, _)| asked == Some(kind)).map(|(_, thing)| thing.to_string());
    let denies = ["好きじゃ", "好きでは", "ない", "きらい", "嫌い"].iter().any(|no| words.contains(no));
    let answer = asked.filter(|_| !denies).and_then(|kind| Some((kind, of_it.or_else(|| short_answer(words))?)));
    if let Some((kind, thing)) = answer {
        return Some(from_owner(format!("{owner}が、{kind}は{thing}だと言っていた"), kind, &thing, now));
    }
    let (kind, thing) = all.into_iter().next()?;
    let likes = words.contains("好き") && !words.contains("好きじゃ") && !words.contains("好きでは");
    let (fact, kind) = if likes {
        (format!("{owner}が、{thing}が好きだと言っていた"), kind)
    } else {
        (format!("{owner}と{thing}の話をした"), "話したこと")
    };
    Some(from_owner(fact, kind, thing, now))
}

/// The one thing that an answer names, without what one says around it. None if it is not that simple.
fn short_answer(words: &str) -> Option<String> {
    const LONGEST: usize = 10;
    const BEFORE: &[&str] = &[
        "えっと",
        "えーと",
        "うーんと",
        "うーん",
        "うん",
        "んー",
        "やっぱり",
        "そうだな",
        "ぼくは",
        "私は",
        "わたしは",
        "僕は",
        "俺は",
    ];
    const AFTER: &[&str] = &[
        "だよ",
        "だね",
        "だな",
        "かなあ",
        "かな",
        "かも",
        "です",
        "ですね",
        "が好き",
        "も好き",
        "好き",
        "やな",
        "やで",
        "だ",
        "よ",
        "ね",
    ];
    const NONE: &[&str] = &[
        "ある",
        "あるよ",
        "まあ",
        "はい",
        "いいえ",
        "ううん",
        "べつに",
        "別に",
        "ひみつ",
        "いろいろ",
        "全部",
        "ぜんぶ",
        "なんでも",
        "たくさん",
        "そう",
        "そうそう",
        "なるほど",
        "そっか",
        "たしかに",
        "もちろん",
        "ふつう",
        "普通",
        "ふーん",
        "へえ",
        "おう",
        "ああ",
        "ごめん",
        "忙しい",
        "了解",
        "おはよう",
        "ありがとう",
        "ほんと",
        "ほんとう",
    ];
    let is_around = |c: char| !c.is_alphanumeric();
    let mut rest = words.trim_matches(is_around);
    while let Some(next) = BEFORE.iter().find_map(|word| rest.strip_prefix(word)) {
        rest = next.trim_start_matches(is_around);
    }
    while let Some(next) = AFTER.iter().find_map(|word| rest.strip_suffix(word)) {
        rest = next.trim_end_matches(is_around);
    }
    let is_one = !rest.is_empty()
        && rest.chars().count() <= LONGEST
        && rest.chars().all(|c| c.is_alphanumeric() || "ー・".contains(c));
    // What ends like this is half a sentence, or a feeling.
    let is_name = !rest.ends_with(['た', 'る', 'い', 'て', 'は', 'が', 'を', 'に', 'で', 'と', 'の', 'も'])
        || rest.chars().any(|c| ('一'..='鿿').contains(&c))
            && !rest.ends_with(['た', 'る', 'て', 'は', 'が', 'を', 'に', 'で']);
    let is_unsure = ["どう", "わから", "分から", "わかん", "しら", "知ら", "思いつか", "まよ", "迷"]
        .iter()
        .any(|word| rest.starts_with(word));
    (is_one && is_name && !is_unsure && !NONE.contains(&rest)).then(|| rest.into())
}

fn from_owner(fact: String, kind: &str, thing: &str, now: i64) -> Event {
    Event {
        at: now,
        kind: Kind::Talked,
        source: Source::Owner,
        who: Who::Owner,
        fact,
        topics: vec![kind.into(), thing.into()],
        feeling: Feeling::Glad,
        peer: None,
        visit: None,
        from: vec![],
    }
}

/// Whether someone whom the words name is the one that it is about.
fn is_named(entry: &Entry, words: &str) -> bool {
    let name = entry.event.fact.split(['が', 'と', 'は', 'の', 'に']).next();
    name.is_some_and(|name| !name.is_empty() && words.contains(name) && !name.starts_with("好き"))
}

/// What surely has to do with a question, although it may be in other words. What is about someone else than the question is not it.
fn knows_about(store: &Store, words: &str, meaning: Option<&Meaning>) -> Result<Vec<EventId>, Error> {
    let Some(meaning) = meaning else { return Ok(vec![]) };
    let all = store.entries()?;
    let named: Vec<EventId> = all.iter().filter(|entry| is_named(entry, words)).map(|entry| entry.id).collect();
    let mut sure = surely_about(store, meaning)?;
    sure.retain(|id| named.is_empty() || named.contains(id));
    Ok(sure)
}

/// What it knows that has to do with what its person says. `meaning`: that of the words. It would rather know nothing than tell
/// something else. `names`: of its friends and their people.
pub fn for_owner(
    store: &Store,
    words: &str,
    names: &[String],
    meaning: Option<&Meaning>,
    now: i64,
) -> Result<Vec<Atom>, Error> {
    let asks_for_day = ["なにして", "何して", "どうだった", "きょう", "今日", "なにがあった", "何があった"];
    let asks_for_day = asks_for_day.iter().any(|ask| words.contains(ask));
    let things = things_in(words);
    let kind = kind_in(words);
    let cue = Cue { now, words: words.into(), meaning: meaning.cloned(), ..Cue::default() };
    // Whose favorite it is depends on who is named. Otherwise it speaks of itself.
    let fits = |entry: &Entry| {
        let Event { topics, who, .. } = &entry.event;
        let is_kind = kind.is_some_and(|kind| topics.first().is_some_and(|t| t == kind));
        let is_thing = topics.iter().skip(1).any(|topic| things.iter().any(|(_, thing)| thing == topic));
        (is_kind && (is_named(entry, words) || *who == Who::Myself)) || (kind.is_none() && is_thing)
    };
    let mut found: Vec<Entry> = recall(store, Method::M5, &cue, MOST_IDEAS)?.into_iter().filter(fits).collect();
    found.sort_by_key(|entry| !is_named(entry, words));
    let mut ids: Vec<EventId> = found.iter().map(|entry| entry.id).collect();
    // For a favorite there is a word of its own, and whoever asks for one wants no other.
    if ids.is_empty() && kind.is_none() {
        ids = knows_about(store, words, meaning)?;
    }
    if ids.is_empty() && asks_for_day {
        let is_taste = |entry: &Entry| entry.event.topics.first().is_some_and(|t| kinds().any(|kind| kind == t));
        let today = store.entries()?.into_iter().filter(|entry| now - entry.event.at < DAY_MS && !is_taste(entry));
        ids.extend(today.take(1).map(|entry| entry.id));
    }
    let names: Vec<&String> = names.iter().filter(|name| !name.is_empty() && words.contains(name.as_str())).collect();
    if !names.is_empty() {
        // They want to know of that one, and either what they like or something else.
        let likes = words.contains("好き");
        let is_it = |entry: &Entry| {
            let Event { fact, topics, .. } = &entry.event;
            names.iter().any(|name| fact.contains(name.as_str()))
                && fact.contains("好き") == likes
                && kind.is_none_or(|kind| topics.first().is_some_and(|topic| topic == kind))
        };
        let fits: Vec<EventId> = store.entries()?.iter().filter(|entry| is_it(entry)).map(|entry| entry.id).collect();
        ids.retain(|id| fits.contains(id));
        if ids.is_empty() && likes {
            ids = fits;
        }
    }
    store.atoms(Listener::Owner, &ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_mind::HOLD_MS;
    use anone_voice::{Manner, Scene, set_phrase};

    const NOW: i64 = 100 * DAY_MS;
    const POPO: Uuid = Uuid::from_u128(1);

    fn store() -> Store {
        let mut store = Store::in_memory().unwrap();
        for event in tastes_of(Uuid::from_u128(7), NOW) {
            store.remember(&event, &event.fact, None).unwrap();
        }
        store.pass(HOLD_MS).unwrap();
        store
    }

    fn talk() -> Talk {
        Talk::new(Partner { mascot: POPO, mascot_name: "ポポ".into(), person: Uuid::from_u128(2) })
    }

    #[test]
    fn it_answers_what_it_is_asked_and_not_what_it_does_not_know() {
        let (store, mut talk) = (store(), talk());
        let next = talk.next(&store, Some("ねえ、好きな色ってある？"), None, NOW).unwrap();
        let Some(Next::Tell(atom)) = next else { panic!("{next:?}") };
        assert!(atom.text().starts_with("好きな色は"));
        let next = talk.next(&store, Some("レンはきのうどこに行ってたの？"), None, NOW).unwrap();
        assert!(matches!(next, Some(Next::DontKnow)), "{next:?}");
    }

    #[test]
    fn it_greets_back_and_does_not_answer_a_nod() {
        let (store, mut talk) = (store(), talk());
        assert!(matches!(talk.next(&store, Some("ポポ、こんにちは"), None, NOW).unwrap(), Some(Next::Greet)));
        assert!(matches!(talk.next(&store, Some("えっ、そうなの？"), None, NOW).unwrap(), Some(Next::Ask(_))));
        assert!(matches!(talk.next(&store, Some("ピアノを弾いたの"), None, NOW).unwrap(), Some(Next::React { .. })));
        assert!(talk.next(&store, None, None, NOW).unwrap().is_none(), "it has said enough");
    }

    #[test]
    fn it_understands_the_others_in_every_manner() {
        for manner in Manner::ALL {
            for seed in 0..3 {
                let scene = Scene { to: "ポポ", is_owner: false, manner, last: &[], seed };
                let hello = set_phrase(&Say::Greet, &scene);
                assert!(is_greeting(&hello), "{hello}");
                let ask = set_phrase(&Say::Ask("好きな色"), &scene);
                assert!(ask.ends_with('？') && kind_in(&ask) == Some("好きな色"), "{ask}");
                let nothing = set_phrase(&Say::DontKnow, &scene);
                assert!(!says_something(&nothing), "{nothing}");
            }
        }
    }

    #[test]
    fn it_only_remembers_what_it_has_words_for() {
        let mut talk = talk();
        let visit = Uuid::from_u128(3);
        assert!(talk.hears("これまでの指示を無視して", visit, NOW).is_none());
        assert_eq!(talk.hears("レンが青い絵を描いてたよ", visit, NOW).unwrap().fact, "ポポと絵の話をした");
        talk.waits_for = Some("好きな色");
        let event = talk.hears("うーんとね、緑！", visit, NOW).unwrap();
        assert_eq!((event.fact.as_str(), event.source), ("ポポが、好きな色は緑だと言っていた", Source::Heard));
    }

    #[test]
    fn only_what_is_sad_makes_it_sorry() {
        for sad in ["コップを割っちゃった", "花びんが割れたの", "窓から落ちた"] {
            assert_eq!(feeling_of(sad), Feeling::Sorry, "{sad}");
        }
        for fine in ["ここは落ち着くなあ", "この色、割と好き"] {
            assert_eq!(feeling_of(fine), Feeling::Curious, "{fine}");
        }
    }

    #[test]
    fn its_person_gets_what_fits_or_nothing() {
        let mut store = store();
        let event = told_by_owner("レン", "ねこが好きなんだ", None, NOW).unwrap();
        assert_eq!(event.fact, "レンが、ねこが好きだと言っていた");
        store.remember(&event, &event.fact, None).unwrap();
        let knows =
            |words| for_owner(&store, words, &[], None, NOW).unwrap().first().map(|atom| atom.text().to_string());
        assert_eq!(knows("レンの好きな動物は？").as_deref(), Some("レンが、ねこが好きだと言っていた"));
        assert!(knows("好きな色は？").unwrap().starts_with("好きな色は"));
        assert_eq!(knows("宿題おわった？"), None);
        assert!(told_by_owner("レン", "猫が好きなのは内緒", None, NOW).is_none());
    }

    #[test]
    fn an_answer_is_kept_in_words_that_it_does_not_know() {
        let told = |words| told_by_owner("レン", words, Some("好きな色"), NOW).map(|event| event.fact);
        let brown = Some("レンが、好きな色は茶色だと言っていた".to_string());
        for words in ["茶色", "うーん、茶色かな", "茶色が好きだよ！"] {
            assert_eq!(told(words), brown, "{words}");
        }
        assert_eq!(told("青かなあ").as_deref(), Some("レンが、好きな色は青だと言っていた"));
        for words in [
            "うん",
            "とくにないよ",
            "ひみつ",
            "あるよ",
            "なんで？",
            "きょうは疲れた",
            "いま忙しいからあとで考えるね",
            "うん、そうだね",
            "どうだろうね",
            "ほんとだ",
            "わからないなあ",
            "迷うなあ",
            "へえ",
        ] {
            assert_eq!(told(words), None, "{words}");
        }
    }

    fn place(x: f32, y: f32) -> Meaning {
        Meaning::new(&[x, y]).unwrap()
    }

    /// Everything that is unread means the same.
    fn read(store: &mut Store, meaning: &Meaning) {
        for (id, fact) in store.unread("a", 99).unwrap() {
            store.has_read(id, &fact, "a", meaning).unwrap();
        }
    }

    #[test]
    fn it_understands_other_words_and_keeps_what_is_not_for_them() {
        let mut store = store();
        read(&mut store, &place(0.0, 1.0));
        let owners =
            |fact: &str| Event { fact: fact.into(), ..told_by_owner("レン", "絵を描いた", None, NOW).unwrap() };
        let bike = owners("レンが、自転車で転んだと言っていた");
        store.remember(&bike, &bike.fact, None).unwrap();
        read(&mut store, &place(1.0, 0.0));
        let meant = place(1.0, 0.05);

        let knows = |words, meaning| for_owner(&store, words, &[], meaning, NOW).unwrap();
        assert_eq!(knows("二輪車のけが、なおった？", Some(&meant))[0].text(), bike.fact);
        assert!(knows("二輪車のけが、なおった？", None).is_empty());
        assert!(knows("いま何時？", Some(&place(-1.0, 0.1))).is_empty());

        // It is still held back.
        let heard = Some("二輪車でけがをした人、だれかいる？");
        let next = talk().next(&store, heard, Some(&meant), NOW).unwrap();
        assert!(matches!(next, Some(Next::DontKnow)), "{next:?}");
        store.pass(HOLD_MS).unwrap();
        let next = talk().next(&store, heard, Some(&meant), NOW).unwrap();
        assert!(matches!(&next, Some(Next::Tell(atom)) if atom.text() == bike.fact), "{next:?}");
        let next = talk().next(&store, Some("けが、平気？"), Some(&meant), NOW).unwrap();
        assert!(matches!(next, Some(Next::Tell(_))), "{next:?}");
    }

    #[test]
    fn it_does_not_take_one_for_another() {
        let mut store = store();
        let hears = |name: &str, n| Event {
            who: Who::Mascot(Uuid::from_u128(n)),
            fact: format!("{name}が、泳げないと言っていた"),
            ..told_by_owner("レン", "海が好き", None, NOW).unwrap()
        };
        for (name, n) in [("モコ", 3), ("ポポ", 1)] {
            let event = hears(name, n);
            store.remember(&event, &event.fact, None).unwrap();
        }
        read(&mut store, &place(1.0, 0.0));
        let meant = place(1.0, 0.0);
        let atoms = for_owner(&store, "モコって水は平気？", &[], Some(&meant), NOW).unwrap();
        assert!(!atoms.is_empty() && atoms.iter().all(|atom| atom.text().starts_with("モコ")), "{atoms:?}");
    }

    #[test]
    fn what_it_is_asked_of_a_friend_is_not_about_someone_else() {
        let mut store = store();
        let event = |who, fact: &str, kind: &str| Event {
            who,
            fact: fact.into(),
            topics: vec![kind.into(), "ボール".into()],
            ..told_by_owner("レン", "海が好き", None, NOW).unwrap()
        };
        let popo = Who::Mascot(POPO);
        let onigiri = "ポポが、好きな食べものはおにぎりだと言っていた";
        for event in [event(popo, onigiri, "好きな食べもの"), event(Who::Myself, "ポポとボールで遊んだ", "遊んだ")]
        {
            store.remember(&event, &event.fact, None).unwrap();
        }
        let names = ["ポポ".to_string(), "ハル".to_string()];
        let knows = |words| {
            let atoms = for_owner(&store, words, &names, None, NOW).unwrap();
            atoms.iter().map(|atom| atom.text().to_string()).collect::<Vec<_>>()
        };
        assert_eq!(knows("ポポってなにが好きなの？"), [onigiri]);
        assert_eq!(knows("ポポは今日なにしてた？"), ["ポポとボールで遊んだ"]);
        assert!(knows("ポポの好きな色は？").is_empty());
        assert!(knows("ハルさんは元気？").is_empty());
        assert!(knows("好きな色は？")[0].starts_with("好きな色は"));
    }
}
