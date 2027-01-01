//! The part that reads. It looks whether everything is still fine before each thing it reads, and after the last.

use crate::{
    apps::{is_browser, is_private_window},
    extract,
    eyes::{Clear, Eyes, Refusal},
    permits::{Permits, Target},
    tree,
};
use anone_mind::{
    model::{Model, Stop},
    sight::Sight,
};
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
    /// It can take seconds. Without a model only the title is read, because nothing would come of the rest.
    pub fn run(self, eyes: &mut dyn Eyes, model: Option<&mut dyn Model>) -> Answer {
        Answer { turn: self.turn, result: self.look(eyes, model) }
    }

    fn look(&self, eyes: &mut dyn Eyes, model: Option<&mut dyn Model>) -> Result<Seen, Refusal> {
        let clear = self.check(eyes)?;
        let title = eyes.title(clear)?;
        let clear = self.check(eyes)?;
        let app = &self.target.window.app;
        if is_browser(app) && title.as_deref().is_none_or(is_private_window) {
            return Err(Refusal::PrivateWindow);
        }
        let mark = title.as_deref().map(|title| self.titles.mark(&self.target, title));
        if mark.is_some_and(|mark| self.titles.known.contains(&mark)) {
            return Ok(Seen { sight: None, mark });
        }
        let sight = match (extract::from_title(app, title.as_deref()), model) {
            (None, Some(model)) => {
                let content = eyes.content(clear)?;
                let text = tree::read(&*content, &self.stop).ok_or(Refusal::Stopped)?;
                drop(content);
                self.check(eyes)?;
                extract::from_text(&text, model, &self.stop)
            }
            (sight, _) => sight,
        };
        self.check(eyes)?;
        Ok(Seen { sight, mark })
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
