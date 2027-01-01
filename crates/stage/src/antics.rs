//! What a mascot does with the desktop, by itself or with its guest. Each antic is one entry of [`ANTICS`]: who likes it, and the steps
//! that it takes from here, or none where it does not fit. To add one, add an entry. Nothing else has to know of it.
//!
//! All that an antic sees is in [`Sight`]: where windows, screens and the pointer are, and for how long the hands rest. It
//! never moves any of them.

use crate::{
    Frame, SIZE,
    body::Face,
    ledge::{Desk, Ledge},
    marks::{Idea, Sign},
};
use anone_behavior::{Dice, Traits};
use anone_core::types::Pastime;
use std::time::Duration;

/// What there is to see. All places are as in a [`Frame`], and those of the mascot are the ones of its window.
pub struct Sight<'a> {
    pub desk: Desk<'a>,
    pub at: (f64, f64),
    /// What it stands on, if that is a window. Then the person has put it there, and it stays on it.
    pub on: Option<Ledge>,
    /// It has fallen so often today that it has had enough of windows.
    pub is_wary: bool,
    pub pointer: Option<(f64, f64)>,
    /// How long the pointer has been where it is.
    pub rests: Duration,
    /// How long the hands have been at rest. Longer than [`AWAY`]: nobody is there.
    pub idle: Duration,
    /// A window that was not there before.
    pub new: Option<Ledge>,
    /// What it is taken with right now.
    pub into: &'a [Pastime],
}

/// From when nobody has touched anything until they seem to have gone.
pub const AWAY: Duration = Duration::from_secs(5 * 60);

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Step {
    /// Hops along to where its window is then, on the level where it is.
    Walk(f64),
    Leap((f64, f64), Option<Ledge>),
    /// Is somewhere else at once. Only for where nobody sees it.
    Appear((f64, f64)),
    Stay(Duration, Show),
    /// Until the person is back.
    Wait(Show),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Look {
    Person,
    Down,
    Up,
    Left,
    Right,
    Pointer,
    /// At the one beside it.
    Other,
}

/// How it is while it stays somewhere.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Show {
    pub look: Look,
    /// In degrees, clockwise.
    pub lean: f64,
    /// From 0 to 1.
    pub lids: f64,
    pub worry: f64,
    pub sign: Option<Sign>,
    pub face: Option<Face>,
    /// How tall it is, where 1 is as always.
    pub stretch: f64,
    /// From 0 to 1.
    pub shivers: f64,
    pub munch: f64,
}

impl From<Look> for Show {
    fn from(look: Look) -> Self {
        Self { look, lean: 0.0, lids: 0.0, worry: 0.0, sign: None, face: None, stretch: 1.0, shivers: 0.0, munch: 0.0 }
    }
}

impl Show {
    fn with(self, sign: Sign) -> Self {
        Self { sign: Some(sign), ..self }
    }

    fn looking(self, face: Face) -> Self {
        Self { face: Some(face), ..self }
    }
}

fn asleep() -> Show {
    Show { lids: 1.0, ..Show::from(Look::Down).with(Sign::Sleep) }
}

type Steps = Option<Vec<Step>>;

/// Who does it.
#[derive(Clone, Copy, PartialEq)]
enum Who {
    One,
    Two,
    Any,
}

pub struct Antic {
    pub name: &'static str,
    who: Who,
    /// What it counts as, if one can be taken with that.
    what: Option<Pastime>,
    /// How likely it is against the others. 0 is never.
    likes: fn(&Traits) -> f32,
    steps: fn(&Sight, &mut Dice) -> Steps,
}

pub const ANTICS: [Antic; 17] = [
    Antic {
        name: "peers over the edge of a window",
        who: Who::One,
        what: Some(Pastime::Climb),
        likes: |t| 60.0 + 0.6 * t.curiosity,
        steps: peers_over,
    },
    Antic {
        name: "walks along a window",
        who: Who::Any,
        what: Some(Pastime::Climb),
        likes: |t| 50.0 + 0.5 * t.extraversion,
        steps: walks_along,
    },
    Antic {
        name: "naps on a window",
        who: Who::Any,
        what: Some(Pastime::Climb),
        likes: |t| 100.0 - 0.6 * t.extraversion,
        steps: naps_up_there,
    },
    Antic {
        name: "leaps from window to window",
        who: Who::Any,
        what: Some(Pastime::Climb),
        likes: |t| 20.0 + t.extraversion,
        steps: leaps_on,
    },
    // These wait for something that is rare, and come first when it is there.
    Antic {
        name: "looks at a new window",
        who: Who::Any,
        what: None,
        likes: |t| 300.0 + 6.0 * t.curiosity,
        steps: looks_at_new,
    },
    Antic {
        name: "comes to the middle when nobody is there",
        who: Who::One,
        what: None,
        likes: |_| 900.0,
        steps: takes_the_middle,
    },
    Antic {
        name: "stalks the pointer",
        who: Who::One,
        what: Some(Pastime::Pointer),
        likes: |t| 20.0 + t.curiosity,
        steps: stalks,
    },
    Antic {
        name: "goes after the pointer",
        who: Who::One,
        what: Some(Pastime::Pointer),
        likes: |t| 30.0 + 0.8 * t.sociability,
        steps: goes_after,
    },
    Antic {
        name: "sleeps beside the pointer",
        who: Who::One,
        what: Some(Pastime::Pointer),
        likes: |t| 30.0 + 0.6 * t.agreeableness,
        steps: sleeps_beside,
    },
    Antic { name: "peeks from a side", who: Who::One, what: None, likes: |t| 30.0 + 0.6 * t.neuroticism, steps: peeks },
    Antic {
        name: "goes round behind the screen",
        who: Who::One,
        what: Some(Pastime::Walk),
        likes: |t| 10.0 + 0.6 * t.openness,
        steps: goes_round,
    },
    Antic {
        name: "visits another screen",
        who: Who::One,
        what: Some(Pastime::Walk),
        likes: |t| 40.0 + t.openness,
        steps: visits_screen,
    },
    Antic {
        name: "naps in a corner",
        who: Who::One,
        what: None,
        likes: |t| 80.0 - 0.6 * t.sociability,
        steps: naps_in_corner,
    },
    Antic {
        name: "looks up at a window",
        who: Who::Any,
        what: None,
        likes: |t| 20.0 + 0.4 * t.openness,
        steps: looks_up,
    },
    Antic {
        name: "has a snack on a window",
        who: Who::Any,
        what: Some(Pastime::Climb),
        likes: |t| 100.0 - 0.4 * t.conscientiousness,
        steps: has_a_snack,
    },
    Antic {
        name: "sits on a window together",
        who: Who::Two,
        what: Some(Pastime::Climb),
        likes: |t| 120.0 + 0.6 * t.agreeableness,
        steps: sits_together,
    },
    Antic {
        name: "shows the other one the pointer",
        who: Who::Two,
        what: Some(Pastime::Pointer),
        likes: |t| 40.0 + 0.8 * t.curiosity,
        steps: shows_pointer,
    },
];

/// How much more likely something is that it is taken with.
const FAVORS: f32 = 3.0;

/// What the antic with that name counts as.
pub fn pastime(name: &str) -> Option<Pastime> {
    ANTICS.iter().find(|antic| antic.name == name)?.what
}

/// What it does now, if anything fits. `last` is what it did before, which it does not do again right away.
pub fn pick(sight: &Sight, traits: &Traits, last: Option<&str>, dice: &mut Dice) -> Option<(&'static str, Vec<Step>)> {
    let mut fits = Vec::new();
    for antic in ANTICS.iter().filter(|antic| sight.fits(antic.who) && last != Some(antic.name)) {
        let favors = if antic.what.is_some_and(|what| sight.into.contains(&what)) { FAVORS } else { 1.0 };
        let likes = favors * (antic.likes)(traits).max(0.0);
        if let Some(steps) = (antic.steps)(sight, dice).filter(|_| likes > 0.0) {
            fits.push((antic.name, likes, steps));
        }
    }
    let mut at = dice.up_to(fits.iter().map(|(_, likes, _)| likes).sum());
    let chosen = fits.iter().position(|(_, likes, _)| {
        at -= likes;
        at < 0.0
    });
    let (name, _, steps) = fits.swap_remove(chosen.or(fits.len().checked_sub(1))?);
    Some((name, steps))
}

/// One of them by its name, if it fits.
pub fn named(sight: &Sight, name: &str, dice: &mut Dice) -> Option<(&'static str, Vec<Step>)> {
    let antic = ANTICS.iter().find(|antic| antic.name == name && sight.fits(antic.who))?;
    Some((antic.name, (antic.steps)(sight, dice)?))
}

/// A window has just opened, and it does not wait until it would have done something anyway. It may not care.
pub fn greets(sight: &Sight, dice: &mut Dice) -> Option<(&'static str, Vec<Step>)> {
    let cares = dice.up_to(10.0) < 5.0;
    let steps = looks_at_new(sight, dice).filter(|_| cares)?;
    Some(("looks at a new window", steps))
}

/// Away from a pointer that comes at it, and a look back.
pub fn flees(sight: &Sight) -> Steps {
    let pointer = sight.pointer?;
    let away = if pointer.0 < sight.foot() { FLEES } else { -FLEES };
    let to = sight.at.0 + away * sight.desk.units;
    let to = sight.walks_to(to).filter(|x| (x - sight.at.0).abs() >= sight.desk.units * FLEES / 2.0)?;
    Some(vec![Step::Walk(to), stay(3.0, Look::Pointer), stay(1.5, Look::Person)])
}

/// To a certain window, on top of it if that is possible, and otherwise below it. Then it bends over it for as long as it is let.
pub fn goes_to(sight: &Sight, window: &Ledge) -> Vec<Step> {
    const LONG: f32 = 600.0;
    let bends = |look| stay(LONG, Show { lean: 6.0, ..Show::from(look) });
    if sight.on.is_some_and(|on| on.id == window.id) {
        return vec![bends(Look::Down)];
    }
    let up = if sight.on.is_none() { sight.nearest(|ledge| ledge.id == window.id) } else { None };
    if let Some((from, ledge, x)) = up.filter(|_| !sight.is_wary) {
        let mut steps = Vec::new();
        if from != sight.at.0 {
            steps.push(Step::Walk(from));
        }
        let better = on_screen(sight, x);
        let x = if sight.desk.holds(&ledge, better) { better } else { x };
        steps.extend([stay(0.8, Look::Up), sight.onto(ledge, x), bends(Look::Down)]);
        return steps;
    }
    // It may fill the screen, and then it is there already.
    let Frame { x, width, .. } = window.frame;
    let inside = HALF * sight.desk.units;
    let foot = sight.foot().clamp(x + inside, (x + width - inside).max(x + inside));
    let walks = sight.walks_to(on_screen(sight, sight.window(foot))).map(Step::Walk);
    walks.into_iter().chain([bends(Look::Up)]).collect()
}

/// As near to `x` as all of its window is on the screen, so that what it says there can be read.
fn on_screen(sight: &Sight, x: f64) -> f64 {
    let wide = SIZE.0 * sight.desk.units;
    let middle = x + wide / 2.0;
    let far = |area: &Frame| (area.x - middle).max(middle - area.x - area.width).max(0.0);
    let area = sight.desk.areas.iter().min_by(|a, b| far(a).total_cmp(&far(b)));
    area.map_or(x, |area| x.clamp(area.x, (area.x + area.width - wide).max(area.x)))
}

/// The way to look from one place to another, in degrees to the right and down, as if both were a little in front of the screen.
pub fn toward(from: (f64, f64), to: (f64, f64), most: (f32, f32)) -> (f32, f32) {
    const DEPTH: f64 = 220.0;
    let degrees = |way: f64, most: f32| ((way / DEPTH).atan().to_degrees() as f32).clamp(-most, most);
    (degrees(to.0 - from.0, most.0), degrees(to.1 - from.1, most.1))
}

/// In logical pixels. How near to the pointer it sits: it must not be in the way of what the person points at.
const BESIDE: f64 = 100.0;
/// From how far it leaps at it.
const CROUCHES_AT: f64 = 230.0;
const FAR: f64 = 1100.0;
const FLEES: f64 = 180.0;
/// How far it is behind the side of the screen when it peeks.
const BEHIND: f64 = 62.0;
/// Half of a mascot.
const HALF: f64 = 62.0;
/// Between two looks at whether a window is free all along.
const STRIDE: f64 = 30.0;

fn seconds(dice: &mut Dice, from: f32, to: f32) -> Duration {
    Duration::from_secs_f32(from + dice.up_to(to - from))
}

fn stay(seconds: f32, show: impl Into<Show>) -> Step {
    Step::Stay(Duration::from_secs_f32(seconds), show.into())
}

impl Sight<'_> {
    fn fits(&self, who: Who) -> bool {
        let is_pair = self.desk.feet.len() > 1;
        who == Who::Any || is_pair == (who == Who::Two)
    }

    /// From the first one of them to the last one.
    fn apart(&self) -> f64 {
        self.desk.feet.last().map_or(0.0, |last| last * self.desk.units - self.feet())
    }

    /// Where it stands.
    fn foot(&self) -> f64 {
        self.at.0 + self.feet()
    }

    fn feet(&self) -> f64 {
        self.desk.feet.first().unwrap_or(&0.0) * self.desk.units
    }

    /// Where its window is when it stands at `foot`.
    fn window(&self, foot: f64) -> f64 {
        foot - self.feet()
    }

    /// The screen that it is on.
    fn screen(&self) -> Option<Frame> {
        let foot = self.foot();
        let middle = self.at.1 + SIZE.1 / 2.0 * self.desk.units;
        let has = |area: &&Frame| {
            (area.x..area.x + area.width).contains(&foot) && (area.y..area.y + area.height).contains(&middle)
        };
        self.desk.areas.iter().find(has).copied()
    }

    fn floor(&self, area: &Frame) -> f64 {
        area.y + area.height - SIZE.1 * self.desk.units
    }

    /// As near to `x` as it can walk without leaving the screen, or the window that it stays on.
    fn walks_to(&self, x: f64) -> Option<f64> {
        if let Some(ledge) = self.on {
            let (from, to) = self.desk.span(&ledge);
            let x = x.clamp(from, to);
            return self.is_free_to(&ledge, self.at.0, x).then_some(x);
        }
        let (area, half) = (self.screen()?, HALF * self.desk.units);
        Some(x.clamp(self.window(area.x + half), self.window(area.x + area.width - half - self.apart())))
    }

    /// Whether nothing is in front of a window from one place on it to another.
    fn is_free_to(&self, ledge: &Ledge, from: f64, to: f64) -> bool {
        let steps = ((to - from).abs() / (STRIDE * self.desk.units)).ceil().max(1.0) as u32;
        (0..=steps).all(|step| self.desk.holds(ledge, from + (to - from) * f64::from(step) / f64::from(steps)))
    }

    /// Up on a window, or on the one that it is on already: what it takes, which one, and where on it.
    fn up(&self) -> Option<(Vec<Step>, Ledge, f64)> {
        if let Some(ledge) = self.on {
            return Some((Vec::new(), ledge, self.at.0));
        }
        let (from, ledge, x) = self.nearest(|_| true).filter(|_| !self.is_wary)?;
        let mut steps = Vec::new();
        if from != self.at.0 {
            steps.extend([Step::Walk(from), stay(1.2, Look::Up)]);
        }
        steps.push(self.onto(ledge, x));
        Some((steps, ledge, x))
    }

    /// The first place, from where it is on to both sides, that it can leap up to a window from: that place, and where to.
    fn nearest(&self, which: impl Fn(&Ledge) -> bool) -> Option<(f64, Ledge, f64)> {
        let stride = 100.0 * self.desk.units;
        (0..=(FAR / 100.0) as i32)
            .flat_map(|step| [f64::from(step), f64::from(-step)])
            .filter_map(|step| self.walks_to(self.at.0 + step * stride))
            .find_map(|from| self.desk.invites_to((from, self.at.1), &which).map(|(ledge, x)| (from, ledge, x)))
    }

    fn onto(&self, ledge: Ledge, x: f64) -> Step {
        Step::Leap((x, self.desk.y_on(&ledge)), Some(ledge))
    }

    /// Where the pointer is, if it is on the same screen and has been there for a while, and it could sit beside it.
    fn pointer_at_rest(&self, rests: f32) -> Option<(f64, f64)> {
        let pointer = self.pointer.filter(|_| self.rests >= Duration::from_secs_f32(rests) && self.idle < AWAY)?;
        let is_here = self.screen()?.has(pointer);
        let far = (pointer.0 - self.foot()).abs() / self.desk.units;
        (is_here && (CROUCHES_AT + 40.0..FAR).contains(&far)).then_some(pointer)
    }

    /// So far from a place, on the side where it is now.
    fn short_of(&self, x: f64, far: f64) -> Option<f64> {
        let far = far * self.desk.units;
        self.walks_to(self.window(if x > self.foot() { x - far } else { x + far }))
    }

    /// Whether something is on the level of its head, or a little above: from there on it can be reached.
    fn is_level(&self, y: f64) -> bool {
        let units = self.desk.units;
        (self.at.1 - 60.0 * units..self.at.1 + SIZE.1 * units).contains(&y)
    }

    /// The next screen on one side, if one can walk there.
    fn beyond(&self, area: &Frame, right: bool) -> Option<Frame> {
        let edge = if right { area.x + area.width } else { area.x };
        let middle = self.at.1 + SIZE.1 / 2.0 * self.desk.units;
        let touches = |next: &&Frame| {
            let near = if right { next.x } else { next.x + next.width };
            // The Dock or a taskbar may be between them.
            (near - edge).abs() <= 100.0 * self.desk.units && (next.y..next.y + next.height).contains(&middle)
        };
        self.desk.areas.iter().filter(|next| *next != area).find(touches).copied()
    }
}

fn peers_over(sight: &Sight, dice: &mut Dice) -> Steps {
    let (mut steps, ledge, x) = sight.up()?;
    let (left, right) = sight.desk.span(&ledge);
    let mut ends = [(left, -1.0), (right, 1.0)];
    ends.sort_by(|a, b| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()));
    let (end, side) = ends.into_iter().find(|(end, _)| sight.is_free_to(&ledge, x, *end))?;
    let over = Show { lean: 11.0 * side, ..Look::Down.into() };
    steps.extend([
        stay(1.5, if side > 0.0 { Look::Right } else { Look::Left }),
        Step::Walk(end),
        Step::Stay(seconds(dice, 4.0, 9.0), over),
        stay(
            1.6,
            Show { lean: -7.0 * side, shivers: 0.7, ..Show::from(Look::Down).with(Sign::Sweat).looking(Face::Scared) },
        ),
        Step::Stay(seconds(dice, 15.0, 50.0), Look::Down.into()),
        stay(2.0, Look::Person),
    ]);
    Some(steps)
}

fn walks_along(sight: &Sight, dice: &mut Dice) -> Steps {
    let (mut steps, ledge, x) = sight.up()?;
    let (left, right) = sight.desk.span(&ledge);
    // A very wide one would take it minutes.
    let far = 420.0 * sight.desk.units;
    let (left, right) = (left.max(x - far), right.min(x + far));
    let is_free = sight.is_free_to(&ledge, left, right) && right - left >= 120.0 * sight.desk.units;
    if !is_free {
        return None;
    }
    let looks = [(left, Look::Left), (right, Look::Right)];
    let looks = if dice.up_to(2.0) < 1.0 { looks } else { [looks[1], looks[0]] };
    for (end, look) in looks {
        steps.extend([Step::Walk(end), Step::Stay(seconds(dice, 2.0, 6.0), look.into())]);
    }
    steps.push(Step::Stay(seconds(dice, 10.0, 40.0), Look::Down.into()));
    Some(steps)
}

fn naps_up_there(sight: &Sight, dice: &mut Dice) -> Steps {
    let (mut steps, ..) = sight.up()?;
    steps.extend([
        stay(4.0, Look::Down),
        stay(1.8, Show::from(Look::Down).looking(Face::Yawn)),
        stay(2.5, Show::from(Look::Down).looking(Face::Drowsy)),
        Step::Stay(seconds(dice, 60.0, 180.0), asleep()),
        stay(2.0, Look::Person),
    ]);
    Some(steps)
}

fn leaps_on(sight: &Sight, dice: &mut Dice) -> Steps {
    if sight.on.is_some() {
        return None;
    }
    let (mut steps, first, x) = sight.up()?;
    let (left, right) = sight.desk.span(&first);
    // From where it is, or from the end that is nearer to the other one.
    let (from, second, to) =
        [x, left, right].into_iter().filter(|from| sight.is_free_to(&first, x, *from)).find_map(|from| {
            sight.desk.reaches((from, sight.desk.y_on(&first)), &first).map(|(second, to)| (from, second, to))
        })?;
    if from != x {
        steps.push(Step::Walk(from));
    }
    steps.extend([
        stay(3.0, if to > from { Look::Right } else { Look::Left }),
        sight.onto(second, to),
        stay(2.5, Show::from(Look::Person).with(Sign::Note).looking(Face::Proud)),
        Step::Stay(seconds(dice, 15.0, 60.0), Look::Down.into()),
    ]);
    Some(steps)
}

fn looks_at_new(sight: &Sight, dice: &mut Dice) -> Steps {
    let new = sight.new.filter(|_| sight.on.is_none())?;
    let units = sight.desk.units;
    let middle = new.frame.x + new.frame.width / 2.0;
    let surprised =
        stay(1.2, Show::from(if middle > sight.foot() { Look::Right } else { Look::Left }).with(Sign::Alert));
    let reached = sight.desk.invites(sight.at).filter(|(ledge, _)| ledge.id == new.id && !sight.is_wary);
    if let Some((ledge, x)) = reached {
        let up = [
            surprised,
            sight.onto(ledge, x),
            stay(2.0, Show::from(Look::Person).looking(Face::Proud)),
            Step::Stay(seconds(dice, 8.0, 20.0), Look::Down.into()),
        ];
        return Some(up.into());
    }
    let to = sight.walks_to(sight.window(middle)).filter(|x| (x - sight.at.0).abs() / units < FAR)?;
    Some(vec![
        surprised,
        Step::Walk(to),
        stay(5.0, Show::from(Look::Up).looking(Face::Sparkle)),
        stay(2.0, Look::Person),
    ])
}

fn takes_the_middle(sight: &Sight, _: &mut Dice) -> Steps {
    if sight.idle < AWAY || sight.on.is_some() {
        return None;
    }
    let area = sight.screen()?;
    let to = sight.window(area.x + area.width / 2.0);
    // Once it is there, it has the rest of the time for something else.
    ((to - sight.at.0).abs() >= 200.0 * sight.desk.units).then(|| {
        let looks = [stay(3.0, Look::Left), stay(3.0, Look::Right)];
        [looks[0], Step::Walk(to)].into_iter().chain(looks).chain([Step::Wait(Look::Person.into())]).collect()
    })
}

fn stalks(sight: &Sight, _: &mut Dice) -> Steps {
    let pointer = sight.pointer_at_rest(2.0).filter(|(_, y)| sight.is_level(*y) && sight.on.is_none())?;
    let (from, to) = (sight.short_of(pointer.0, CROUCHES_AT)?, sight.short_of(pointer.0, BESIDE)?);
    Some(vec![
        Step::Walk(from),
        // It ducks.
        stay(2.2, Show { stretch: 0.8, ..Show::from(Look::Pointer).looking(Face::Sly) }),
        Step::Leap((to, sight.at.1), None),
        stay(2.5, Show::from(Look::Pointer).with(Sign::Question)),
        stay(6.0, Look::Pointer),
    ])
}

fn goes_after(sight: &Sight, dice: &mut Dice) -> Steps {
    let pointer = sight.pointer_at_rest(1.0)?;
    let to = sight.short_of(pointer.0, BESIDE)?;
    Some(vec![Step::Walk(to), Step::Stay(seconds(dice, 10.0, 25.0), Look::Pointer.into())])
}

fn sleeps_beside(sight: &Sight, dice: &mut Dice) -> Steps {
    let pointer = sight.pointer_at_rest(40.0)?;
    let to = sight.short_of(pointer.0, BESIDE)?;
    Some(vec![
        Step::Walk(to),
        stay(4.0, Look::Pointer),
        stay(2.5, Show::from(Look::Pointer).looking(Face::Drowsy)),
        Step::Stay(seconds(dice, 60.0, 150.0), asleep()),
    ])
}

/// Only at the side of the screen where there is no other one: it would be there in full.
fn peeks(sight: &Sight, dice: &mut Dice) -> Steps {
    let area = sight.screen().filter(|_| sight.on.is_none())?;
    let sides = [false, true].map(|right| sight.beyond(&area, right).is_none().then_some(right));
    let right = match sides {
        [Some(_), Some(_)] => dice.up_to(2.0) < 1.0,
        [left, right] => left.or(right)?,
    };
    let out = (BEHIND - HALF) * sight.desk.units;
    let to = sight.window(if right { area.x + area.width + out } else { area.x - out });
    let inside = if right { Look::Left } else { Look::Right };
    let lean = if right { -12.0 } else { 12.0 };
    Some(vec![
        Step::Walk(to),
        Step::Stay(seconds(dice, 15.0, 45.0), Show { lean, ..Show::from(inside).looking(Face::Sly) }),
        stay(2.0, Show { lean, ..Look::Person.into() }),
    ])
}

/// Out at one side and in at the other.
fn goes_round(sight: &Sight, dice: &mut Dice) -> Steps {
    let area = sight.screen().filter(|_| sight.on.is_none())?;
    if sight.desk.areas.len() > 1 {
        return None;
    }
    let right = sight.foot() > area.x + area.width / 2.0;
    let out = (HALF + 40.0) * sight.desk.units;
    let (before, after) = (sight.window(area.x - out), sight.window(area.x + area.width + out));
    let (leaves, comes) = if right { (after, before) } else { (before, after) };
    let inside = if right { comes + 2.5 * out } else { comes - 2.5 * out };
    Some(vec![
        Step::Walk(leaves),
        Step::Stay(seconds(dice, 2.0, 5.0), Look::Person.into()),
        Step::Appear((comes, sight.at.1)),
        Step::Walk(inside),
        stay(3.0, Show::from(Look::Person).with(Sign::Note)),
        Step::Stay(seconds(dice, 10.0, 30.0), Look::Up.into()),
    ])
}

fn visits_screen(sight: &Sight, dice: &mut Dice) -> Steps {
    let area = sight.screen().filter(|_| sight.on.is_none())?;
    let units = sight.desk.units;
    let (right, next) = [true, false].into_iter().find_map(|right| Some((right, sight.beyond(&area, right)?)))?;
    let edges = if right { (area.x + area.width, next.x) } else { (area.x, next.x + next.width) };
    let way = if right { 1.0 } else { -1.0 };
    let (here, there) = (sight.window(edges.0 - way * 70.0 * units), sight.window(edges.1 + way * 70.0 * units));
    let inside = there + way * 240.0 * units;
    Some(vec![
        Step::Walk(here),
        Step::Leap((there, sight.floor(&next)), None),
        Step::Walk(inside),
        stay(2.5, Show::from(Look::Up).looking(Face::Sparkle)),
        Step::Stay(seconds(dice, 30.0, 120.0), Look::Person.into()),
        Step::Walk(there),
        Step::Leap((here, sight.at.1), None),
    ])
}

fn naps_in_corner(sight: &Sight, dice: &mut Dice) -> Steps {
    let area = sight.screen().filter(|_| sight.on.is_none())?;
    let right = sight.foot() > area.x + area.width / 2.0;
    let to = sight.walks_to(sight.window(if right { area.x + area.width } else { area.x }))?;
    let look = if right { Look::Right } else { Look::Left };
    let lean = if right { 8.0 } else { -8.0 };
    Some(vec![
        Step::Walk(to),
        stay(4.0, look),
        stay(1.8, Show { lean, ..Show::from(look).looking(Face::Yawn) }),
        stay(2.5, Show { lean, ..Show::from(look).looking(Face::Drowsy) }),
        Step::Stay(seconds(dice, 60.0, 180.0), Show { lean, ..asleep() }),
    ])
}

/// At one that is too high for it, or that it only wants to look at.
fn looks_up(sight: &Sight, dice: &mut Dice) -> Steps {
    let area = sight.screen().filter(|_| sight.on.is_none())?;
    let units = sight.desk.units;
    let is_far = |ledge: &&Ledge| {
        let middle = ledge.frame.x + ledge.frame.width / 2.0;
        area.has((middle, ledge.frame.y)) && (150.0..700.0).contains(&((middle - sight.foot()).abs() / units))
    };
    let window = sight.desk.ledges.iter().find(is_far)?;
    let to = sight.walks_to(sight.window(window.frame.x + window.frame.width / 2.0))?;
    Some(vec![Step::Walk(to), Step::Stay(seconds(dice, 6.0, 14.0), Look::Up.into()), stay(2.0, Look::Person)])
}

fn has_a_snack(sight: &Sight, dice: &mut Dice) -> Steps {
    let (mut steps, ..) = sight.up()?;
    let food = if dice.up_to(3.0) < 2.0 { Idea::RiceBall } else { Idea::Cake };
    steps.extend([
        stay(3.5, Show::from(Look::Up).with(Sign::Thought(food))),
        Step::Stay(seconds(dice, 8.0, 14.0), Show { munch: 1.0, ..Look::Person.into() }),
        stay(2.5, Show::from(Look::Person).with(Sign::Note)),
        Step::Stay(seconds(dice, 10.0, 30.0), Look::Down.into()),
    ]);
    Some(steps)
}

/// Side by side, with a look at each other now and then. Up there they talk and play as they do below.
fn sits_together(sight: &Sight, dice: &mut Dice) -> Steps {
    let (mut steps, ..) = sight.up()?;
    steps.push(stay(2.0, Show::from(Look::Other).with(Sign::Note)));
    for _ in 0..2 {
        steps.extend([Step::Stay(seconds(dice, 20.0, 50.0), Look::Down.into()), stay(3.0, Look::Other)]);
    }
    Some(steps)
}

fn shows_pointer(sight: &Sight, dice: &mut Dice) -> Steps {
    let pointer = sight.pointer_at_rest(1.0)?;
    // The one that is nearer to it has to keep away from it too.
    let far = BESIDE + if pointer.0 > sight.foot() { sight.apart() / sight.desk.units } else { 0.0 };
    let to = sight.short_of(pointer.0, far)?;
    Some(vec![
        stay(1.5, Look::Other),
        Step::Walk(to),
        stay(3.0, Show::from(Look::Pointer).looking(Face::Sparkle)),
        Step::Stay(seconds(dice, 6.0, 15.0), Look::Pointer.into()),
        stay(2.5, Look::Other),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_core::types::Nature;
    use std::collections::HashSet;
    use uuid::Uuid;

    const SCREEN: Frame = Frame { x: 0.0, y: 0.0, width: 1600.0, height: 900.0 };
    #[test]
    fn it_goes_to_the_window_that_it_is_to_look_at() {
        let near = Ledge { id: 1, frame: Frame { x: 900.0, y: 500.0, width: 400.0, height: 300.0 } };
        let far = Ledge { id: 2, frame: Frame { x: 100.0, y: 300.0, width: 400.0, height: 300.0 } };
        let full = Ledge { id: 3, frame: SCREEN };
        let ledges = [near, far, full];
        let desk =
            || Desk { ledges: &ledges, areas: std::slice::from_ref(&SCREEN), units: 1.0, size: 1.0, feet: &[247.0] };
        let sight = |on| Sight {
            desk: desk(),
            at: (800.0, 620.0),
            on,
            is_wary: false,
            pointer: None,
            rests: Duration::ZERO,
            idle: Duration::ZERO,
            new: None,
            into: &[],
        };
        let steps = goes_to(&sight(None), &far);
        assert!(steps.iter().any(|step| matches!(step, Step::Leap(_, Some(ledge)) if *ledge == far)), "{steps:?}");
        let at_the_side = Ledge { frame: Frame { x: 20.0, ..far.frame }, ..far };
        let ledges = [at_the_side];
        for at in [-150.0, 40.0] {
            let side = Sight { at: (at, 620.0), desk: Desk { ledges: &ledges, ..desk() }, ..sight(None) };
            let steps = goes_to(&side, &at_the_side);
            let on = steps.iter().find_map(|step| if let Step::Leap((x, _), _) = step { Some(*x) } else { None });
            assert!(on.is_some_and(|x| x >= 0.0), "what it says is off the screen: {steps:?}");
        }
        assert!(matches!(goes_to(&sight(Some(far)), &far)[..], [Step::Stay(..)]), "it is there");
        let steps = goes_to(&sight(None), &full);
        assert_eq!(steps[0], Step::Walk(800.0), "there is no room on top of it");
        assert!(!steps.iter().any(|step| matches!(step, Step::Leap(..))));
    }

    const NEXT: Frame = Frame { x: 1600.0, y: 0.0, width: 1600.0, height: 1000.0 };
    const FEET: [f64; 1] = [247.0];
    const FLOOR: f64 = 900.0 - SIZE.1;

    fn ledge(id: u64, x: f64, y: f64, width: f64) -> Ledge {
        Ledge { id, frame: Frame { x, y, width, height: 300.0 } }
    }

    fn sight<'a>(ledges: &'a [Ledge], areas: &'a [Frame]) -> Sight<'a> {
        Sight {
            desk: Desk { ledges, areas, units: 1.0, size: 1.0, feet: &FEET },
            at: (1270.0, FLOOR),
            on: None,
            is_wary: false,
            pointer: Some((900.0, 750.0)),
            rests: Duration::from_secs(50),
            idle: Duration::ZERO,
            new: None,
            into: &[],
        }
    }

    fn pair(sight: Sight) -> Sight {
        Sight { desk: Desk { feet: &[83.0, 247.0], ..sight.desk }, ..sight }
    }

    #[test]
    fn it_does_more_of_what_it_is_taken_with() {
        let ledges = [ledge(1, 1000.0, 450.0, 420.0), ledge(2, 450.0, 300.0, 600.0)];
        let times = |into| {
            let sight = Sight { into, ..sight(&ledges, &[SCREEN]) };
            let picks = (1..1000)
                .filter_map(|mascot| pick(&sight, &traits(mascot), None, &mut Dice::new(Uuid::from_u128(mascot), 1)));
            picks.filter(|(name, _)| pastime(name) == Some(Pastime::Pointer)).count()
        };
        let (before, after) = (times(&[]), times(&[Pastime::Pointer]));
        assert!(before > 50 && after > before * 3 / 2 && after < 900, "{before} and {after}");
    }

    #[test]
    fn two_go_where_both_have_room() {
        let ledges = [ledge(1, 1000.0, 450.0, 420.0), ledge(2, 450.0, 300.0, 600.0), ledge(3, 100.0, 500.0, 150.0)];
        let sight = pair(sight(&ledges, &[SCREEN]));
        for mascot in 1..400 {
            let mut dice = Dice::new(Uuid::from_u128(mascot), 1);
            let (name, steps) = pick(&sight, &traits(mascot), None, &mut dice).unwrap();
            for step in steps {
                match step {
                    Step::Walk(x) => assert!(x + 83.0 >= HALF && x + 247.0 <= 1600.0 - HALF, "{name}: {x}"),
                    Step::Leap(_, ledge) => assert_ne!(ledge.unwrap().id, 3, "{name}"),
                    _ => {}
                }
            }
        }
        let steps = shows_pointer(&sight, &mut Dice::new(Uuid::nil(), 1)).unwrap();
        let Step::Walk(x) = steps[1] else { panic!("{steps:?}") };
        assert!([83.0, 247.0].iter().all(|foot| (x + foot - 900.0).abs() >= BESIDE), "{x}");
    }

    fn traits(mascot: u128) -> Traits {
        Traits::of(Uuid::from_u128(mascot * 7919), &Nature::default())
    }

    /// The names of all that anyone does here.
    fn seen(sight: &Sight) -> HashSet<&'static str> {
        let picks = (1..400).filter_map(|mascot| {
            let mut dice = Dice::new(Uuid::from_u128(mascot), 1);
            pick(sight, &traits(mascot), None, &mut dice)
        });
        picks.map(|(name, _)| name).collect()
    }

    #[test]
    fn everything_happens_somewhere() {
        let ledges = [ledge(1, 1000.0, 450.0, 420.0), ledge(2, 450.0, 300.0, 600.0)];
        let mut all = seen(&sight(&ledges, &[SCREEN]));
        all.extend(seen(&sight(&ledges, &[SCREEN, NEXT])));
        all.extend(seen(&Sight { new: Some(ledges[0]), ..sight(&ledges, &[SCREEN]) }));
        all.extend(seen(&Sight { idle: AWAY, ..sight(&ledges, &[SCREEN]) }));
        all.extend(seen(&pair(sight(&ledges, &[SCREEN]))));
        let missing: Vec<_> = ANTICS.iter().map(|antic| antic.name).filter(|name| !all.contains(name)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn there_is_something_to_do_also_on_an_empty_desktop() {
        let sight = Sight { pointer: None, ..sight(&[], &[SCREEN]) };
        assert!(seen(&sight).len() >= 3);
    }

    #[test]
    fn it_leaps_only_where_it_can_stand_and_never_goes_out_of_reach() {
        let ledges = [ledge(1, 1000.0, 450.0, 420.0), ledge(2, 300.0, 300.0, 600.0), ledge(3, 700.0, 380.0, 500.0)];
        for areas in [&[SCREEN][..], &[SCREEN, NEXT]] {
            let sight = sight(&ledges, areas);
            for mascot in 1..400 {
                let mut dice = Dice::new(Uuid::from_u128(mascot), 1);
                let (name, steps) = pick(&sight, &traits(mascot), None, &mut dice).unwrap();
                for step in steps {
                    match step {
                        Step::Leap((x, y), Some(ledge)) => {
                            assert!(sight.desk.holds(&ledge, x) && y == sight.desk.y_on(&ledge), "{name}");
                        }
                        Step::Leap((x, _), None) | Step::Walk(x) => {
                            let foot = x + FEET[0];
                            assert!((-150.0..=3350.0).contains(&foot), "{name}: {foot}");
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    #[test]
    fn it_does_not_sit_on_what_the_person_points_at() {
        let sight = sight(&[], &[SCREEN]);
        for steps in
            [stalks(&sight, &mut Dice::new(Uuid::nil(), 1)), goes_after(&sight, &mut Dice::new(Uuid::nil(), 1))]
        {
            for step in steps.unwrap() {
                if let Step::Walk(x) | Step::Leap((x, _), _) = step {
                    assert!((x + FEET[0] - 900.0).abs() >= BESIDE);
                }
            }
        }
    }

    #[test]
    fn it_stays_on_the_window_that_the_person_has_put_it_on() {
        let ledges = [ledge(1, 400.0, 450.0, 700.0), ledge(2, 1000.0, 300.0, 400.0)];
        let sight = Sight {
            on: Some(ledges[0]),
            at: (453.0, 450.0 - 231.0),
            new: Some(ledges[1]),
            ..sight(&ledges, &[SCREEN])
        };
        for mascot in 1..200 {
            let mut dice = Dice::new(Uuid::from_u128(mascot), 1);
            let Some((name, steps)) = pick(&sight, &traits(mascot), None, &mut dice) else { continue };
            for step in steps {
                assert!(!matches!(step, Step::Leap(..) | Step::Appear(..)), "{name}");
                if let Step::Walk(x) = step {
                    assert!(sight.desk.holds(&ledges[0], x), "{name}");
                }
            }
        }
    }

    #[test]
    fn it_flees_to_the_side_that_is_away_from_the_pointer() {
        let from =
            |x| flees(&Sight { at: (600.0, FLOOR), pointer: Some((x, 800.0)), ..sight(&[], &[SCREEN]) }).unwrap()[0];
        assert_eq!((from(700.0), from(1000.0)), (Step::Walk(780.0), Step::Walk(420.0)));
        // With its back to the wall there is nowhere to go.
        assert_eq!(flees(&Sight { pointer: Some((1400.0, 800.0)), ..sight(&[], &[SCREEN]) }), None);
    }
}
