//! How a mascot begins to talk with its person, without being asked. No model has a part in that: these lines are short, there are many
//! of them, and every one has to be right.

use crate::{
    Say, Scene,
    check::MOST,
    say::{fact_for, is_verb, set_phrase},
    tone::Manner,
};
use anone_mind::Atom;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hello {
    Morning,
    Day,
    Evening,
    /// They were away for a while.
    Back,
}

/// A question, without what its end depends on the manner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Question {
    /// It ends with a plain verb, and yes or no is an answer.
    Whether(&'static str),
    /// It asks who, what or where, and ends with a plain verb or with な.
    What(&'static str),
}

/// What it begins with.
pub enum Open {
    Hello(Hello),
    /// One of the things that there is to like, such as 好きな色.
    Favorite(&'static str),
    Question(Question),
    /// Something that it asks itself. It ends with a plain verb or with な.
    Wonders(&'static str),
    /// What goes through its mind.
    Thinks(&'static str),
    /// What it would like to do. It ends with たい.
    Wishes(String),
    /// How it is right now, which they can see themselves.
    Notices(&'static str),
    HasLookedRound,
    Tells(Atom),
    /// They know of it themselves. `asks`: how that went on.
    Recalls {
        atom: Atom,
        asks: bool,
    },
    /// It was asked to be quiet, or not to be any more.
    Hushes,
    SpeaksAgain,
}

pub fn open(what: &Open, scene: &Scene) -> String {
    let manner = scene.manner;
    let did = |fact: &str| manner.tell(fact, true, false, None, MOST);
    match what {
        Open::Hello(hello) => manner.welcomes(*hello).into(),
        Open::Favorite(kind) => set_phrase(&Say::Ask(kind), scene),
        Open::Question(question) => manner.questions(*question),
        Open::Wonders(what) => manner.wonders(what),
        Open::Thinks(of) => did(&format!("{of}のこと考えてた")),
        Open::Wishes(what) => manner.wishes(what),
        Open::Notices(what) => manner.tell(what, false, true, None, MOST),
        Open::HasLookedRound => did("画面のあちこちを見てた"),
        Open::Tells(atom) => set_phrase(&Say::Tell(atom), scene),
        Open::Recalls { atom, asks } => {
            let (fact, is_shared) = fact_for(atom, scene);
            let fact = crate::check::spoken(&fact);
            let told = manner.tell(&fact, is_verb(&fact), is_shared, None, usize::MAX);
            let asks = if *asks { manner.asks_how_it_went() } else { "" };
            let stop = if asks.is_empty() || told.ends_with('！') { "" } else { "。" };
            format!("{}{told}{stop}{asks}", manner.remembers())
        }
        Open::Hushes => manner.hushes().into(),
        Open::SpeaksAgain => manner.speaks_again().into(),
    }
}

impl Manner {
    fn welcomes(self, hello: Hello) -> &'static str {
        use Hello::*;
        match (self, hello) {
            (Self::Gentle, Morning) => "おはよう",
            (Self::Gentle, Day) => "やっほー、来たね",
            (Self::Gentle, Evening) => "こんばんは",
            (Self::Gentle, Back) => "おかえり",
            (Self::Lively, Morning) => "おはよう！",
            (Self::Lively, Day) => "あ、来た！やっほー！",
            (Self::Lively, Evening) => "こんばんは！",
            (Self::Lively, Back) => "おかえり！",
            (Self::Shy, Morning) => "…おはよう",
            (Self::Shy, Day) => "…あ、来た",
            (Self::Shy, Evening) => "…こんばんは",
            (Self::Shy, Back) => "…おかえり",
            (Self::Easygoing, Morning) => "おはよお",
            (Self::Easygoing, Day) => "あ、来たねえ",
            (Self::Easygoing, Evening) => "こんばんはあ",
            (Self::Easygoing, Back) => "おかえりい",
            (Self::Blunt, Morning) => "おはよう",
            (Self::Blunt, Day) => "お、来たな",
            (Self::Blunt, Evening) => "よう、こんばんは",
            (Self::Blunt, Back) => "おう、おかえり",
            (Self::Kansai, Morning) => "おはようさん",
            (Self::Kansai, Day) => "お、来た来た",
            (Self::Kansai, Evening) => "こんばんは",
            (Self::Kansai, Back) => "おかえりい",
        }
    }

    fn questions(self, question: Question) -> String {
        let (before, whether, what) = match self {
            Self::Gentle => ("ねえ、", "？", "の？"),
            Self::Lively => ("ねえねえ、", "？", "の？"),
            Self::Shy => ("…", "…？", "の…？"),
            Self::Easygoing => ("ねえねえ、", "かなあ？", "のお？"),
            Self::Blunt => ("なあ、", "か？", "んだ？"),
            Self::Kansai => ("なあ、", "？", "ん？"),
        };
        match question {
            Question::Whether(asks) => format!("{before}{asks}{whether}"),
            Question::What(asks) => format!("{before}{asks}{what}"),
        }
    }

    fn wonders(self, what: &str) -> String {
        let (before, end) = match self {
            Self::Gentle => ("", "のかな"),
            Self::Lively => ("ねえ、", "のかな！"),
            Self::Shy => ("…", "のかな"),
            Self::Easygoing => ("", "のかなあ"),
            Self::Blunt => ("", "んだろうか"),
            Self::Kansai => ("", "んやろか"),
        };
        format!("{before}{what}{end}")
    }

    fn wishes(self, what: &str) -> String {
        match self {
            Self::Gentle | Self::Easygoing => format!("{what}なあ"),
            Self::Lively => format!("{what}なあ！"),
            Self::Shy => format!("…{what}な"),
            Self::Blunt => format!("{what}な"),
            Self::Kansai => format!("{what}わあ"),
        }
    }

    fn remembers(self) -> &'static str {
        match self {
            Self::Gentle | Self::Kansai => "そういえば、",
            Self::Lively => "そういえばさ、",
            Self::Shy => "…そういえば、",
            Self::Easygoing => "そういえばねえ、",
            Self::Blunt => "そういや、",
        }
    }

    fn asks_how_it_went(self) -> &'static str {
        match self {
            Self::Gentle | Self::Lively | Self::Blunt => "どうなった？",
            Self::Shy => "どうなった…？",
            Self::Easygoing => "どうなったのお？",
            Self::Kansai => "どうなったん？",
        }
    }

    fn hushes(self) -> &'static str {
        match self {
            Self::Gentle => "わかった、静かにしてるね",
            Self::Lively => "わかった！静かにしてるね！",
            Self::Shy => "…うん、静かにしてる",
            Self::Easygoing => "わかったあ。静かにしてるねえ",
            Self::Blunt => "わかった。静かにしてる",
            Self::Kansai => "わかった、静かにしとくわ",
        }
    }

    fn speaks_again(self) -> &'static str {
        match self {
            Self::Gentle => "うん、わかった",
            Self::Lively => "やった！わかった！",
            Self::Shy => "…うん",
            Self::Easygoing => "うん、わかったあ",
            Self::Blunt => "おう、わかった",
            Self::Kansai => "うん、ほなしゃべるわ",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_question_is_one_in_every_manner() {
        let say = |manner, what| open(&what, &Scene { to: "レン", is_owner: true, manner, last: &[], seed: 0 });
        for manner in Manner::ALL {
            for question in [Question::Whether("お昼はもう食べた"), Question::What("朝と夜、どっちが好きな")]
            {
                let line = say(manner, Open::Question(question));
                assert!(line.ends_with('？'), "{line}");
            }
        }
        assert_eq!(say(Manner::Kansai, Open::Question(Question::What("いまなにしてる"))), "なあ、いまなにしてるん？");
        assert_eq!(say(Manner::Blunt, Open::Wonders("夢はどこから来る")), "夢はどこから来るんだろうか");
        assert_eq!(say(Manner::Gentle, Open::Thinks("プリン")), "プリンのこと考えてたよ");
    }
}
