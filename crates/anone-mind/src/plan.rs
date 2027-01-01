//! How a mascot goes about what it would like to do. The steps are written here, and no model adds to them. Something counts as done
//! only when the body, the eyes or the line to the friend says so.

use crate::{Goal, GoalKind, event::names};
use uuid::Uuid;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    // To see a friend
    Ask(Uuid),
    Connect(Uuid),
    Enter,
    Together(Uuid),
    Leave,
    Home,
    // With someone who is there
    Talk(Uuid),
    Play(Uuid),
    // To look at a window
    Approach,
    Cue,
    Look,
    // Alone
    Walk,
    Settle,
    Sleep,
}

impl Step {
    /// For how long it may take, in milliseconds.
    fn most(self) -> i64 {
        match self {
            Self::Ask(_) => 15_000,
            Self::Connect(_) => 20_000,
            Self::Enter | Self::Leave | Self::Look => 10_000,
            Self::Cue => 5_000,
            Self::Approach | Self::Settle | Self::Home => 60_000,
            Self::Walk => 2 * 60_000,
            Self::Talk(_) | Self::Play(_) => 3 * 60_000,
            Self::Together(_) | Self::Sleep => 60 * 60_000,
        }
    }

    /// To be over after that time is how it is meant to end.
    fn ends_by_time(self) -> bool {
        matches!(self, Self::Together(_) | Self::Sleep)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum End {
    Done,
    Failed,
    Cancelled,
    Expired,
}

names!(End { Done = "done", Failed = "failed", Cancelled = "cancelled", Expired = "expired" });

/// What comes back from whoever carries out a step.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Report {
    Done(Step),
    /// It did not work, or the other one did not want to.
    Failed(Step),
    /// The person has stopped it, or it may not do that any more.
    Stopped,
    /// Something comes first. It goes on afterwards, if it still can.
    Interrupted,
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    Begin(Step),
    Abort(Step),
    Over(End),
}

pub struct Plan {
    steps: Vec<Step>,
    at: usize,
    until: i64,
    expires_at: i64,
    done: Vec<Step>,
    is_waiting: bool,
    is_over: bool,
}

impl Plan {
    /// With the first thing to do.
    pub fn begin(goal: &Goal, now: i64) -> (Self, Command) {
        let steps = match (goal.kind, goal.peer) {
            (GoalKind::Visit, Some(p)) => {
                vec![Step::Ask(p), Step::Connect(p), Step::Enter, Step::Together(p), Step::Leave, Step::Home]
            }
            (GoalKind::Talk, Some(p)) => vec![Step::Talk(p)],
            (GoalKind::Play, Some(p)) => vec![Step::Play(p)],
            (GoalKind::Observe, _) => vec![Step::Approach, Step::Cue, Step::Look],
            (GoalKind::Explore, _) => vec![Step::Walk],
            (GoalKind::Rest, _) => vec![Step::Settle, Step::Sleep],
            // To think again, or nothing, takes no steps.
            _ => vec![],
        };
        let mut plan = Self {
            steps,
            at: 0,
            until: 0,
            expires_at: goal.expires_at,
            done: vec![],
            is_waiting: false,
            is_over: false,
        };
        let first = plan.go_on(now);
        (plan, first)
    }

    /// What has really been done so far.
    pub fn done(&self) -> &[Step] {
        &self.done
    }

    pub fn step(&self) -> Option<Step> {
        self.steps.get(self.at).copied().filter(|_| !self.is_over)
    }

    /// It is elsewhere, and has to get home whatever happens.
    fn is_away(&self) -> bool {
        self.done.contains(&Step::Enter) && !self.done.contains(&Step::Home)
    }

    fn go_on(&mut self, now: i64) -> Command {
        match self.step() {
            Some(step) => {
                self.until = now + step.most();
                Command::Begin(step)
            }
            None => self.over(End::Done),
        }
    }

    fn over(&mut self, how: End) -> Command {
        self.is_over = true;
        Command::Over(how)
    }

    /// Ends it now, or sends the mascot home first.
    fn give_up(&mut self, step: Step, how: End, now: i64) -> Vec<Command> {
        let abort = Command::Abort(step);
        if self.is_away() && step != Step::Home {
            self.at = self.steps.iter().position(|step| *step == Step::Home).expect("a visit has one");
            self.is_waiting = false;
            return vec![abort, self.go_on(now)];
        }
        vec![abort, self.over(how)]
    }

    pub fn on(&mut self, report: Report, now: i64) -> Vec<Command> {
        let Some(step) = self.step() else { return vec![] };
        match report {
            // A late word about something else does not count.
            Report::Done(what) | Report::Failed(what) if what != step || self.is_waiting => vec![],
            Report::Done(_) => {
                self.done.push(step);
                self.at += 1;
                vec![self.go_on(now)]
            }
            Report::Failed(_) => self.give_up(step, End::Failed, now),
            Report::Stopped => self.give_up(step, End::Cancelled, now),
            // A friend is not left standing there, and a visit goes on by itself.
            Report::Interrupted if self.is_waiting || matches!(self.steps[0], Step::Ask(_)) => vec![],
            Report::Interrupted => {
                self.is_waiting = true;
                vec![Command::Abort(step)]
            }
            Report::Free if self.is_waiting => {
                self.is_waiting = false;
                // From the beginning, because nobody knows what has changed.
                self.at = 0;
                if now >= self.expires_at { vec![self.over(End::Expired)] } else { vec![self.go_on(now)] }
            }
            Report::Free => vec![],
        }
    }

    pub fn tick(&mut self, now: i64) -> Vec<Command> {
        let Some(step) = self.step() else { return vec![] };
        if self.is_waiting {
            return if now >= self.expires_at { vec![self.over(End::Expired)] } else { vec![] };
        }
        if now < self.until {
            vec![]
        } else if step.ends_by_time() {
            self.on(Report::Done(step), now)
        } else {
            self.give_up(step, End::Failed, now)
        }
    }
}
