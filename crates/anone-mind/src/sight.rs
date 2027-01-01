//! What a mascot gets out of a window that it may look at. How to look is up to `anone-sense`. Nothing that was written there gets
//! further than this, except for one short name.

use crate::{
    event::{Event, Feeling, Kind, Source, Who},
    words::{is_sensitive, one_line},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Activity {
    Draws,
    Writes,
    Listens,
    Watches,
    Plays,
    LooksUp,
    Makes,
    Unknown,
}

/// What a text is about. It is always one of these, and never words that stood somewhere. What people would rather keep to themselves, such
/// as their health or their money, is not among them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    Programming,
    Devices,
    Ai,
    Travel,
    Cooking,
    Shopping,
    Music,
    Films,
    Comics,
    Games,
    Sports,
    Animals,
    Garden,
    Vehicles,
    History,
    Science,
    Maths,
    Languages,
    Books,
    Fashion,
    Home,
    Design,
    Pictures,
    Weather,
    Plans,
    Figures,
}

impl Topic {
    pub const ALL: [Self; 26] = [
        Self::Programming,
        Self::Devices,
        Self::Ai,
        Self::Travel,
        Self::Cooking,
        Self::Shopping,
        Self::Music,
        Self::Films,
        Self::Comics,
        Self::Games,
        Self::Sports,
        Self::Animals,
        Self::Garden,
        Self::Vehicles,
        Self::History,
        Self::Science,
        Self::Maths,
        Self::Languages,
        Self::Books,
        Self::Fashion,
        Self::Home,
        Self::Design,
        Self::Pictures,
        Self::Weather,
        Self::Plans,
        Self::Figures,
    ];

    pub fn word(self) -> &'static str {
        match self {
            Self::Programming => "プログラミング",
            Self::Devices => "パソコンやスマホ",
            Self::Ai => "AI",
            Self::Travel => "旅行",
            Self::Cooking => "料理",
            Self::Shopping => "買い物",
            Self::Music => "音楽",
            Self::Films => "映画やドラマ",
            Self::Comics => "アニメや漫画",
            Self::Games => "ゲーム",
            Self::Sports => "スポーツ",
            Self::Animals => "動物",
            Self::Garden => "花や庭",
            Self::Vehicles => "乗り物",
            Self::History => "歴史",
            Self::Science => "科学",
            Self::Maths => "数学",
            Self::Languages => "外国語",
            Self::Books => "本",
            Self::Fashion => "服やおしゃれ",
            Self::Home => "家やインテリア",
            Self::Design => "デザイン",
            Self::Pictures => "絵や写真",
            Self::Weather => "天気",
            Self::Plans => "予定",
            Self::Figures => "表や数字",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sureness {
    /// It was written there.
    Read,
    /// A model says that it looks like it.
    Guessed,
}

#[derive(Clone, PartialEq)]
pub struct Sight {
    pub activity: Activity,
    /// The name of a work, a song or a game, or what it is about.
    subject: Option<String>,
    topic: Option<Topic>,
    pub sure: Sureness,
}

const LONGEST_SUBJECT: usize = 20;

impl Sight {
    /// Leaves out a subject that is too long for a name, or nobody's business.
    pub fn new(activity: Activity, subject: Option<&str>, sure: Sureness) -> Self {
        let subject = subject.map(|subject| one_line(subject, LONGEST_SUBJECT + 1)).filter(|subject| {
            !subject.is_empty() && subject.chars().count() <= LONGEST_SUBJECT && !is_sensitive(subject)
        });
        Self { activity, subject, topic: None, sure }
    }

    /// Nobody knows what the person is doing there.
    pub fn of_something() -> Self {
        Self::new(Activity::Unknown, None, Sureness::Guessed)
    }

    /// Whether it would say more with what the text is about.
    pub fn could_be_about(&self) -> bool {
        self.subject.is_none() && !matches!(self.activity, Activity::Listens | Activity::Plays)
    }

    /// With what the text is about, as far as a model can tell. It is a guess, then. One that has a name stays as it is, because the
    /// name says more, and may be told.
    pub fn about(self, topic: Topic) -> Self {
        if !self.could_be_about() {
            return self;
        }
        Self { topic: Some(topic), sure: Sureness::Guessed, ..self }
    }

    pub fn subject(&self) -> Option<&str> {
        self.subject.as_deref()
    }

    /// None when there is nothing to remember.
    pub fn event(&self, owner: &str, at: i64) -> Option<Event> {
        let (does, topic) = match self.activity {
            Activity::Draws => ("絵を描いていた", "絵"),
            Activity::Writes => ("文章を書いていた", "文章"),
            Activity::Listens => ("音楽を聴いていた", "音楽"),
            Activity::Watches => ("動画を見ていた", "動画"),
            Activity::Plays => ("ゲームをしていた", "ゲーム"),
            Activity::LooksUp => ("調べものをしていた", "調べもの"),
            Activity::Makes => ("なにか作っていた", "作るもの"),
            Activity::Unknown => ("", "画面"),
        };
        let guess = self.topic.map(Topic::word);
        let name = self.subject().map(|subject| format!("「{subject}」の"));
        let about = name.or_else(|| Some(format!("{}の", guess?))).unwrap_or_default();
        let seems = if self.sure == Sureness::Guessed { "みたいだった" } else { "" };
        let fact = match self.activity {
            // What it was about is all that can be said.
            Activity::Unknown if self.topic.is_none() => return None,
            Activity::Unknown => format!("{owner}が{about}ことを見ていた{seems}"),
            Activity::Makes if self.topic.is_some() => format!("{owner}が{about}なにかを作っていた{seems}"),
            Activity::LooksUp if self.topic.is_some() => format!("{owner}が{about}ことを調べていた{seems}"),
            _ => format!("{owner}が{about}{does}{seems}"),
        };
        Some(Event {
            at,
            kind: Kind::Seen,
            source: Source::Seen,
            who: Who::Owner,
            fact,
            topics: [Some(topic.to_string()), self.subject.clone(), guess.map(Into::into)]
                .into_iter()
                .flatten()
                .collect(),
            feeling: Feeling::Curious,
            peer: None,
            visit: None,
            from: vec![],
        })
    }
}
