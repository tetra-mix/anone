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
    pub sure: Sureness,
}

const LONGEST_SUBJECT: usize = 20;

impl Sight {
    /// Leaves out a subject that is too long for a name, or nobody's business.
    pub fn new(activity: Activity, subject: Option<&str>, sure: Sureness) -> Self {
        let subject = subject.map(|subject| one_line(subject, LONGEST_SUBJECT + 1)).filter(|subject| {
            !subject.is_empty() && subject.chars().count() <= LONGEST_SUBJECT && !is_sensitive(subject)
        });
        Self { activity, subject, sure }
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
            Activity::Unknown => return None,
        };
        let about = self.subject().map(|subject| format!("「{subject}」の")).unwrap_or_default();
        let seems = if self.sure == Sureness::Guessed { "みたいだった" } else { "" };
        Some(Event {
            at,
            kind: Kind::Seen,
            source: Source::Seen,
            who: Who::Owner,
            fact: format!("{owner}が{about}{does}{seems}"),
            topics: [Some(topic.to_string()), self.subject.clone()].into_iter().flatten().collect(),
            feeling: Feeling::Curious,
            peer: None,
            visit: None,
            from: vec![],
        })
    }
}
