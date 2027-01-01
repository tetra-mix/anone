use std::fmt;
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EventId(pub i64);

/// How a mascot knows of something.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// In a window that the person lets it look at.
    Seen,
    /// The person has told it.
    Owner,
    /// It has done that itself.
    Did,
    /// From another mascot, or from the person where it was a guest. It never goes on to anyone but its own person.
    Heard,
}

/// Whom it is about. Mascots must not take what someone else has done for their own.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Who {
    Owner,
    Myself,
    Mascot(Uuid),
    /// The person that another mascot lives with.
    Friend(Uuid),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Feeling {
    Glad,
    Fun,
    Curious,
    Lonely,
    Sorry,
    #[default]
    Calm,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Seen,
    Talked,
    Played,
    Visited,
    Hosted,
    Quarrelled,
    MadeUp,
    Liked,
    Refused,
    Rested,
    /// A thing, see things.rs.
    Got,
    /// One of them, to a guest.
    Gave,
}

/// Something that has happened. It never changes. What turns out to be wrong is made void, and a new one takes its place.
#[derive(Clone, PartialEq)]
pub struct Event {
    pub at: i64,
    pub kind: Kind,
    pub source: Source,
    pub who: Who,
    /// One sentence, written by the app from what it knows to be so, and never by a model.
    pub fact: String,
    /// What it is about, for finding it again. At most four.
    pub topics: Vec<String>,
    pub feeling: Feeling,
    /// The mascot that it has to do with.
    pub peer: Option<Uuid>,
    pub visit: Option<Uuid>,
    /// What it comes from, if it was not seen or done directly.
    pub from: Vec<EventId>,
}

/// Logs and crash reports get this, so it says nothing of what has happened.
impl fmt::Debug for Event {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Event").field("kind", &self.kind).field("source", &self.source).finish_non_exhaustive()
    }
}

macro_rules! names {
    ($type:ty { $($value:ident = $name:literal),* $(,)? }) => {
        impl $type {
            pub(crate) fn name(self) -> &'static str {
                match self { $(Self::$value => $name),* }
            }
            #[allow(dead_code, reason = "some are only written")]
            pub(crate) fn named(name: &str) -> Option<Self> {
                match name { $($name => Some(Self::$value),)* _ => None }
            }
        }
    };
}
pub(crate) use names;

names!(Source { Seen = "seen", Owner = "owner", Did = "did", Heard = "heard" });
names!(Feeling { Glad = "glad", Fun = "fun", Curious = "curious", Lonely = "lonely", Sorry = "sorry", Calm = "calm" });
names!(Kind {
    Seen = "seen",
    Talked = "talked",
    Played = "played",
    Visited = "visited",
    Hosted = "hosted",
    Quarrelled = "quarrelled",
    MadeUp = "made_up",
    Liked = "liked",
    Refused = "refused",
    Rested = "rested",
    Got = "got",
    Gave = "gave",
});

impl Who {
    pub(crate) fn store(self) -> String {
        match self {
            Self::Owner => "owner".into(),
            Self::Myself => "myself".into(),
            Self::Mascot(id) => format!("mascot:{id}"),
            Self::Friend(id) => format!("friend:{id}"),
        }
    }

    pub(crate) fn load(text: &str) -> Option<Self> {
        match text.split_once(':') {
            None if text == "owner" => Some(Self::Owner),
            None if text == "myself" => Some(Self::Myself),
            Some(("mascot", id)) => id.parse().ok().map(Self::Mascot),
            Some(("friend", id)) => id.parse().ok().map(Self::Friend),
            _ => None,
        }
    }
}
