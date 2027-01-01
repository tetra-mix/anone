//! Carries out the [`antics`]: one step after the other, as long as nobody wants anything of the mascot. Then it goes home.

use super::*;
use crate::{
    antics::{self, AWAY, Sight, Step},
    ledge::Ledge,
};
use std::collections::{HashSet, VecDeque};

/// From one antic to the next, in minutes: for those who move sometimes, and often.
const SOMETIMES: (f32, f32) = (3.0, 8.0);
const OFTEN: (f32, f32) = (1.0, 3.0);
/// And when nothing fitted, or it had no time.
const SOON: Duration = Duration::from_secs(20);
/// How often to look which windows there are, while it could do something.
const LOOKS: Duration = Duration::from_secs(5);
/// How long a window is new, and how large it has to be to matter.
const NEW: Duration = Duration::from_secs(20);
const MATTERS: (f64, f64) = (260.0, 180.0);
/// It does not run to each one that opens.
const NEW_AGAIN: Duration = Duration::from_secs(4 * 60);
const TRIES: Duration = Duration::from_secs(2);
/// The person is back.
const BACK: Duration = Duration::from_secs(3);
/// Longer than this in one leap is no leap any more, in logical pixels.
const LEAPS: f64 = 520.0;
/// This near to its home is at home.
const NEAR: f64 = 32.0;
/// The pointer comes at it: from this far to this near, within this time.
const COMES: (f64, f64) = (320.0, 170.0);
const SWOOPS: Duration = Duration::from_millis(300);
/// Out of 100 times, and not again for a while. Mostly it can be touched.
const FLEES: f32 = 12.0;
const FLEES_AGAIN: Duration = Duration::from_secs(5 * 60);

#[derive(Default)]
pub(super) struct Play {
    running: Option<Running>,
    /// It is somewhere of its own accord, and has to go home once it can.
    pub is_out: bool,
    next: Option<Instant>,
    last: Option<&'static str>,
    windows: Windows,
    pointer: Pointer,
    flees_from: Option<Instant>,
    flees: bool,
    /// When to try again to go home. Something was in the way.
    again: Option<Instant>,
}

struct Running {
    /// How many do it. When someone comes or leaves, it is over.
    who: usize,
    steps: VecDeque<Step>,
    now: Option<Doing>,
}

enum Doing {
    Walks,
    Leaps,
    Stays(Instant),
    Waits,
}

#[derive(Default)]
struct Windows {
    looked: Option<Instant>,
    known: Option<HashSet<u64>>,
    new: Option<(Ledge, Instant)>,
    /// When one was last of interest.
    seen: Option<Instant>,
}

#[derive(Default)]
struct Pointer {
    at: Option<(f64, f64)>,
    since: Option<Instant>,
    /// When it was last far away.
    far: Option<Instant>,
}

impl Play {
    fn begin(&mut self, who: usize, steps: Vec<Step>) {
        self.flees = false;
        self.running = Some(Running { who, steps: steps.into(), now: None });
        self.is_out = true;
    }

    /// The person has taken it somewhere else, and that is its home now.
    pub fn is_over(&mut self) {
        (self.running, self.is_out) = (None, false);
    }

    /// Whether it still has somewhere to go.
    pub fn is_moving(&self) -> bool {
        self.running
            .as_ref()
            .is_some_and(|running| !running.steps.is_empty() || !matches!(running.now, Some(Doing::Stays(_))))
    }

    /// It ends here, and goes home when it can.
    pub fn stops(&mut self) {
        self.running = None;
    }
}

impl Stage {
    /// Goes on with what it does, or begins something. Says when to call again.
    pub(super) fn play(&mut self, now: Instant) -> Option<Duration> {
        let swoops = self.watch_pointer(now);
        self.artist.plays(self.play.is_out, self.play.flees);
        if self.climb.is_flying() {
            return None;
        }
        if !self.artist.may_play() {
            if self.play.running.take().is_some() {
                self.artist.shows(None);
            }
            return None;
        }
        if self.play.running.as_ref().is_some_and(|running| running.who != self.scene.actors.len()) {
            self.play.stops();
            self.artist.shows(None);
        }
        if swoops && self.watch.is_none() {
            self.flee(now);
        }
        if self.play.running.is_none() {
            if self.play.is_out {
                if self.play.again.is_some_and(|at| now < at) {
                    return Some(LOOK);
                }
                self.go_back();
            } else if self.watch.is_none() {
                self.begin(now);
            }
        }
        self.go_on(now)
    }

    fn begin(&mut self, now: Instant) {
        let Some(pause) = self.artist.roams().pause() else { return };
        let minutes = if pause < Duration::from_secs(120) { OFTEN } else { SOMETIMES };
        self.look_at_windows(now);
        let is_new = self.play.windows.new.is_some_and(|(_, at)| now < at + NEW);
        let next = *self.play.next.get_or_insert_with(|| now + SOON);
        if now < next && !is_new || !self.artist.wants_to_play() {
            return;
        }
        let Some((traits, dice)) = self.artist.temper() else { return };
        let mut dice = dice;
        let last = self.play.last;
        let idle = self.window.idle().unwrap_or_default();
        let new = self.play.windows.new.take().filter(|_| is_new).map(|(ledge, _)| ledge);
        // Only the new window is why it does something so soon.
        let found = self.sight(now, idle, new, |sight| match (new, now < next) {
            (Some(_), true) => antics::greets(sight, &mut dice),
            _ => antics::pick(sight, &traits, last, &mut dice),
        });
        let Some((name, steps)) = found else {
            self.play.next = Some(next.max(now + SOON));
            return;
        };
        self.play.last = Some(name);
        if let Some(what) = antics::pastime(name) {
            self.artist.has_fun(what);
        }
        self.play.next = Some(now + Duration::from_secs_f32(60.0 * (minutes.0 + dice.up_to(minutes.1 - minutes.0))));
        self.play.begin(self.scene.actors.len(), steps);
    }

    /// Goes to a window to look at it, instead of whatever it does.
    pub(super) fn goes_to(&mut self, window: u64, now: Instant) {
        let steps = self.sight(now, Duration::ZERO, None, |sight| {
            let window = sight.desk.ledges.iter().find(|ledge| ledge.id == window)?;
            Some(antics::goes_to(sight, window))
        });
        if let Some(steps) = steps {
            self.artist.shows(None);
            self.play.begin(self.scene.actors.len(), steps);
        }
    }

    /// The names of what it does of its own accord on the desktop.
    pub fn antics() -> impl Iterator<Item = &'static str> {
        antics::ANTICS.iter().map(|antic| antic.name)
    }

    /// Has it do one of the antics now, to look at it. Says whether it fits.
    pub fn begin_antic(&mut self, name: &str) -> bool {
        let now = Instant::now();
        if self.play.running.is_some() || self.play.is_out || !self.artist.may_play() {
            return false;
        }
        let Some((_, mut dice)) = self.artist.temper() else { return false };
        self.play.windows.looked = None;
        let idle = self.window.idle().unwrap_or_default();
        let new = self.window.others().first().copied();
        let Some((_, steps)) = self.sight(now, idle, new, |sight| antics::named(sight, name, &mut dice)) else {
            return false;
        };
        self.play.begin(self.scene.actors.len(), steps);
        true
    }

    /// Whether it is away from its home for one of them.
    pub fn is_out(&self) -> bool {
        self.play.is_out
    }

    fn go_on(&mut self, now: Instant) -> Option<Duration> {
        loop {
            let running = self.play.running.as_mut()?;
            let is_done = match running.now {
                None => true,
                Some(Doing::Walks) => !self.artist.walks(),
                // The flight is over, or nobody would be asked.
                Some(Doing::Leaps) => true,
                Some(Doing::Stays(until)) => now >= until,
                Some(Doing::Waits) => self.window.idle().is_none_or(|idle| idle < BACK),
            };
            if !is_done {
                return Some(match running.now {
                    Some(Doing::Stays(until)) => (until - now).min(LOOK),
                    _ => LOOK,
                });
            }
            // Not away in the middle of a talk, or of a game.
            if self.artist.is_engrossed() && !matches!(running.steps.front(), Some(Step::Stay(..))) {
                return Some(LOOK);
            }
            let Some(step) = running.steps.pop_front() else {
                self.play.running = None;
                self.artist.shows(None);
                let (at, units) = (self.spot(), self.window.units());
                // A step more or less does not matter.
                let is_home = (at.0 - self.home.0).abs() <= NEAR * units && (at.1 - self.home.1).abs() < units;
                self.play.is_out = !is_home;
                if is_home && std::mem::take(&mut self.climb.comes_home) {
                    self.climb.settles(now);
                }
                self.play.again = Some(now + TRIES);
                return Some(LOOK);
            };
            let doing = self.do_step(step, now);
            if let Some(running) = &mut self.play.running {
                running.now = doing;
            }
            if matches!(step, Step::Leap(..)) {
                return Some(LOOK);
            }
        }
    }

    /// None when there is nothing to wait for.
    fn do_step(&mut self, step: Step, now: Instant) -> Option<Doing> {
        let units = self.window.units();
        match step {
            Step::Walk(x) => {
                self.artist.shows(None);
                self.artist.walks_to(x / units).then_some(Doing::Walks)
            }
            Step::Leap(to, ledge) => {
                self.artist.shows(None);
                // The window has moved meanwhile, or something has held it up on the way.
                let is_there = ledge.is_none_or(|ledge| self.is_still_there(&ledge, to.0));
                if !is_there || (to.0 - self.spot().0).abs() > LEAPS * units {
                    self.play.stops();
                    return None;
                }
                self.leap(to, ledge, now);
                Some(Doing::Leaps)
            }
            Step::Appear(to) => {
                self.move_to(to);
                None
            }
            Step::Stay(time, show) => {
                self.artist.shows(Some(show));
                Some(Doing::Stays(now + time))
            }
            Step::Wait(show) => {
                self.artist.shows(Some(show));
                Some(Doing::Waits)
            }
        }
    }

    /// By a leap to the level of its home, and the rest on foot.
    fn go_back(&mut self) {
        let (at, units) = (self.spot(), self.window.units());
        let way = self.home.0 - at.0;
        let near = 300.0 * units;
        let mut steps = Vec::new();
        if (self.home.1 - at.1).abs() >= units {
            let lands = if way.abs() <= LEAPS * units { self.home.0 } else { at.0 + near.copysign(way) };
            steps.push(Step::Leap((lands, self.home.1), None));
        }
        steps.push(Step::Walk(self.home.0));
        self.play.begin(self.scene.actors.len(), steps);
    }

    fn flee(&mut self, now: Instant) {
        // On its way home or up somewhere it has something else to do.
        let may = self.play.flees_from.is_none_or(|at| now >= at + FLEES_AGAIN)
            && !self.climb.is_up()
            && self.scene.actors.len() == 1
            && !self.artist.walks();
        let Some((traits, mut dice)) = self.artist.temper().filter(|_| may && self.artist.wants_to_play()) else {
            return;
        };
        if dice.up_to(100.0) >= FLEES * (0.5 + traits.neuroticism / 100.0) {
            return;
        }
        if let Some(steps) = self.sight(now, Duration::ZERO, None, antics::flees) {
            self.play.flees_from = Some(now);
            self.play.begin(self.scene.actors.len(), steps);
            self.play.flees = true;
            self.artist.plays(true, true);
        }
    }

    fn sight<T>(&self, now: Instant, idle: Duration, new: Option<Ledge>, look: impl FnOnce(&Sight) -> T) -> T {
        let rests = self.play.pointer.since.map_or(Duration::ZERO, |since| now.saturating_duration_since(since));
        self.on_desk(|desk| {
            look(&Sight {
                desk,
                at: self.spot(),
                on: self.climb.stands_on(),
                is_wary: self.climb.is_wary(now),
                pointer: self.play.pointer.at,
                rests,
                idle: if self.artist.is_seen() { idle } else { idle.min(AWAY / 2) },
                new,
                into: self.artist.taken_with(),
            })
        })
    }

    /// Whether the pointer has just come at the mascot.
    fn watch_pointer(&mut self, now: Instant) -> bool {
        let units = self.window.units();
        let at = self.window.pointer().map(|(x, y)| (self.place.0 + x * units, self.place.1 + y * units));
        let foot = self.place.0 + self.feet().last().unwrap_or(&0.0) * units;
        let head = self.place.1 + crate::overlay::HEAD * units;
        let pointer = &mut self.play.pointer;
        let moved = match (pointer.at, at) {
            (Some(a), Some(b)) => (a.0 - b.0).abs() + (a.1 - b.1).abs() > 3.0 * units,
            _ => true,
        };
        if moved {
            (pointer.at, pointer.since) = (at, Some(now));
        }
        let Some((x, y)) = at else { return false };
        let far = (x - foot).hypot(y - head) / units;
        if far >= COMES.0 {
            pointer.far = Some(now);
        }
        far <= COMES.1 && pointer.far.take().is_some_and(|at| now - at <= SWOOPS)
    }

    fn look_at_windows(&mut self, now: Instant) {
        let windows = &mut self.play.windows;
        if windows.looked.is_some_and(|at| now < at + LOOKS) {
            return;
        }
        // After a while without a look, all of them are only as they are.
        let is_late = windows.looked.replace(now).is_none_or(|at| now > at + NEW);
        let units = self.window.units();
        let ledges = self.window.others();
        let known = windows.known.replace(ledges.iter().map(|ledge| ledge.id).collect());
        let Some(known) = known.filter(|_| !is_late) else { return };
        let matters = |ledge: &&Ledge| {
            let Frame { width, height, .. } = ledge.frame;
            !known.contains(&ledge.id) && width >= MATTERS.0 * units && height >= MATTERS.1 * units
        };
        if windows.seen.is_none_or(|at| now >= at + NEW_AGAIN)
            && let Some(new) = ledges.iter().find(matters)
        {
            (windows.new, windows.seen) = (Some((*new, now)), Some(now));
        }
    }
}
