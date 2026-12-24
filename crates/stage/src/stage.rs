use crate::{
    Event, Frame, SIZE,
    overlay::{Painter, time_left},
    window::Window,
};
use anone_core::Scene;
use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

/// How often to look at the pointer, where the window has to be told whether to let clicks through.
const LOOK: Duration = Duration::from_millis(80);
/// How often to look whether the time that is left reads differently.
const COUNT_DOWN: Duration = Duration::from_secs(10);
/// How long the window has to stay somewhere before that is its place.
const SETTLED: Duration = Duration::from_millis(300);

pub struct Options {
    /// The catalog.json of the models. Only read with the feature `ambit`.
    pub catalog: PathBuf,
    /// Where the window was the last time.
    pub position: Option<(f64, f64)>,
}

/// The window, and all that is in it.
pub struct Stage {
    window: Window,
    painter: Painter,
    scene: Scene,
    put_away: bool,
    shown: bool,
    painted: Option<Painted>,
    /// Where the window was last seen, and since when.
    place: (f64, f64, Instant),
    /// The place that the caller knows.
    told: (f64, f64),
    #[cfg(feature = "ambit")]
    artist: crate::artist::Artist,
}

/// What the overlay was painted from.
#[derive(PartialEq)]
struct Painted {
    scene: Scene,
    left: Option<String>,
    scale: f64,
    bodies: bool,
}

impl Stage {
    /// `tell` is called on the main thread, and must not call back right away.
    pub fn new(options: Options, tell: impl Fn(Event) + 'static) -> Result<Self, String> {
        let window = Window::new(Box::new(tell))?;
        if let Some((x, y)) = options.position {
            window.move_to(x, y);
        }
        if options.position.is_none() || !is_on_screen(&window) {
            to_corner(&window);
        }
        let Frame { x, y, .. } = window.frame();
        Ok(Self {
            window,
            painter: Painter::new(),
            scene: Scene::default(),
            put_away: false,
            shown: false,
            painted: None,
            place: (x, y, Instant::now()),
            told: (x, y),
            #[cfg(feature = "ambit")]
            artist: crate::artist::Artist::new(options.catalog),
        })
    }

    /// The window, to put something beside it or to open a menu. A menu runs a loop of its own, so do not hold on to the
    /// stage meanwhile.
    pub fn window(&self) -> Window {
        self.window.clone()
    }

    /// Where the window is, what is free on the screen it is on, and how much of a [`Frame`] a logical pixel is.
    pub fn surroundings(&self) -> (Frame, Option<Frame>, f64) {
        let frame = self.window.frame();
        let areas = self.window.areas();
        let shared = |area: &Frame| {
            let width = (area.x + area.width).min(frame.x + frame.width) - area.x.max(frame.x);
            let height = (area.y + area.height).min(frame.y + frame.height) - area.y.max(frame.y);
            width.max(0.0) * height.max(0.0)
        };
        let area = areas.into_iter().max_by(|a, b| shared(a).total_cmp(&shared(b)));
        (frame, area, self.window.units())
    }

    /// The place of the window, once the person has moved it.
    pub fn moved(&mut self) -> Option<(f64, f64)> {
        let (x, y, since) = self.place;
        if self.told == (x, y) || since.elapsed() < SETTLED {
            return None;
        }
        self.told = (x, y);
        Some(self.told)
    }

    /// Shows exactly `scene`, or nothing while it is put away. Says when to call again even if nothing has changed.
    pub fn tick(&mut self, scene: &Scene, put_away: bool) -> Option<Duration> {
        if self.scene != *scene {
            self.scene = scene.clone();
        }
        self.put_away = put_away;
        if self.put_away || self.scene == Scene::default() {
            if self.shown {
                self.window.hide();
                // Or it would be there for a moment when the window comes back.
                #[cfg(feature = "ambit")]
                self.window.clear_picture();
                self.shown = false;
            }
            return None;
        }
        self.paint();
        if !self.shown {
            // Some window managers find a new place for a window that comes back.
            let (x, y, _) = self.place;
            self.window.show();
            self.window.move_to(x, y);
            if !is_on_screen(&self.window) {
                to_corner(&self.window);
            }
            self.shown = true;
        }

        let mut pauses = [None; 4];
        #[cfg(feature = "ambit")]
        {
            pauses[0] = self.artist.draw(&self.window, &self.scene);
            // It may just have given up.
            self.paint();
        }
        let Frame { x, y, .. } = self.window.frame();
        if (self.place.0, self.place.1) != (x, y) {
            self.place = (x, y, Instant::now());
        }
        pauses[1] = (self.told != (x, y)).then_some(SETTLED);
        pauses[2] = self.window.follow_pointer().then_some(LOOK);
        pauses[3] = self.scene.cushion.as_ref().and_then(|cushion| cushion.until).map(|_| COUNT_DOWN);
        pauses.into_iter().flatten().min()
    }

    fn paint(&mut self) {
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
        let wanted = Painted {
            scene: self.scene.clone(),
            left: self.scene.cushion.as_ref().and_then(|c| c.until).map(|until| time_left(until, now)),
            scale: self.window.scale(),
            #[cfg(feature = "ambit")]
            bodies: self.artist.has_given_up(),
            #[cfg(not(feature = "ambit"))]
            bodies: true,
        };
        if self.painted.as_ref() != Some(&wanted) {
            self.window.set_overlay(self.painter.paint(&wanted.scene, now, wanted.scale, wanted.bodies));
            self.painted = Some(wanted);
        }
    }
}

fn is_on_screen(window: &Window) -> bool {
    let frame = window.frame();
    window.areas().iter().any(|area| area.contains(&frame))
}

/// The bottom right of the main screen.
fn to_corner(window: &Window) {
    if let Some(area) = window.areas().first() {
        let units = window.units();
        window.move_to(area.x + area.width - SIZE.0 * units, area.y + area.height - SIZE.1 * units);
    }
}
