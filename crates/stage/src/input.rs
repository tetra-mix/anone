use std::cell::{Cell, RefCell};
use uuid::Uuid;

/// How far the pointer goes, in logical pixels, before a press becomes a drag.
const DRAG_FROM: f64 = 6.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Mascot(Uuid),
    /// A message or the cushion. The home tells more.
    Home,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    Click(Target),
    Menu,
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

/// Makes clicks and drags of what the pointer does. Positions are logical pixels of the window.
pub struct Input {
    pub hits: RefCell<Vec<Hit>>,
    /// Where the button went down, and on what.
    pressed: Cell<Option<(f64, f64, Target)>>,
    tell: Box<dyn Fn(Event)>,
}

impl Input {
    pub fn new(tell: Box<dyn Fn(Event)>) -> Self {
        Self { hits: RefCell::default(), pressed: Cell::new(None), tell }
    }

    pub fn tell(&self, event: Event) {
        (self.tell)(event);
    }

    pub fn target(&self, x: f64, y: f64) -> Option<Target> {
        self.hits.borrow().iter().find(|hit| hit.contains(x, y)).map(|hit| hit.target)
    }

    /// Whether the pointer may be on its way to something.
    #[cfg(feature = "ambit")]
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

    pub fn press(&self, x: f64, y: f64) {
        self.pressed.set(self.target(x, y).map(|target| (x, y, target)));
    }

    /// Says once that the window is to follow the pointer from now on, and how far that is ahead already. The press is then
    /// over.
    pub fn moved(&self, x: f64, y: f64) -> Option<(f64, f64)> {
        let (from_x, from_y, _) = self.pressed.get()?;
        let ahead = (x - from_x, y - from_y);
        if ahead.0.hypot(ahead.1) < DRAG_FROM {
            return None;
        }
        self.pressed.set(None);
        Some(ahead)
    }

    pub fn release(&self) {
        if let Some((_, _, target)) = self.pressed.take() {
            self.tell(Event::Click(target));
        }
    }

    #[cfg_attr(not(target_os = "windows"), allow(dead_code))]
    pub fn cancel(&self) {
        self.pressed.set(None);
    }

    pub fn menu(&self, x: f64, y: f64) {
        if self.target(x, y).is_some() {
            self.tell(Event::Menu);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    #[test]
    fn a_press_is_a_click_or_a_drag() {
        let told = Rc::new(RefCell::new(Vec::new()));
        let log = told.clone();
        let input = Input::new(Box::new(move |event| log.borrow_mut().push(event)));
        let mascot = Target::Mascot(Uuid::from_u128(1));
        *input.hits.borrow_mut() = vec![Hit { x: 10.0, y: 10.0, width: 50.0, height: 50.0, target: mascot }];

        input.press(20.0, 20.0);
        assert_eq!(input.moved(23.0, 22.0), None);
        input.release();
        assert_eq!(told.take(), [Event::Click(mascot)]);

        input.press(20.0, 20.0);
        assert_eq!(input.moved(30.0, 20.0), Some((10.0, 0.0)));
        assert_eq!(input.moved(40.0, 20.0), None);
        input.release();
        // Beside the mascot.
        input.press(5.0, 5.0);
        input.release();
        input.menu(5.0, 5.0);
        assert_eq!(told.take(), []);
        input.menu(20.0, 20.0);
        assert_eq!(told.take(), [Event::Menu]);
    }
}
