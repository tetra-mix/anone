use anone_behavior::Touch;
use std::{
    cell::{Cell, RefCell},
    time::{Duration, Instant},
};
use uuid::Uuid;

/// How far the pointer goes, in logical pixels, before a press becomes a drag.
const DRAG_FROM: f64 = 6.0;
/// How long a press takes hold of a mascot. The systems use about the same, so that a slow click is still a click.
const HOLD: Duration = Duration::from_millis(500);
/// A stroke goes there and back, each way this far in logical pixels, and all of it within a moment.
const STROKE: f64 = 12.0;
const THERE_AND_BACK: Duration = Duration::from_millis(800);
/// Going on with it counts as another one after this long.
const STROKES_APART: Duration = Duration::from_millis(1500);
/// A hand that turns round is still for a moment, and strokes all the same.
const STROKES_ON: Duration = Duration::from_millis(900);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Mascot(Uuid),
    /// What the own mascot has left here. It tells where the mascot is.
    Cushion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Click(Target),
    /// The person asks what there is to do with it.
    Menu(Target),
    /// Something about the window is different, so call `Stage::tick` soon.
    Changed,
}

/// A part of the window that takes the pointer, in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub target: Target,
}

impl Hit {
    fn contains(&self, x: f64, y: f64) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// What the pointer does to a mascot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Felt {
    Touch(Uuid, Touch),
    LetGo,
}

#[derive(Clone, Copy)]
struct Press {
    x: f64,
    y: f64,
    target: Target,
    at: Instant,
    /// It has taken hold of the mascot.
    holds: bool,
    /// The window follows the pointer.
    drags: bool,
}

/// The way of the pointer over a mascot, without a button.
#[derive(Clone, Copy, Default)]
struct Stroke {
    over: Option<(Uuid, f64, f64)>,
    /// How far it has gone one way, to the side and down.
    runs: [f64; 2],
    /// When it last turned round after going far enough.
    turned: [Option<Instant>; 2],
    told: Option<Instant>,
    /// Whom it last stroked, and when.
    last: Option<(Uuid, Instant)>,
}

/// Makes clicks, touches and drags of what the pointer does. Positions are logical pixels of the window.
pub struct Input {
    pub hits: RefCell<Vec<Hit>>,
    pressed: Cell<Option<Press>>,
    stroke: Cell<Stroke>,
    /// Whether there is someone who feels a touch. Otherwise every press is a click.
    pub feels: Cell<bool>,
    felt: RefCell<Vec<Felt>>,
    tell: Box<dyn Fn(Event)>,
}

impl Input {
    pub fn new(tell: Box<dyn Fn(Event)>) -> Self {
        Self {
            hits: RefCell::default(),
            pressed: Cell::new(None),
            stroke: Cell::default(),
            feels: Cell::new(false),
            felt: RefCell::default(),
            tell,
        }
    }

    pub fn tell(&self, event: Event) {
        (self.tell)(event);
    }

    pub fn target(&self, x: f64, y: f64) -> Option<Target> {
        self.hits.borrow().iter().find(|hit| hit.contains(x, y)).map(|hit| hit.target)
    }

    /// Whether the pointer may be on its way to something.
    #[cfg_attr(not(feature = "ambit"), allow(dead_code))]
    pub fn is_near(&self, x: f64, y: f64) -> bool {
        const REACH: f64 = 40.0;
        let wider = |hit: &Hit| Hit {
            x: hit.x - REACH,
            y: hit.y - REACH,
            width: hit.width + 2.0 * REACH,
            height: hit.height + 2.0 * REACH,
            ..*hit
        };
        self.hits.borrow().iter().any(|hit| wider(hit).contains(x, y))
    }

    pub fn press(&self, x: f64, y: f64, now: Instant) {
        self.pressed.set(self.target(x, y).map(|target| Press { x, y, target, at: now, holds: false, drags: false }));
        self.stroke.take();
    }

    /// Takes hold of a mascot once the button has been down on it for long enough. Call it again and again.
    pub fn hold(&self, now: Instant) {
        if let Some(press) = self.pressed.get().filter(|press| now - press.at >= HOLD) {
            self.pressed.set(Some(self.grab(press)));
        }
    }

    fn grab(&self, press: Press) -> Press {
        let Target::Mascot(mascot) = press.target else { return press };
        if press.holds || press.drags || !self.feels.get() {
            return press;
        }
        self.felt.borrow_mut().push(Felt::Touch(mascot, Touch::Grab));
        Press { holds: true, ..press }
    }

    /// Tells strokes from where the pointer is. Call it again and again.
    #[cfg_attr(not(feature = "ambit"), allow(dead_code))]
    pub fn hover(&self, x: f64, y: f64, now: Instant) {
        let mut stroke = self.stroke.get();
        let over = match self.target(x, y) {
            Some(Target::Mascot(mascot)) if self.pressed.get().is_none() => mascot,
            _ => {
                self.stroke.set(Stroke { told: stroke.told, last: stroke.last, ..Stroke::default() });
                return;
            }
        };
        let before = stroke.over.replace((over, x, y));
        let Some((_, last_x, last_y)) = before.filter(|(mascot, ..)| *mascot == over) else {
            self.stroke.set(Stroke { over: stroke.over, told: stroke.told, last: stroke.last, ..Stroke::default() });
            return;
        };
        let mut is_stroke = false;
        for (axis, went) in [x - last_x, y - last_y].into_iter().enumerate() {
            if went * stroke.runs[axis] < 0.0 {
                if stroke.runs[axis].abs() >= STROKE {
                    stroke.turned[axis] = Some(now);
                }
                stroke.runs[axis] = 0.0;
            }
            stroke.runs[axis] += went;
            let turned = stroke.turned[axis].is_some_and(|at| now - at <= THERE_AND_BACK);
            is_stroke |= turned && stroke.runs[axis].abs() >= STROKE;
        }
        if is_stroke {
            stroke.last = Some((over, now));
        }
        if is_stroke && stroke.told.is_none_or(|at| now - at >= STROKES_APART) {
            stroke.told = Some(now);
            self.felt.borrow_mut().push(Felt::Touch(over, Touch::Stroke));
        }
        self.stroke.set(stroke);
    }

    /// Whom the hand strokes right now.
    #[cfg_attr(not(feature = "ambit"), allow(dead_code))]
    pub fn strokes(&self, now: Instant) -> Option<Uuid> {
        self.stroke.get().last.filter(|(_, at)| now - *at < STROKES_ON).map(|(mascot, _)| mascot)
    }

    /// Whether the window follows the pointer. The system may not tell when that ends.
    #[cfg_attr(not(all(target_os = "linux", feature = "ambit")), allow(dead_code))]
    pub fn drags(&self) -> bool {
        self.pressed.get().is_some_and(|press| press.drags)
    }

    /// What was felt since the last call.
    #[cfg_attr(not(feature = "ambit"), allow(dead_code))]
    pub fn felt(&self) -> Vec<Felt> {
        self.felt.take()
    }

    /// The press is over, and with it the hold.
    fn end(&self) -> Option<Press> {
        let press = self.pressed.take()?;
        if press.holds {
            self.felt.borrow_mut().push(Felt::LetGo);
        }
        Some(press)
    }

    /// Says once that the window is to follow the pointer from now on, and how far that is ahead already. Whoever is moved is
    /// held until the button is up, and a press is no click any more.
    pub fn moved(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let press = self.pressed.get().filter(|press| !press.drags)?;
        let ahead = (x - press.x, y - press.y);
        if ahead.0.hypot(ahead.1) < DRAG_FROM {
            return None;
        }
        self.pressed.set(Some(Press { drags: true, ..self.grab(press) }));
        Some(ahead)
    }

    pub fn release(&self, now: Instant) {
        self.hold(now);
        if let Some(press) = self.end().filter(|press| !press.holds && !press.drags) {
            self.tell(Event::Click(press.target));
        }
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn cancel(&self) {
        self.end();
    }

    pub fn menu(&self, x: f64, y: f64) {
        if let Some(target) = self.target(x, y) {
            self.tell(Event::Menu(target));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn a_press_is_a_click_or_a_drag() {
        let now = Instant::now();
        let told = Rc::new(RefCell::new(Vec::new()));
        let log = told.clone();
        let input = Input::new(Box::new(move |event| log.borrow_mut().push(event)));
        let mascot = Target::Mascot(Uuid::from_u128(1));
        *input.hits.borrow_mut() = vec![Hit { x: 10.0, y: 10.0, width: 50.0, height: 50.0, target: mascot }];

        input.press(20.0, 20.0, now);
        assert_eq!(input.moved(23.0, 22.0), None);
        input.release(now);
        assert_eq!(told.take(), [Event::Click(mascot)]);

        input.press(20.0, 20.0, now);
        assert_eq!(input.moved(30.0, 20.0), Some((10.0, 0.0)));
        assert_eq!(input.moved(40.0, 20.0), None);
        input.release(now);
        // Beside the mascot.
        input.press(5.0, 5.0, now);
        input.release(now);
        input.menu(5.0, 5.0);
        assert_eq!(told.take(), []);
        input.menu(20.0, 20.0);
        assert_eq!(told.take(), [Event::Menu(mascot)]);
    }

    const MASCOT: Uuid = Uuid::from_u128(1);

    /// One mascot from 0 to 100 that feels what happens to it.
    fn touchable() -> (Input, Rc<RefCell<Vec<Event>>>) {
        let told = Rc::new(RefCell::new(Vec::new()));
        let log = told.clone();
        let input = Input::new(Box::new(move |event| log.borrow_mut().push(event)));
        let target = Target::Mascot(MASCOT);
        input.hits.replace(vec![Hit { x: 0.0, y: 0.0, width: 100.0, height: 100.0, target }]);
        input.feels.set(true);
        (input, told)
    }

    #[test]
    fn a_long_press_takes_hold_and_is_no_click() {
        let (input, told) = touchable();
        let start = Instant::now();
        let after = |ms| start + Duration::from_millis(ms);
        let grab = Felt::Touch(MASCOT, Touch::Grab);

        input.press(20.0, 20.0, start);
        input.hold(after(499));
        input.release(after(499));
        assert_eq!((told.take().len(), input.felt()), (1, vec![]));

        input.press(20.0, 20.0, start);
        assert_eq!(input.moved(25.0, 20.0), None);
        input.hold(after(500));
        input.hold(after(600));
        assert_eq!(input.felt(), [grab]);
        input.release(after(700));
        assert_eq!((told.take(), input.felt()), (vec![], vec![Felt::LetGo]));

        // Nobody looked in between.
        input.press(20.0, 20.0, start);
        input.release(after(501));
        assert_eq!((told.take(), input.felt()), (vec![], vec![grab, Felt::LetGo]));

        // Whoever is moved is held at once, and all the way.
        for holds in [499, 500] {
            input.press(20.0, 20.0, start);
            input.hold(after(holds));
            assert_eq!(input.moved(26.0, 20.0), Some((6.0, 0.0)));
            assert_eq!(input.felt(), [grab]);
            input.hold(after(900));
            assert!(input.drags() && input.felt().is_empty() && input.moved(60.0, 20.0).is_none());
            input.release(after(900));
            assert_eq!((told.take(), input.felt(), input.drags()), (vec![], vec![Felt::LetGo], false));
        }

        input.feels.set(false);
        input.press(20.0, 20.0, start);
        input.release(after(5000));
        assert_eq!((told.take().len(), input.felt()), (1, vec![]));
    }

    #[test]
    fn a_stroke_goes_there_and_back() {
        let run = |every: u64, places: &[(f64, f64)]| {
            let (input, _) = touchable();
            let start = Instant::now();
            for (step, (x, y)) in places.iter().enumerate() {
                input.hover(*x, *y, start + Duration::from_millis(every * step as u64));
            }
            input.felt().len()
        };
        assert_eq!(run(100, &[(20.0, 50.0), (35.0, 50.0), (20.0, 50.0)]), 1);
        assert_eq!(run(100, &[(50.0, 20.0), (50.0, 35.0), (50.0, 20.0)]), 1, "up and down too");
        assert_eq!(run(100, &[(20.0, 50.0), (31.0, 50.0), (20.0, 50.0)]), 0, "too short");
        assert_eq!(run(100, &[(0.0, 50.0), (40.0, 50.0), (99.0, 50.0)]), 0, "only passes by");
        assert_eq!(run(900, &[(20.0, 50.0), (35.0, 50.0), (28.0, 50.0), (20.0, 50.0)]), 0, "too slow");
        let again: Vec<_> = (0..40).map(|step| (if step % 2 == 0 { 20.0 } else { 40.0 }, 50.0)).collect();
        assert_eq!(run(100, &again), 3, "in four seconds");

        let (input, _) = touchable();
        let start = Instant::now();
        for (step, (x, y)) in again.iter().enumerate() {
            let now = start + Duration::from_millis(100 * step as u64);
            input.hover(*x, *y, now);
            assert_eq!(input.strokes(now), (step >= 2).then_some(MASCOT), "without a gap");
        }
        assert_eq!(input.strokes(start + Duration::from_millis(4900)), None);
    }
}
