use crate::{
    SIZE, Wishes,
    antics::Show,
    cast::Cast,
    director::Director,
    gesture::Gesture,
    input::Felt,
    ledge::FEET,
    marks::Mark,
    shade::{self, Height},
    trip::{Ground, Roams},
    window::Window,
};
use ambit::{Error, Rect, Renderer};
use anone_behavior::{Dice, Heard, Traits, Without};
use anone_core::{Place, Scene, types::Pastime};
use std::{
    path::PathBuf,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const IDLE: Duration = Duration::from_millis(66);
const LIVELY: Duration = Duration::from_millis(33);
/// While a body swings, falls or trembles, which is over soon.
const QUICK: Duration = Duration::from_millis(18);
const SHORTEST: Duration = Duration::from_millis(16);
/// How long the rate stays up after something has changed.
const LIVELY_FOR: Duration = Duration::from_secs(3);
/// How often to look whether something is still in front of the mascots.
const COVERED: Duration = Duration::from_millis(200);
/// How often to move them on while they are put away, or cannot be drawn at all.
const UNSEEN: Duration = Duration::from_secs(1);
/// How long the renderer may have nowhere to draw to, although the window is to be seen, until that is a failure too.
const LOST: Duration = Duration::from_secs(10);

/// The square a mascot is drawn in, in logical pixels of the window.
pub(crate) const SIDE: f64 = 166.0;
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
    luck: Luck,
    /// Why it could not draw, until someone asks.
    trouble: Option<String>,
}

struct Picture {
    cast: Cast,
    /// What the cast was last given.
    scene: Option<Scene>,
    drawn: Option<Instant>,
    height: Height,
    /// When it was ready, which takes a while without a GPU.
    done: Instant,
    lively_until: Instant,
    /// The glass that says that the own mascot looks at a window is in the last picture.
    has_glass: bool,
    /// Since when there is nowhere to draw to.
    lost: Option<Instant>,
}

impl Artist {
    pub fn new(catalog: PathBuf) -> Self {
        let mut director = Director::default();
        let clock = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |time| time.as_secs());
        director.begins_with(clock as usize % 10_000);
        Self { catalog, picture: None, director, luck: Luck::default(), trouble: None }
    }

    /// After several failures in a row, someone else has to draw the mascots, until it works again.
    pub fn has_given_up(&self) -> bool {
        self.luck.has_run_out()
    }

    /// Why it could not draw since the last call.
    pub fn trouble(&mut self) -> Option<String> {
        self.trouble.take()
    }

    /// The person has taken hold of the window.
    pub fn disturb(&mut self) {
        self.director.disturb(Instant::now());
    }

    /// What has happened to whom since the last call, as far as it may leave a trace.
    pub fn deeds(&mut self) -> Vec<(uuid::Uuid, anone_core::types::Deed)> {
        self.director.deeds()
    }

    /// How they feel by now, once in a while.
    pub fn moods(&mut self) -> Vec<(uuid::Uuid, anone_core::types::Mood)> {
        self.director.moods()
    }

    /// Who has done what it had in mind since the last call, or could not.
    pub fn errands_done(&mut self) -> Vec<(uuid::Uuid, anone_core::types::ErrandDone)> {
        self.director.errands_done()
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
        self.director.hear(heard, Instant::now());
    }

    /// What a mascot says, other than an answer to the person alone.
    pub fn line(&self) -> Option<(Place, std::borrow::Cow<'static, str>)> {
        self.director.line().filter(|_| !self.has_given_up())
    }

    pub fn sleeps(&self, place: Place) -> bool {
        self.director.dozes(place)
    }

    /// Whether the person holds someone.
    pub fn is_held(&self) -> bool {
        self.director.is_held()
    }

    /// Whether someone was let go since the last call.
    pub fn was_let_go(&mut self) -> bool {
        self.director.was_let_go()
    }

    /// The own mascot looks at a window on that side, 1 for the right, or no longer.
    pub fn looks_at_window(&mut self, side: Option<f32>) {
        self.director.looks_at_window(side);
    }

    /// Whether the glass that says so is to be seen.
    pub fn has_glass(&self) -> bool {
        !self.has_given_up() && self.picture.as_ref().is_some_and(|picture| picture.has_glass)
    }

    /// Whether nobody wants anything of the own mascot, nor of a guest.
    pub fn may_play(&self) -> bool {
        !self.has_given_up() && self.director.may_play()
    }

    /// Whether it is awake too, and has nothing else to do.
    pub fn wants_to_play(&self) -> bool {
        self.director.wants_to_play()
    }

    /// What the own mascot is taken with right now.
    pub fn taken_with(&self) -> &[Pastime] {
        self.director.taken_with()
    }

    /// They do something for fun on the desktop.
    pub fn has_fun(&mut self, what: Pastime) {
        self.director.has_fun(what);
    }

    /// Whether they talk or play. What they do on the desktop goes on after that.
    pub fn is_engrossed(&self) -> bool {
        self.director.is_engrossed()
    }

    pub fn roams(&self) -> Roams {
        self.director.roams()
    }

    /// What it is like, and chance for one time.
    pub fn temper(&mut self) -> Option<(Traits, Dice)> {
        self.director.temper()
    }

    pub fn is_seen(&self) -> bool {
        self.director.is_seen()
    }

    /// Whether it is busy with something of its own on the desktop, and whether that is to get away from the pointer.
    pub fn plays(&mut self, plays: bool, flees: bool) {
        self.director.plays(plays, flees);
    }

    /// How it is while it stays somewhere.
    pub fn shows(&mut self, show: Option<Show>) {
        self.director.shows(show, Instant::now());
    }

    /// Whether it sets off to there, in logical pixels.
    pub fn walks_to(&mut self, x: f64) -> bool {
        self.director.walks_to(x, Instant::now())
    }

    pub fn walks(&self) -> bool {
        self.director.walks()
    }

    /// They fall, or leap to the right or the left, which `leaps` says.
    pub fn is_in_the_air(&mut self, falls: bool, leaps: Option<Option<bool>>) {
        self.director.takes_off(falls, leaps, Instant::now());
    }

    /// They are on the ground again, so fast in logical pixels in a second.
    pub fn lands(&mut self, speed: f64, was_fall: bool) {
        self.director.lands(speed, was_fall, Instant::now());
    }

    /// What they stand on has moved so far.
    pub fn rides(&mut self, went: (f64, f64)) {
        self.director.rides(went, Instant::now());
    }

    /// The signs beside the mascots.
    pub fn marks(&self) -> Vec<Mark> {
        if self.has_given_up() { Vec::new() } else { self.director.marks(Instant::now()) }
    }

    /// Where the window is to go, in logical pixels from the left.
    pub fn x(&self) -> Option<f64> {
        self.director.x(Instant::now())
    }

    /// Moves the mascots on, and draws one picture if someone can see it. Says when to go on.
    pub fn draw(
        &mut self,
        window: &Window,
        scene: &Scene,
        wishes: Wishes,
        answers: Option<Place>,
        ground: Option<Ground>,
    ) -> Option<Duration> {
        let has_given_up = self.has_given_up();
        window.input().feels.set(!has_given_up);
        let now = Instant::now();
        let retries = self.luck.waits(now);
        let is_seen = !wishes.put_away && retries.is_none() && window.is_seen();
        // A window that moves reports that, and would be drawn again each time.
        let drawn = self.picture.as_ref().filter(|_| is_seen);
        if let Some(wait) = drawn.and_then(|picture| picture.wait(scene, now)) {
            return Some(wait);
        }

        let director = &mut self.director;
        // What they do in an attempt may not be seen after all.
        director.set_seen(is_seen && !has_given_up, now);
        director.set(scene, wishes.heed, answers, window.reduced_motion(), now);
        director.set_typed(wishes.typed);
        let without = wishes.without;
        director.set_without(Without { magnifier: without.magnifier || wishes.lens_tells, ..without });
        window.attend();
        let (input, pointer) = (window.input(), window.pointer().filter(|_| is_seen));
        let (frame, units) = (window.frame(), window.units());
        director.set_window((frame.x / units, frame.y / units));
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
        let strokes = input.strokes(now).filter(|_| pointer.is_some());
        let stroked = strokes.and_then(|mascot| scene.actors.iter().find(|actor| actor.mascot_id == mascot));
        director.set_pointer(pointer, stroked.map(|actor| actor.place));
        // The simple drawings do not walk.
        let ground = ground.filter(|_| !has_given_up);
        director.set_ground(wishes.roams, ground, pointer.is_some_and(|(x, y)| input.is_near(x, y)));
        let plays = director.advance(now);
        if !is_seen {
            window.clear_picture();
            if let Some(picture) = &mut self.picture {
                picture.drawn = None;
            }
            let pause = if wishes.put_away || has_given_up { UNSEEN } else { retries.unwrap_or(COVERED) };
            return (!scene.actors.is_empty()).then_some(pause);
        }

        let result = match &mut self.picture {
            Some(picture) => picture.draw(window, scene, director, plays, now),
            None => Picture::new(window, &self.catalog, now)
                .and_then(|picture| self.picture.insert(picture).draw(window, scene, director, plays, now)),
        };
        match result {
            Ok(pause) => {
                self.luck = Luck::default();
                pause
            }
            Err(error) => {
                self.trouble = Some(format!("the mascots could not be drawn: {error}"));
                // Whatever it was, a new one starts from a known state.
                self.picture = None;
                window.clear_picture();
                // A new renderer takes its time, and that is not to count.
                let now = Instant::now();
                self.luck.fails(now);
                self.luck.waits(now)
            }
        }
    }
}

/// How often it has failed in a row, and when to try again. It never stops to try: a GPU can come back, and what a mascot
/// did when the drawing failed is soon over.
#[derive(Default)]
struct Luck {
    failures: u32,
    retry_at: Option<Instant>,
}

impl Luck {
    const ATTEMPTS: u32 = 3;
    const SOON: Duration = Duration::from_secs(1);
    /// From when it has run out. Each attempt holds everything up for a moment, so there are fewer and fewer.
    const LATER: Duration = Duration::from_secs(60);
    const LATEST: Duration = Duration::from_secs(60 * 60);

    fn has_run_out(&self) -> bool {
        self.failures >= Self::ATTEMPTS
    }

    fn fails(&mut self, now: Instant) {
        self.failures += 1;
        let wait = match self.failures.checked_sub(Self::ATTEMPTS) {
            None => Self::SOON,
            Some(more) => (Self::LATER * 2u32.pow(more.min(6))).min(Self::LATEST),
        };
        self.retry_at = Some(now + wait);
    }

    /// How long until the next attempt.
    fn waits(&self, now: Instant) -> Option<Duration> {
        self.retry_at?.checked_duration_since(now).filter(|wait| !wait.is_zero())
    }
}

impl Picture {
    fn new(window: &Window, catalog: &std::path::Path, now: Instant) -> Result<Self, Error> {
        let cast = Cast::new(Renderer::new(window.surface()?, catalog)?);
        Ok(Self {
            cast,
            scene: None,
            drawn: None,
            height: Height::default(),
            done: now,
            lively_until: now,
            has_glass: false,
            lost: None,
        })
    }

    /// How long the last picture is still good for.
    fn wait(&self, scene: &Scene, now: Instant) -> Option<Duration> {
        self.drawn?;
        // The system needs time to show it.
        let until = self.done + SHORTEST;
        (self.scene.as_ref() == Some(scene)).then(|| until.checked_duration_since(now)).flatten()
    }

    fn draw(
        &mut self,
        window: &Window,
        scene: &Scene,
        director: &Director,
        plays: Vec<(Place, Gesture)>,
        now: Instant,
    ) -> Result<Option<Duration>, Error> {
        if self.scene.as_ref() != Some(scene) {
            self.cast.set(scene, window.reduced_motion())?;
            self.scene = Some(scene.clone());
            self.lively_until = now + LIVELY_FOR;
        }
        if scene.actors.is_empty() {
            window.clear_picture();
            (self.drawn, self.has_glass) = (None, false);
            return Ok(None);
        }

        for (place, gesture) in plays {
            self.cast.play(place, gesture, now);
        }
        for actor in &scene.actors {
            self.cast.pose(actor.place, director.face(actor.place), director.dozes(actor.place))?;
            // That it thinks is only to be seen from what it does of its own, so it goes on also when it is offended.
            let at_ease = actor.thinking || director.is_at_ease(actor.place);
            self.cast.bend(actor.place, &director.body(actor.place), at_ease)?;
        }

        let scale = window.scale();
        let edge = |at: f64| (at * scale).round() as i32;
        self.cast.renderer().resize(edge(SIZE.0), edge(SIZE.1))?;
        let step = self.drawn.map_or(Duration::ZERO, |drawn| now - drawn);
        self.height.advance(director.is_off_the_ground(), step);
        for actor in &scene.actors {
            let (right, up) = director.shift(actor.place, now);
            let (body, middle) = (director.body(actor.place), left(actor.place) + SIDE / 2.0 + right);
            let shadow = shade::mascot(self.height, middle, up, body.size(), body.stretch(), scale);
            self.cast.shade(actor.place, shadow)?;
        }
        self.cast.shade_things(shade::thing(self.height, scale));
        let place = |place| {
            let (right, up) = director.shift(place, now);
            // It grows from its feet.
            let side = SIDE * director.body(place).size();
            let (left, top) =
                (left(place) + right - (side - SIDE) / 2.0, TOP - up - (FEET - TOP) * (side / SIDE - 1.0));
            let (x, y) = (edge(left), edge(top));
            Rect { x, y, width: edge(left + side) - x, height: edge(top + side) - y }
        };
        let props = director.props(now).into_iter().map(|prop| {
            let (left, top) = (prop.at.0 - prop.side / 2.0, prop.at.1 - prop.side / 2.0);
            let (x, y) = (edge(left), edge(top));
            (prop, Rect { x, y, width: edge(left + prop.side) - x, height: edge(top + prop.side) - y })
        });
        let props = props.collect::<Vec<_>>();
        self.has_glass = false;
        match self.cast.draw(place, &props, step, now) {
            Ok(()) => {
                window.show_picture(self.cast.renderer())?;
                self.has_glass = props.iter().any(|(prop, _)| director.tells_of_look(prop) && self.cast.has(prop));
                self.lost = None;
            }
            Err(Error::NoTarget) if now - *self.lost.get_or_insert(now) < LOST => {}
            Err(error) => return Err(error),
        }
        self.drawn = Some(now);
        self.done = Instant::now();
        Ok(Some(match () {
            () if director.gives_way() => QUICK,
            () if now < self.lively_until || director.is_busy(now) => LIVELY,
            () => IDLE,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_never_stops_to_try() {
        let mut luck = Luck::default();
        let mut now = Instant::now();
        let waits = [1, 1, 60, 120, 240, 480, 960, 1920, 3600, 3600, 3600].map(Duration::from_secs);
        assert_eq!(luck.waits(now), None);
        for (failed, wait) in waits.into_iter().enumerate() {
            assert_eq!(luck.has_run_out(), failed >= 3);
            luck.fails(now);
            assert_eq!(luck.waits(now), Some(wait));
            now += wait;
            assert_eq!(luck.waits(now), None);
        }
    }
}
