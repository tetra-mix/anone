use crate::{SIZE, Wishes, cast::Cast, director::Director, input::Felt, trip::Ground, window::Window};
use ambit::{Error, Rect, Renderer};
use anone_behavior::Heard;
use anone_core::{Place, Scene};
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

const IDLE: Duration = Duration::from_millis(66);
const LIVELY: Duration = Duration::from_millis(33);
const SHORTEST: Duration = Duration::from_millis(16);
/// How long the rate stays up after something has changed.
const LIVELY_FOR: Duration = Duration::from_secs(3);
/// How often to look whether something is still in front of the mascots.
const COVERED: Duration = Duration::from_millis(200);
/// Between two attempts, after the renderer has failed.
const RETRY: Duration = Duration::from_secs(1);
const ATTEMPTS: u32 = 3;

/// The square a mascot is drawn in, in logical pixels of the window.
const SIDE: f64 = 166.0;
const TOP: f64 = 96.0;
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
    director: Director,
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
        Self { catalog, picture: None, director: Director::default(), failures: 0, retry_at: None }
    }

    /// After several failures in a row, someone else has to draw the mascots.
    pub fn has_given_up(&self) -> bool {
        self.failures >= ATTEMPTS
    }

    /// The person has taken hold of the window.
    pub fn disturb(&mut self) {
        self.director.disturb(Instant::now());
    }

    /// What has happened to whom since the last call, as far as it may leave a trace.
    pub fn deeds(&mut self) -> Vec<(uuid::Uuid, anone_core::types::Deed)> {
        self.director.deeds()
    }

    /// What the own mascot has told since the last call.
    pub fn told(&mut self) -> Vec<(uuid::Uuid, anone_core::types::TaleKind)> {
        self.director.told()
    }

    /// The person has begun to work, or has their hands free again.
    pub fn set_hushed(&mut self, hushed: bool) {
        self.director.set_hushed(hushed, Instant::now());
    }

    /// The person says something to everyone here.
    pub fn hear(&mut self, heard: Heard) {
        self.director.hear(heard);
    }

    /// What a mascot says, other than an answer to the person alone.
    pub fn line(&self) -> Option<(Place, std::borrow::Cow<'static, str>)> {
        self.director.line().filter(|_| !self.has_given_up())
    }

    /// Where the window is to go, in logical pixels from the left.
    pub fn x(&self) -> Option<f64> {
        self.director.x(Instant::now())
    }

    /// Draws one picture. Says when the next one is due.
    pub fn draw(
        &mut self,
        window: &Window,
        scene: &Scene,
        wishes: Wishes,
        answers: Option<Place>,
        ground: Option<Ground>,
    ) -> Option<Duration> {
        window.input().feels.set(!self.has_given_up());
        if self.has_given_up() {
            return None;
        }
        let now = Instant::now();
        if let Some(wait) = self.retry_at.and_then(|at| at.checked_duration_since(now)) {
            return Some(wait);
        }
        // A window that moves reports that, and would be drawn again each time.
        if let Some(wait) = self.picture.as_ref().and_then(|picture| picture.wait(scene, now)) {
            return Some(wait);
        }
        let director = &mut self.director;
        director.set(scene, wishes.heed, answers, window.reduced_motion(), now);
        director.set_typed(wishes.typed);
        let (input, pointer) = (window.input(), window.pointer());
        input.hold(now);
        if let Some((x, y)) = pointer {
            input.hover(x, y, now);
        }
        for felt in input.felt() {
            match felt {
                Felt::Touch(mascot, touch) => {
                    if let Some(actor) = scene.actors.iter().find(|actor| actor.mascot_id == mascot) {
                        director.touch(actor.place, touch, now);
                    }
                }
                Felt::LetGo => director.let_go(now),
            }
        }
        director.set_ground(wishes.roams, ground, pointer.is_some_and(|(x, y)| input.is_near(x, y)));
        let result = match &mut self.picture {
            Some(picture) => picture.draw(window, scene, director, now),
            None => Picture::new(window, &self.catalog, now)
                .and_then(|picture| self.picture.insert(picture).draw(window, scene, director, now)),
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

    /// How long the last picture is still good for.
    fn wait(&self, scene: &Scene, now: Instant) -> Option<Duration> {
        let until = self.drawn? + SHORTEST;
        (self.scene.as_ref() == Some(scene)).then(|| until.checked_duration_since(now)).flatten()
    }

    fn draw(
        &mut self,
        window: &Window,
        scene: &Scene,
        director: &mut Director,
        now: Instant,
    ) -> Result<Option<Duration>, Error> {
        if self.scene.as_ref() != Some(scene) {
            self.cast.set(scene, window.reduced_motion())?;
            self.scene = Some(scene.clone());
            self.lively_until = now + LIVELY_FOR;
        }
        let nobody = scene.actors.is_empty();
        if nobody || !window.is_seen() {
            window.clear_picture();
            self.drawn = None;
            return Ok((!nobody).then_some(COVERED));
        }

        for (place, motion) in director.advance(now) {
            self.cast.play(place, motion, now);
        }
        for actor in &scene.actors {
            self.cast.pose(actor.place, director.face(actor.place), director.dozes(actor.place))?;
        }

        let scale = window.scale();
        let edge = |at: f64| (at * scale).round() as i32;
        self.cast.renderer().resize(edge(SIZE.0), edge(SIZE.1))?;
        let place = |place| {
            let (right, up) = director.shift(place, now);
            let (left, top) = (left(place) + right, TOP - up);
            let (x, y) = (edge(left), edge(top));
            Rect { x, y, width: edge(left + SIDE) - x, height: edge(top + SIDE) - y }
        };
        let step = self.drawn.map_or(Duration::ZERO, |drawn| now - drawn);
        match self.cast.draw(place, step, now) {
            Ok(()) => window.show_picture(self.cast.renderer())?,
            Err(Error::NoTarget) => {}
            Err(error) => return Err(error),
        }
        self.drawn = Some(now);
        Ok(Some(if now < self.lively_until || director.is_busy(now) { LIVELY } else { IDLE }))
    }
}
