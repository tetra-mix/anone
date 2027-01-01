//! What may be told, and to whom. Nothing in here asks a model. What goes out of this PC has to be a [`Released`], and there is
//! no other way to get one.

use crate::{
    event::{Event, EventId, Feeling, Source, Who},
    store::{Error, Store},
    words::{adds_nothing, is_sensitive},
};
use std::{collections::HashMap, fmt};
use uuid::Uuid;

/// For how long the person can look at something new in the diary before it may be told.
pub const HOLD_MS: i64 = 10 * 60_000;
const LONGEST_WORDS: usize = 120;

/// It goes up whenever something is taken back. What was prepared before that no longer counts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Epoch(pub u64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Share {
    /// Nobody has looked at yet what kind of thing it is.
    Unknown,
    /// In the diary, and not to be told for so much longer. Only the time that the app runs counts.
    Held {
        left_ms: i64,
    },
    Shareable,
    /// The person does not want it told. They can take that back.
    Blocked,
    /// It is a secret, or nobody's business. Nothing makes that undone.
    Private,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Listener {
    /// The person that the mascot lives with.
    Owner,
    /// A friend: both their mascot and themselves.
    Friend(Uuid),
}

/// Something that may be told to one listener, as it stood when it was looked up. Only the policy makes these.
#[derive(Clone, PartialEq)]
pub struct Atom {
    event: EventId,
    revision: u32,
    epoch: Epoch,
    listener: Listener,
    text: String,
    who: Who,
    feeling: Feeling,
}

/// Words on their way out.
#[derive(Clone)]
pub struct Draft {
    pub text: String,
    pub atoms: Vec<Atom>,
    /// What the other one has just said, and the names of those who are there. That is no news to them.
    pub known: Vec<String>,
    pub epoch: Epoch,
}

/// Who is together right now, as far as the app knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Together {
    pub visit: Uuid,
    pub friend: Uuid,
}

/// Words that may go to one friend, in one visit, once.
pub struct Released {
    text: String,
    to: Together,
    events: Vec<EventId>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("something was taken back since")]
    Outdated,
    #[error("the person does not want anything told")]
    Off,
    #[error("it is not for them")]
    NotForThem,
    #[error("they are not together any more")]
    Apart,
    #[error("it says more than it may")]
    SaysMore,
    #[error("the store could not be read")]
    Unreadable,
}

impl Atom {
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn event(&self) -> EventId {
        self.event
    }

    /// For finding the right words, and for checking them. It does not go anywhere else.
    pub fn who(&self) -> Who {
        self.who
    }

    /// As with `who`.
    pub fn feeling(&self) -> Feeling {
        self.feeling
    }
}

impl Released {
    pub fn to(&self) -> Together {
        self.to
    }

    pub fn events(&self) -> &[EventId] {
        &self.events
    }

    pub(crate) fn into_text(self) -> String {
        self.text
    }
}

impl fmt::Debug for Atom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Atom({:?})", self.event)
    }
}

impl fmt::Debug for Draft {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Draft({:?})", self.atoms)
    }
}

impl fmt::Debug for Released {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Released({:?})", self.events)
    }
}

impl Share {
    pub(crate) fn store(self) -> (&'static str, i64) {
        match self {
            Self::Unknown => ("unknown", 0),
            Self::Held { left_ms } => ("held", left_ms),
            Self::Shareable => ("shareable", 0),
            Self::Blocked => ("blocked", 0),
            Self::Private => ("private", 0),
        }
    }

    /// What nobody can read is not told.
    pub(crate) fn load(name: &str, left_ms: i64) -> Self {
        match name {
            "held" => Self::Held { left_ms },
            "shareable" => Self::Shareable,
            "blocked" => Self::Blocked,
            "private" => Self::Private,
            _ => Self::Unknown,
        }
    }
}

impl Store {
    /// Those of `events` that this listener may hear of. An event counts as no better than the worst of what it comes from.
    pub fn atoms(&self, listener: Listener, events: &[EventId]) -> Result<Vec<Atom>, Error> {
        let epoch = self.epoch()?;
        if matches!(listener, Listener::Friend(_)) && !self.shares()? {
            return Ok(Vec::new());
        }
        let mut atoms = Vec::new();
        for &event in events {
            if !self.may_hear(listener, event)? {
                continue;
            }
            if let Some(entry) = self.entry(event)? {
                let Event { who, feeling, fact: text, .. } = entry.event;
                atoms.push(Atom { event, revision: entry.revision, epoch, listener, text, who, feeling });
            }
        }
        Ok(atoms)
    }

    fn may_hear(&self, listener: Listener, event: EventId) -> Result<bool, Error> {
        for id in self.with_origins(event)? {
            let Some(entry) = self.entry(id)? else { return Ok(false) };
            let is_fine = match listener {
                // It does not come up with what the person has crossed out. In the diary it can still be read.
                Listener::Owner => entry.share != Share::Blocked,
                Listener::Friend(_) => entry.share == Share::Shareable && entry.event.source != Source::Heard,
            };
            if !is_fine {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// The last look before something goes out. `now` is who is together at this very moment, and `is_friend` whether they are
    /// still friends. Call it right before sending, and send what it returns at once.
    pub fn release(&self, draft: Draft, now: Option<Together>, is_friend: bool) -> Result<Released, Refusal> {
        let to = now.filter(|_| is_friend).ok_or(Refusal::Apart)?;
        let unreadable = |_| Refusal::Unreadable;
        if !self.shares().map_err(unreadable)? {
            return Err(Refusal::Off);
        }
        let epoch = self.epoch().map_err(unreadable)?;
        if draft.epoch != epoch {
            return Err(Refusal::Outdated);
        }
        for atom in &draft.atoms {
            if atom.listener != Listener::Friend(to.friend) {
                return Err(Refusal::NotForThem);
            }
            let revision = self.entry(atom.event).map_err(unreadable)?.map(|entry| entry.revision);
            if atom.epoch != epoch || revision != Some(atom.revision) {
                return Err(Refusal::Outdated);
            }
            if !self.may_hear(atom.listener, atom.event).map_err(unreadable)? {
                return Err(Refusal::NotForThem);
            }
        }
        let known: Vec<&str> =
            draft.atoms.iter().map(Atom::text).chain(draft.known.iter().map(String::as_str)).collect();
        let fits = !draft.text.trim().is_empty() && draft.text.chars().count() <= LONGEST_WORDS;
        if !fits || is_sensitive(&draft.text) || !adds_nothing(&draft.text, &known) {
            return Err(Refusal::SaysMore);
        }
        Ok(Released { text: draft.text, to, events: draft.atoms.iter().map(|atom| atom.event).collect() })
    }

    /// Lets the time go by in which the person can look at what is new. Says how many may be told from now on.
    pub fn pass(&mut self, ms: i64) -> Result<usize, Error> {
        let held: HashMap<EventId, i64> = self.held()?;
        let mut free = 0;
        for (event, left) in held {
            let left_ms = left - ms.max(0);
            free += usize::from(left_ms <= 0);
            self.put_share(event, if left_ms > 0 { Share::Held { left_ms } } else { Share::Shareable })?;
        }
        Ok(free)
    }

    /// The person crosses something out, or takes that back. Whatever is private stays so.
    pub fn block(&mut self, event: EventId, on: bool) -> Result<(), Error> {
        let next = match (self.entry(event)?.map(|entry| entry.share), on) {
            (Some(Share::Private | Share::Blocked), true) | (None, _) => return Ok(()),
            (Some(_), true) => Share::Blocked,
            (Some(Share::Blocked), false) => Share::Held { left_ms: HOLD_MS },
            (Some(_), false) => return Ok(()),
        };
        self.put_share(event, next)?;
        self.take_back()
    }

    /// A secret, now or after the fact.
    pub fn keep(&mut self, event: EventId) -> Result<(), Error> {
        self.put_share(event, Share::Private)?;
        self.take_back()
    }

    /// Whether anything is told to friends at all. It starts out off, until the person has been told what it means.
    pub fn set_shares(&mut self, on: bool) -> Result<(), Error> {
        self.set("shares", u64::from(on))?;
        self.take_back()
    }

    /// Whether the person has still to say which it is to be.
    pub fn asks_to_share(&self) -> Result<bool, Error> {
        Ok(!self.has("shares")?)
    }

    pub fn shares(&self) -> Result<bool, Error> {
        Ok(self.get("shares")? == 1)
    }

    pub fn epoch(&self) -> Result<Epoch, Error> {
        Ok(Epoch(self.get("epoch")?))
    }

    /// Nothing that was prepared so far may go out. Call it also when a friendship or a visit ends.
    pub fn take_back(&mut self) -> Result<(), Error> {
        let Epoch(epoch) = self.epoch()?;
        self.set("epoch", epoch + 1)
    }
}
