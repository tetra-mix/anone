//! The part that reads. It looks whether everything is still fine before each thing it reads, and after the last.

use crate::{
    apps::may_be_private,
    extract,
    eyes::{Clear, Eyes, Refusal},
    permits::{Permits, Target},
    picture::Judge,
};
use anone_mind::{is_sensitive, model::Stop, sight::Sight};
use std::{
    collections::HashSet,
    hash::{BuildHasher, RandomState},
};

/// Titles that it has read, in a form that nobody can read back. They are only kept while the app runs.
#[derive(Clone, Default)]
pub(crate) struct Titles {
    known: HashSet<u64>,
    state: RandomState,
}

impl Titles {
    fn mark(&self, target: &Target, title: &str) -> u64 {
        let window = &target.window;
        self.state.hash_one((window.id, window.process, window.started, title))
    }

    pub(crate) fn add(&mut self, mark: u64) {
        self.known.insert(mark);
    }
}

/// One look at one window. Only an [`Observer`](crate::Observer) gives these out, once its sign has been there for long enough.
pub struct Job {
    pub(crate) turn: u64,
    pub(crate) target: Target,
    pub(crate) permits: Permits,
    pub(crate) stop: Stop,
    pub(crate) titles: Titles,
}

/// What came of a job. It says nothing itself: only the observer that gave the job out opens it.
pub struct Answer {
    pub(crate) turn: u64,
    pub(crate) result: Result<Seen, Refusal>,
}

pub(crate) struct Seen {
    /// None when it could not make anything of it, or has seen that before.
    pub(crate) sight: Option<Sight>,
    pub(crate) mark: Option<u64>,
}

impl Job {
    /// It can take seconds. Without a judge only the title is read.
    pub fn run(self, eyes: &mut dyn Eyes, judge: Option<&mut dyn Judge>) -> Answer {
        Answer { turn: self.turn, result: self.look(eyes, judge) }
    }

    fn look(&self, eyes: &mut dyn Eyes, judge: Option<&mut dyn Judge>) -> Result<Seen, Refusal> {
        let clear = self.check(eyes)?;
        let title = eyes.title(clear)?;
        self.check(eyes)?;
        let app = &self.target.window.app;
        if may_be_private(app, title.as_deref()) {
            return Err(Refusal::PrivateWindow);
        }
        let mark = title.as_deref().map(|title| self.titles.mark(&self.target, title));
        if mark.is_some_and(|mark| self.titles.known.contains(&mark)) {
            return Ok(Seen { sight: None, mark });
        }
        let sight = extract::from_title(app, title.as_deref());
        // Where the title is nobody's business, the rest is not either.
        let is_fine = !title.as_deref().is_some_and(is_sensitive);
        let could_say_more = sight.as_ref().is_none_or(Sight::could_show);
        let Some(judge) = judge.filter(|_| is_fine && could_say_more) else { return Ok(Seen { sight, mark }) };
        // First, so that the picture is there for as short as possible.
        if !judge.ready() {
            return Ok(Seen { sight, mark });
        }
        let clear = self.check(eyes)?;
        let motif = match eyes.picture(clear) {
            Ok(picture) => judge.judge(&picture),
            Err(Refusal::Unreadable) => None,
            Err(why) => return Err(why),
        };
        self.check(eyes)?;
        let sight = match motif {
            Some(motif) => Some(sight.unwrap_or_else(Sight::of_something).showing(motif)),
            None => sight,
        };
        // Something else may be on it the next time, under the same title.
        Ok(Seen { sight, mark: None })
    }

    fn check(&self, eyes: &mut dyn Eyes) -> Result<Clear, Refusal> {
        let now = eyes.now();
        if now.is_locked != Some(false) {
            return Err(Refusal::Locked);
        }
        if now.types_secret != Some(false) {
            return Err(Refusal::Secret);
        }
        let window = now.front.filter(|front| front.is_same(&self.target.window)).ok_or(Refusal::Changed)?;
        // Last, because the person may have said so while the system was asked.
        if !self.permits.still_allow(&self.target) {
            return Err(Refusal::NotAllowed);
        }
        if self.stop.is_stopped() {
            return Err(Refusal::Stopped);
        }
        Ok(Clear::new(window))
    }
}
