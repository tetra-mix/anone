//! The order in which it goes about looking: it walks there, shows what it is about to do, waits, looks once. At any time it can be
//! stopped, and then nothing is left.

use crate::{
    eyes::{Refusal, WindowRef},
    job::{Answer, Job, Titles},
    permits::{Permits, Target},
};
use anone_mind::{
    Error, Event, EventId, Store,
    model::Stop,
    sight::{Sight, Sureness},
};
use std::time::{Duration, Instant};

/// For how long it shows that it is about to look. The person has that long to stop it before anything is read.
pub const CUE: Duration = Duration::from_secs(2);
/// Someone has to be at it for this long before it gets curious.
const SETTLED: Duration = Duration::from_secs(3 * 60);
const BETWEEN: Duration = Duration::from_secs(30 * 60);
const MOST_A_DAY: u32 = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Idle,
    /// It walks to the edge of the window.
    Approach,
    /// The lens is out and the window glows. Nothing is read yet.
    Cue,
    /// The lens is still out.
    Look,
}

enum State {
    Idle,
    Approach,
    Cue { since: Instant },
    Look,
}

/// Something that it has seen, and that is to go into the diary.
pub struct Found(Sight);

impl Found {
    pub fn event(&self, owner: &str, at: i64) -> Option<Event> {
        self.0.event(owner, at)
    }

    /// Writes it down. What was only guessed is never told to friends.
    pub fn remember(self, store: &mut Store, owner: &str, at: i64) -> Result<Option<EventId>, Error> {
        let Some(event) = self.event(owner, at) else { return Ok(None) };
        let id = match self.0.sure {
            Sureness::Read => store.remember(&event, &event.fact, None)?,
            Sureness::Guessed => store.remember_private(&event, &event.fact)?,
        };
        Ok(Some(id))
    }
}

pub struct Observer {
    permits: Permits,
    state: State,
    target: Option<Target>,
    /// Goes up with every look, so that a late answer to an earlier one is known for what it is.
    turn: u64,
    stop: Stop,
    titles: Titles,
    /// The window that the person is at, and since when.
    at: Option<(WindowRef, Instant)>,
    last: Option<Instant>,
    /// A day, and how often it has set out on it.
    day: (i64, u32),
    has_guest: bool,
    /// How many times as fast its days go by.
    haste: u32,
}

impl Observer {
    pub fn new(permits: Permits) -> Self {
        Self {
            permits,
            state: State::Idle,
            target: None,
            turn: 0,
            stop: Stop::default(),
            titles: Titles::default(),
            at: None,
            last: None,
            day: (0, 0),
            has_guest: false,
            haste: 1,
        }
    }

    /// To try things out. For how long it shows that it is about to look stays the same.
    pub fn hurried(self, haste: u32) -> Self {
        Self { haste: haste.max(1), ..self }
    }

    pub fn stage(&self) -> Stage {
        match self.state {
            State::Idle => Stage::Idle,
            State::Approach => Stage::Approach,
            State::Cue { .. } => Stage::Cue,
            State::Look => Stage::Look,
        }
    }

    /// The window that it is going to, or looks at.
    pub fn target(&self) -> Option<&WindowRef> {
        self.target.as_ref().map(Target::window)
    }

    /// Tells it how things are, about once a second. Says why, if that has just put an end to what it was doing.
    pub fn notice(&mut self, front: Option<&WindowRef>, has_guest: bool, now: Instant) -> Option<Refusal> {
        self.has_guest = has_guest;
        match (front, &self.at) {
            (Some(front), Some((known, _))) if front.is_same(known) => {}
            _ => self.at = front.map(|front| (front.clone(), now)),
        }
        let target = self.target.as_ref()?;
        let is_allowed = self.permits.still_allow(target);
        let why = if has_guest {
            Refusal::Guest
        } else if !is_allowed {
            Refusal::NotAllowed
        } else if !front.is_some_and(|front| front.is_same(&target.window)) {
            Refusal::Changed
        } else {
            return None;
        };
        if is_allowed {
            self.interrupt()
        } else {
            self.stop()
        };
        Some(why)
    }

    /// The window that it could get curious about now. `today` is any number that changes at midnight.
    pub fn is_curious(&self, now: Instant, today: i64) -> Option<&WindowRef> {
        let (window, since) = self.at.as_ref()?;
        let had_enough = self.day.0 == today && self.day.1 >= MOST_A_DAY;
        let is_time = now.duration_since(*since) >= SETTLED / self.haste
            && self.last.is_none_or(|last| now.duration_since(last) >= BETWEEN / self.haste)
            && !had_enough
            && !self.has_guest
            && self.target.is_none();
        (is_time && self.permits.target(window).is_ok()).then_some(window)
    }

    /// Sets out to the window that it [is curious](Self::is_curious) about. It counts even if it is stopped on the way.
    pub fn begin(&mut self, window: &WindowRef, now: Instant, today: i64) -> Result<(), Refusal> {
        if self.target.is_some() {
            return Err(Refusal::Busy);
        }
        if self.has_guest {
            return Err(Refusal::Guest);
        }
        self.target = Some(self.permits.target(window)?);
        self.state = State::Approach;
        self.turn += 1;
        self.stop = Stop::default();
        self.last = Some(now);
        self.day = (today, if self.day.0 == today { self.day.1 + 1 } else { 1 });
        Ok(())
    }

    /// The body is at the window, and the lens is out from now on. Call it when that can be seen, not before.
    pub fn arrived(&mut self, now: Instant) {
        if matches!(self.state, State::Approach) {
            self.state = State::Cue { since: now };
        }
    }

    /// What is to be run now, on another thread. There is one for each look.
    pub fn job(&mut self, now: Instant) -> Option<Job> {
        let State::Cue { since } = self.state else { return None };
        if now.duration_since(since) < CUE {
            return None;
        }
        self.state = State::Look;
        Some(Job {
            turn: self.turn,
            target: self.target.clone()?,
            permits: self.permits.clone(),
            stop: self.stop.clone(),
            titles: self.titles.clone(),
        })
    }

    /// The person has pressed it, or something else has come up. It is over at once, whatever a job is still doing. False if there
    /// was nothing to stop.
    pub fn stop(&mut self) -> bool {
        self.stop.stop();
        self.state = State::Idle;
        self.target.take().is_some()
    }

    /// Stops it because something else comes first. It need not wait as long as after a look then, but this counts for the day.
    pub fn interrupt(&mut self) -> bool {
        let was_busy = self.stop();
        if was_busy {
            self.last = None;
        }
        was_busy
    }

    /// What has come of a job. None if nobody waits for it any more. Found is None if it could not make anything of what it saw.
    pub fn take(&mut self, answer: Answer) -> Option<Result<Option<Found>, Refusal>> {
        if answer.turn != self.turn || !matches!(self.state, State::Look) {
            return None;
        }
        let is_allowed = self.target.as_ref().is_some_and(|target| self.permits.still_allow(target));
        self.stop();
        if !is_allowed {
            return Some(Err(Refusal::NotAllowed));
        }
        Some(answer.result.map(|seen| {
            if let Some(mark) = seen.mark {
                self.titles.add(mark);
            }
            seen.sight.map(Found)
        }))
    }
}
