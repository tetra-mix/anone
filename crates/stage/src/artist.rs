use crate::{SIZE, cast::Cast, window::Window};
use ambit::{Error, Rect, Renderer};
use anone_core::{Place, Scene};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const IDLE: Duration = Duration::from_millis(66);
const LIVELY: Duration = Duration::from_millis(33);
/// How long the rate stays up after something has changed.
const LIVELY_FOR: Duration = Duration::from_secs(3);
/// How often to look whether something is still in front of the mascots.
const COVERED: Duration = Duration::from_millis(200);
/// Between two attempts, after the renderer has failed.
const RETRY: Duration = Duration::from_secs(1);
const ATTEMPTS: u32 = 3;

/// The square a mascot is drawn in, in logical pixels of the window.
const SIDE: f64 = 166.0;
const TOP: f64 = 46.0;
fn left(place: Place) -> f64 {
    match place {
        Place::Own => SIZE.0 - SIDE,
        Place::Guest => 0.0,
    }
}

/// Draws the mascots with Ambit.
pub struct Artist {
    catalog: PathBuf,
    picture: Option<Picture>,
    failures: u32,
    retry_at: Option<Instant>,
}

struct Picture {
    cast: Cast,
    /// What the cast was last given.
    scene: Option<Scene>,
    drawn: Option<Instant>,
    lively_until: Instant,
}

impl Artist {
    pub fn new(catalog: PathBuf) -> Self {
        Self { catalog, picture: None, failures: 0, retry_at: None }
    }

    /// After several failures in a row, someone else has to draw the mascots.
    pub fn has_given_up(&self) -> bool {
        self.failures >= ATTEMPTS
    }

    /// Draws one picture. Says when the next one is due.
    pub fn draw(&mut self, window: &Window, scene: &Scene) -> Option<Duration> {
        if self.has_given_up() {
            return None;
        }
        let now = Instant::now();
        if let Some(wait) = self.retry_at.and_then(|at| at.checked_duration_since(now)) {
            return Some(wait);
        }
        let result = match &mut self.picture {
            Some(picture) => picture.draw(window, scene, now),
            None => Picture::new(window, &self.catalog, now)
                .and_then(|picture| self.picture.insert(picture).draw(window, scene, now)),
        };
        match result {
            Ok(pause) => {
                self.failures = 0;
                pause
            }
            Err(error) => {
                eprintln!("the mascots could not be drawn: {error}");
                // Whatever it was, a new one starts from a known state.
                self.picture = None;
                window.clear_picture();
                self.failures += 1;
                self.retry_at = Some(now + RETRY);
                Some(RETRY)
            }
        }
    }
}

impl Picture {
    fn new(window: &Window, catalog: &std::path::Path, now: Instant) -> Result<Self, Error> {
        let cast = Cast::new(Renderer::new(window.surface()?, catalog)?);
        Ok(Self { cast, scene: None, drawn: None, lively_until: now })
    }

    fn draw(&mut self, window: &Window, scene: &Scene, now: Instant) -> Result<Option<Duration>, Error> {
        if self.scene.as_ref() != Some(scene) {
            self.cast.set(scene, window.reduced_motion(), now)?;
            self.scene = Some(scene.clone());
            self.lively_until = now + LIVELY_FOR;
        }
        let nobody = scene.actors.is_empty();
        if nobody || !window.is_seen() {
            window.clear_picture();
            self.drawn = None;
            return Ok((!nobody).then_some(COVERED));
        }

        let scale = window.scale();
        let edge = |at: f64| (at * scale).round() as i32;
        self.cast.renderer().resize(edge(SIZE.0), edge(SIZE.1))?;
        let place = |place| {
            let (x, y) = (edge(left(place)), edge(TOP));
            Rect { x, y, width: edge(left(place) + SIDE) - x, height: edge(TOP + SIDE) - y }
        };
        let step = self.drawn.map_or(Duration::ZERO, |drawn| now - drawn);
        match self.cast.draw(place, step, now) {
            Ok(()) => window.show_picture(self.cast.renderer())?,
            Err(Error::NoTarget) => {}
            Err(error) => return Err(error),
        }
        self.drawn = Some(now);
        Ok(Some(if now < self.lively_until { LIVELY } else { IDLE }))
    }
}
