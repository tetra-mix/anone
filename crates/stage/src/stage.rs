#[cfg(feature = "ambit")]
mod perch;
#[cfg(feature = "ambit")]
mod play;
mod watch;

pub use watch::Look;

#[cfg(feature = "ambit")]
use crate::trip::Ground;
use crate::{
    Event, Frame, SIZE, Size,
    marks::Mark,
    overlay::{HEAD, HEAD_TOP, Painter, SPEECH_TOP, Style, Words, box_of},
    speech::Speech,
    trip::Roams,
    window::Window,
};
use anone_behavior::{Heard, Without};
#[cfg(feature = "ambit")]
use anone_core::Place;
use anone_core::{
    Scene,
    types::{Deed, ErrandDone, Mood, TaleKind},
};
use std::{
    path::PathBuf,
    rc::Rc,
    time::{Duration, Instant},
};
use uuid::Uuid;

/// How often to look at the pointer, where the window has to be told whether to let clicks through.
const LOOK: Duration = Duration::from_millis(80);
/// How long the cushion tells where the mascot is.
const TELLS: Duration = Duration::from_secs(6);
/// How often to look whether something else is to be said.
const SPEAKING: Duration = Duration::from_millis(200);
/// How long the window has to stay somewhere before that is its place.
const SETTLED: Duration = Duration::from_millis(300);

/// What is known of the person is worth nothing after that.
#[cfg(feature = "ambit")]
const STALE: Duration = Duration::from_secs(5);

/// How long the person has to do with a mascot after they have clicked it or written to it.
#[cfg(feature = "ambit")]
const WITH_THEM: Duration = Duration::from_secs(20);

pub struct Options {
    /// The catalog.json of the models. Only read with the feature `ambit`.
    pub catalog: PathBuf,
    /// Where the window was the last time.
    pub position: Option<(f64, f64)>,
    /// How large the mascots were then.
    pub size: Size,
}

/// Whom the person has to do with, and since when: they clicked it, or wrote to it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Heed {
    pub mascot: Uuid,
    pub at: Instant,
}

/// What the person at the PC wants, besides what is on the desktop.
#[derive(Clone, Copy, Debug, Default)]
pub struct Wishes {
    pub heed: Option<Heed>,
    pub roams: Roams,
    pub size: Size,
    /// When the person last wrote something that is for everyone here.
    pub typed: Option<Instant>,
    /// The person has the bubble open to write in. Nobody runs away from that.
    pub writing: bool,
    pub put_away: bool,
    /// The person wants it to be quiet for now.
    pub quiet: bool,
    /// When the person last asked where the own mascot is.
    pub asked: Option<Instant>,
    /// The window that the own mascot is to look at now.
    pub look: Option<Look>,
    /// It may look at windows now and then. So that nobody takes a game for that, it does not play with a magnifier.
    pub lens_tells: bool,
    /// What the own mascot does not have yet to play with.
    pub without: Without,
}

/// Whether now is a moment to talk to the person. What they do is not looked at for that.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Moment {
    /// How long the keyboard and the mouse have been at rest, if the system tells.
    pub idle: Option<Duration>,
    /// They work without a pause.
    pub is_busy: bool,
    /// They want it to be quiet, something fills the screen, or the microphone is in use.
    pub is_quiet: bool,
    /// The own mascot is there to be seen.
    pub is_seen: bool,
    /// The own mascot is asleep.
    pub sleeps: bool,
}

/// The window, and all that is in it.
pub struct Stage {
    window: Window,
    /// What the own mascot has left stays where it is, and a guest may walk away from it. So it gets a window of its own then.
    cushion: Option<Left>,
    tell: Rc<dyn Fn(Event)>,
    painter: Painter,
    speech: Speech,
    scene: Scene,
    shown: bool,
    painted: Option<Painted>,
    /// Where the window was last seen.
    place: (f64, f64),
    /// Where the person put it. The mascots come back to it.
    home: (f64, f64),
    /// When the person last moved it, until that is its home.
    moved: Option<Instant>,
    watch: Option<watch::Watch>,
    /// Nobody has asked for the new size and place yet.
    is_resized: bool,
    grown: Option<Grown>,
    /// The way that the mascots took.
    #[cfg(feature = "ambit")]
    way: Option<Way>,
    #[cfg(feature = "ambit")]
    climb: perch::Climb,
    #[cfg(feature = "ambit")]
    play: play::Play,
    #[cfg(feature = "ambit")]
    hands: anone_behavior::Hands,
    /// What was last found out, and when.
    #[cfg(feature = "ambit")]
    moment: Option<(Moment, Instant)>,
    /// The same for what calls for quiet.
    #[cfg(feature = "ambit")]
    filled: Option<(bool, Instant)>,
    #[cfg(feature = "ambit")]
    artist: crate::artist::Artist,
}

/// How long the system may take to report a move.
const REPORTED: Duration = Duration::from_secs(1);

/// Moves of the window that are not from the person. The system may report each a little later.
#[cfg(feature = "ambit")]
struct Way {
    /// All that it has come past lies between these.
    low: (f64, f64),
    high: (f64, f64),
    to: (f64, f64),
    until: Instant,
}

#[cfg(feature = "ambit")]
impl Way {
    fn new(from: (f64, f64), to: (f64, f64)) -> Self {
        let mut way = Self { low: from, high: from, to, until: Instant::now() };
        way.goes_on(to);
        way
    }

    fn goes_on(&mut self, to: (f64, f64)) {
        self.low = (self.low.0.min(to.0), self.low.1.min(to.1));
        self.high = (self.high.0.max(to.0), self.high.1.max(to.1));
        self.to = to;
        self.until = Instant::now() + REPORTED;
    }

    fn has(&self, (x, y): (f64, f64)) -> bool {
        const ROUNDED: f64 = 2.0;
        (self.low.0 - ROUNDED..=self.high.0 + ROUNDED).contains(&x)
            && (self.low.1 - ROUNDED..=self.high.1 + ROUNDED).contains(&y)
    }
}

/// Where the mascots were at home before their size changed, in which units, and where that has led to.
#[derive(Clone, Copy)]
struct Grown {
    from: (f64, f64),
    units: f64,
    to: (f64, f64),
}

/// The window with nothing but the cushion.
struct Left {
    window: Window,
    painted: Painted,
    place: (f64, f64),
    /// Until when the system may still report where it was before.
    settles: Instant,
}

/// What the overlay was painted from.
#[derive(PartialEq)]
struct Painted {
    scene: Scene,
    words: Option<Words>,
    marks: Vec<Mark>,
    style: Style,
}

impl Stage {
    /// `tell` is called on the main thread, and must not call back right away.
    pub fn new(options: Options, tell: impl Fn(Event) + 'static) -> Result<Self, String> {
        let tell: Rc<dyn Fn(Event)> = Rc::new(tell);
        let window = open(&tell)?;
        window.resize(options.size);
        let mut painter = Painter::new();
        painter.size = options.size;
        if let Some((x, y)) = options.position {
            window.move_to(x, y);
        }
        if options.position.is_none() || !is_on_screen(&window) {
            to_corner(&window);
        }
        let Frame { x, y, .. } = window.frame();
        Ok(Self {
            window,
            cushion: None,
            tell,
            painter,
            speech: Speech::default(),
            scene: Scene::default(),
            shown: false,
            painted: None,
            place: (x, y),
            home: (x, y),
            moved: None,
            watch: None,
            is_resized: false,
            grown: None,
            #[cfg(feature = "ambit")]
            way: None,
            #[cfg(feature = "ambit")]
            climb: perch::Climb::settling(),
            #[cfg(feature = "ambit")]
            play: Default::default(),
            #[cfg(feature = "ambit")]
            hands: Default::default(),
            #[cfg(feature = "ambit")]
            moment: None,
            #[cfg(feature = "ambit")]
            filled: None,
            #[cfg(feature = "ambit")]
            artist: crate::artist::Artist::new(options.catalog),
        })
    }

    /// The window, to see where it is.
    pub fn window(&self) -> Window {
        self.window.clone()
    }

    /// Where the window is, what is free on the screen it is on, and how much of a [`Frame`] a logical pixel of the system is.
    pub fn surroundings(&self) -> (Frame, Option<Frame>, f64) {
        let frame = self.window.frame();
        (frame, self.area_of(frame), self.window.units() / self.painter.size.get())
    }

    /// What is free on the screen that most of a window is on.
    fn area_of(&self, frame: Frame) -> Option<Frame> {
        let areas = self.window.areas();
        let shared = |area: &Frame| {
            let width = (area.x + area.width).min(frame.x + frame.width) - area.x.max(frame.x);
            let height = (area.y + area.height).min(frame.y + frame.height) - area.y.max(frame.y);
            width.max(0.0) * height.max(0.0)
        };
        areas.into_iter().max_by(|a, b| shared(a).total_cmp(&shared(b)))
    }

    /// Makes the mascots larger or smaller. The own one keeps its feet where they are, as far as the screen has room.
    fn resize(&mut self, size: Size) {
        if self.painter.size == size {
            return;
        }
        // Its way was made for the size that it has. It is down again in a moment.
        #[cfg(feature = "ambit")]
        if self.shown && (self.climb.is_in_the_air() || self.artist.is_held()) {
            return;
        }
        let before = self.window.units();
        self.window.resize(size);
        self.painter.size = size;
        let now = self.window.units();
        #[cfg(feature = "ambit")]
        let (is_up, lives_up) = (self.climb.is_up(), self.climb.is_up() && !self.is_visiting());
        #[cfg(not(feature = "ambit"))]
        let (is_up, lives_up) = (false, false);
        // At the side of the screen it has to make way while it grows. Small again, it is back where it was.
        let near = |(x, y): (f64, f64), (to_x, to_y): (f64, f64)| (x - to_x).abs() < 1.5 && (y - to_y).abs() < 1.5;
        let grown = self.grown.filter(|grown| near(grown.to, self.home));
        let (from, units) = grown.map_or((self.home, before), |grown| (grown.from, grown.units));
        let home = self.resized_at(from, lives_up, units, now);
        let place = if near(self.place, self.home) { home } else { self.resized_at(self.place, is_up, before, now) };
        self.grown = Some(Grown { from, units, to: home });
        self.home = home;
        #[cfg(feature = "ambit")]
        {
            // Wherever it was going, it was counted in the old size.
            self.play.stops();
            self.artist.shows(None);
            self.artist.disturb();
            self.way = None;
            self.move_to(place);
        }
        #[cfg(not(feature = "ambit"))]
        self.window.move_to(place.0, place.1);
        self.place = place;
        if let Some(left) = &mut self.cushion {
            left.window.resize(size);
            left.window.move_to(home.0, home.1);
            (left.place, left.settles) = (home, Instant::now() + REPORTED);
        }
        self.is_resized = true;
    }

    /// Where a window goes that was at a place, when its units become others. `is_up`: whoever is in it stands on another one.
    fn resized_at(&self, (x, y): (f64, f64), is_up: bool, before: f64, now: f64) -> (f64, f64) {
        let (left, right) = box_of(anone_core::Place::Own);
        let down = if is_up { crate::ledge::FEET } else { SIZE.1 };
        let (to_x, to_y) = (x + (left + right) / 2.0 * (before - now), y + down * (before - now));
        let area = self.area_of(Frame { x, y, width: SIZE.0 * before, height: SIZE.1 * before });
        let Some(area) = area.filter(|_| !is_up) else { return (to_x, to_y) };
        // The same as `is_on_screen` asks for.
        let bottom = area.y + area.height - SIZE.1 * now;
        (to_x.min(area.x + area.width - SIZE.0 * now).max(area.x), to_y.min(bottom).max(area.y - HEAD_TOP * now))
    }

    /// The size that the mascots have by now and the place of the window for it, once they are new.
    pub fn resized(&mut self) -> Option<(Size, (f64, f64))> {
        std::mem::take(&mut self.is_resized).then_some((self.painter.size, self.home))
    }

    /// Whoever comes next comes down from there, where its feet are now, and lives where it lands.
    pub fn comes_from(&mut self, (x, y): (f64, f64)) {
        let (left, right) = box_of(anone_core::Place::Own);
        let units = self.window.units();
        self.place = (x - (left + right) / 2.0 * units, y - crate::ledge::FEET * units);
        self.home = self.place;
        self.moved = Some(Instant::now());
        #[cfg(feature = "ambit")]
        {
            self.climb = perch::Climb::coming_down();
        }
    }

    /// They come down from there, where the feet of the own one are now, and then go back to where they live.
    pub fn comes_out(&mut self, feet: (f64, f64)) {
        let home = self.home;
        self.comes_from(feet);
        (self.home, self.moved) = (home, None);
        #[cfg(feature = "ambit")]
        {
            self.play.is_out = true;
            self.climb.comes_home = true;
        }
        #[cfg(not(feature = "ambit"))]
        {
            self.place = home;
        }
    }

    /// The place of the window, once the person has moved it.
    pub fn moved(&mut self) -> Option<(f64, f64)> {
        #[cfg(feature = "ambit")]
        if self.climb.is_flying() {
            return None;
        }
        self.moved.filter(|at| at.elapsed() >= SETTLED)?;
        self.moved = None;
        if self.cushion.is_none() {
            self.home = self.place;
        }
        Some(self.home)
    }

    /// What has happened to whom since the last call, as far as it may leave a trace. Whether someone was moved is up to
    /// whoever asks [`Self::moved`].
    pub fn deeds(&mut self) -> Vec<(Uuid, Deed)> {
        #[cfg(feature = "ambit")]
        return self.artist.deeds();
        #[cfg(not(feature = "ambit"))]
        Vec::new()
    }

    /// How they feel by now, once in a while.
    pub fn moods(&mut self) -> Vec<(Uuid, Mood)> {
        #[cfg(feature = "ambit")]
        return self.artist.moods();
        #[cfg(not(feature = "ambit"))]
        Vec::new()
    }

    /// Who has done what it had in mind since the last call, or could not.
    pub fn errands_done(&mut self) -> Vec<(Uuid, ErrandDone)> {
        #[cfg(feature = "ambit")]
        return self.artist.errands_done();
        #[cfg(not(feature = "ambit"))]
        Vec::new()
    }

    /// What the own mascot has told since the last call, and from which visit.
    pub fn told(&mut self) -> Vec<(Uuid, TaleKind)> {
        #[cfg(feature = "ambit")]
        return self.artist.told();
        #[cfg(not(feature = "ambit"))]
        Vec::new()
    }

    /// Whether the mascots are only simple drawings, although this app could do better.
    pub fn has_given_up(&self) -> bool {
        #[cfg(feature = "ambit")]
        return self.artist.has_given_up();
        #[cfg(not(feature = "ambit"))]
        false
    }

    /// None while nobody knows, as when they are not on the desktop.
    pub fn moment(&self) -> Option<Moment> {
        #[cfg(feature = "ambit")]
        return self.moment.filter(|(_, at)| at.elapsed() < STALE).map(|(moment, _)| moment);
        #[cfg(not(feature = "ambit"))]
        None
    }

    /// What went wrong with the drawing since the last call, for whoever looks into it.
    pub fn trouble(&mut self) -> Option<String> {
        #[cfg(feature = "ambit")]
        return self.artist.trouble();
        #[cfg(not(feature = "ambit"))]
        None
    }

    /// The person says something to everyone here. Without Ambit nobody is there to hear it.
    pub fn hear(&mut self, heard: Heard) {
        #[cfg(feature = "ambit")]
        self.artist.hear(heard);
        #[cfg(not(feature = "ambit"))]
        let _ = heard;
    }

    /// Shows exactly `scene`, or nothing while it is put away. The mascots live on then. Says when to call again even if
    /// nothing has changed.
    pub fn tick(&mut self, scene: &Scene, wishes: Wishes) -> Option<Duration> {
        if self.scene != *scene {
            self.scene = scene.clone();
        }
        self.resize(wishes.size);
        if wishes.put_away || self.scene == Scene::default() {
            self.cushion = None;
            self.watch = None;
            if self.shown {
                self.window.hide();
                // Or it would be there for a moment when the window comes back.
                #[cfg(feature = "ambit")]
                {
                    self.window.clear_picture();
                    // Before the other one, which has to be asked in any case.
                    if self.climb.is_put_away() | self.play.is_out {
                        self.place = self.home;
                    }
                    self.play.is_over();
                    self.artist.shows(None);
                }
                self.shown = false;
                // It may have been in the air until now.
                self.resize(wishes.size);
            }
            #[cfg(feature = "ambit")]
            if !self.scene.actors.is_empty() {
                return self.live_on(wishes);
            }
            return None;
        }
        self.paint(wishes.asked);
        if !self.shown {
            // Some window managers find a new place for a window that comes back.
            let (x, y) = self.place;
            #[cfg(feature = "ambit")]
            {
                // They may have gone there themselves meanwhile.
                let Frame { x: from_x, y: from_y, .. } = self.window.frame();
                self.way = Some(Way::new((from_x, from_y), (x, y)));
            }
            self.window.show();
            self.window.move_to(x, y);
            if !is_on_screen(&self.window) {
                to_corner(&self.window);
            }
            self.shown = true;
        }

        if self.scene.actors.is_empty() {
            self.go_home();
        }
        let mut pauses = [None; 8];
        // Before they live on, so that it does not begin something else first.
        pauses[7] = self.watch(wishes.look, Instant::now());
        #[cfg(feature = "ambit")]
        {
            let answers = self.painted.as_ref().and_then(|p| p.words.as_ref()).filter(|w| w.to_person);
            pauses[0] = self.live(wishes, answers.map(|w| w.place));
            // It may just have given up.
            self.paint(wishes.asked);
        }
        let Frame { x, y, .. } = self.window.frame();
        if self.place != (x, y) {
            let before = std::mem::replace(&mut self.place, (x, y));
            if !self.goes_there_itself(x, y) {
                // Whoever moves the guest moves the place where it is at home meanwhile.
                if self.cushion.is_some() {
                    self.home = (self.home.0 + x - before.0, self.home.1 + y - before.1);
                }
                self.moved = Some(Instant::now());
                #[cfg(feature = "ambit")]
                self.artist.disturb();
            }
        }
        #[cfg(feature = "ambit")]
        {
            self.go();
            pauses[6] = self.climb();
        }
        pauses[5] = self.keep_cushion(wishes.asked);
        pauses[1] = self.moved.map(|_| SETTLED);
        pauses[2] = self.window.follow_pointer().then_some(LOOK);
        pauses[3] = wishes.asked.and_then(|at| TELLS.checked_sub(at.elapsed()));
        // It is what reads the clock for the bubbles.
        pauses[4] = self.painted.as_ref().and_then(|painted| painted.words.as_ref()).map(|_| SPEAKING);
        pauses.into_iter().flatten().min()
    }

    #[cfg(feature = "ambit")]
    fn live(&mut self, wishes: Wishes, answers: Option<Place>) -> Option<Duration> {
        let is_ours = wishes.writing || wishes.heed.is_some_and(|heed| heed.at.elapsed() < WITH_THEM);
        let is_hushed = self.hands.look(Instant::now(), is_ours, || self.window.idle());
        let is_quiet = wishes.quiet || self.is_filled();
        self.artist.set_hushed(is_hushed || is_quiet);
        self.finds_out(is_hushed, is_quiet, !wishes.put_away);
        let ground = self.ground().filter(|_| !wishes.writing);
        self.artist.draw(&self.window, &self.scene, wishes, answers, ground)
    }

    /// Whether something fills the screen, or the person is in a call.
    #[cfg(feature = "ambit")]
    fn is_filled(&mut self) -> bool {
        const LOOKS: Duration = Duration::from_secs(5);
        let now = Instant::now();
        match self.filled {
            Some((is_so, at)) if now < at + LOOKS => is_so,
            _ => {
                let is_so = self.window.is_filled() || crate::call::is_on();
                self.filled = Some((is_so, now));
                is_so
            }
        }
    }

    #[cfg(feature = "ambit")]
    fn finds_out(&mut self, is_busy: bool, is_quiet: bool, shown: bool) {
        const LOOKS: Duration = Duration::from_secs(1);
        let now = Instant::now();
        if self.moment.is_some_and(|(moment, at)| now < at + LOOKS && moment.is_quiet == is_quiet) {
            return;
        }
        let is_here = self.scene.actors.iter().any(|actor| actor.place == Place::Own);
        let moment = Moment {
            idle: self.window.idle(),
            is_busy,
            is_quiet,
            is_seen: shown && is_here && self.window.is_seen(),
            sleeps: self.artist.sleeps(Place::Own),
        };
        self.moment = Some((moment, now));
    }

    /// What they do while they are put away. The window follows when it comes back.
    #[cfg(feature = "ambit")]
    fn live_on(&mut self, wishes: Wishes) -> Option<Duration> {
        let pause = self.live(wishes, None);
        if let Some(x) = self.artist.x() {
            self.place.0 = x * self.window.units();
        }
        pause
    }

    #[cfg(not(feature = "ambit"))]
    fn goes_there_itself(&self, _: f64, _: f64) -> bool {
        false
    }

    #[cfg(feature = "ambit")]
    fn goes_there_itself(&self, x: f64, y: f64) -> bool {
        self.way.as_ref().is_some_and(|way| Instant::now() < way.until && way.has((x, y)))
    }

    /// Takes the window somewhere, which is not a move by the person.
    #[cfg(feature = "ambit")]
    fn move_to(&mut self, to: (f64, f64)) {
        let place = self.place;
        let way = self.way.take().filter(|way| Instant::now() < way.until);
        if way.as_ref().is_none_or(|way| (way.to.0 - to.0).abs() >= 0.5 || (way.to.1 - to.1).abs() >= 0.5) {
            self.window.move_to(to.0, to.1);
        }
        let mut way = way.unwrap_or_else(|| Way::new(place, to));
        way.goes_on(to);
        self.way = Some(way);
    }

    /// Takes the window along with the mascots.
    #[cfg(feature = "ambit")]
    fn go(&mut self) {
        let Some(x) = self.artist.x().map(|x| x * self.window.units()) else { return };
        let y = self.way.as_ref().filter(|way| Instant::now() < way.until).map_or(self.place.1, |way| way.to.1);
        self.move_to((x, y));
    }

    /// Where the mascots may go. None while the person moves the window.
    #[cfg(feature = "ambit")]
    fn ground(&self) -> Option<Ground> {
        /// How far they go from home, along the bottom of the screen and higher up.
        const FAR: f64 = 500.0;
        const NEAR: f64 = 130.0;
        /// This close to the bottom is at the bottom.
        const BOTTOM: f64 = 60.0;
        if self.moved.is_some() || self.climb.is_flying() {
            return None;
        }
        let (mut frame, units) = (self.window.frame(), self.window.units());
        let area = self.area_of(frame)?;
        if !self.shown {
            // Where the window comes back.
            (frame.x, frame.y) = self.place;
        }
        let left = area.y + area.height - frame.y - frame.height;
        let far = if left <= BOTTOM * units { FAR } else { NEAR } * units;
        let end = (area.x + area.width - frame.width).max(area.x);
        let home = self.home.0.clamp(area.x, end);
        let logical = |x: f64| x / units;
        if let Some((from, to)) = self.span() {
            // Up there everyone stays where there is something to stand on.
            let home = if self.is_visiting() { frame.x } else { self.home.0 }.clamp(from, to);
            let far = NEAR * units;
            return Some(Ground {
                x: logical(frame.x),
                min: logical((home - far).max(from)),
                max: logical((home + far).min(to)),
                home: logical(home),
                ends: (f64::NEG_INFINITY, f64::INFINITY),
            });
        }
        Some(Ground {
            x: logical(frame.x),
            min: logical((home - far).max(area.x)),
            max: logical((home + far).min(end)),
            home: logical(home),
            ends: (logical(area.x), logical(end)),
        })
    }

    /// Whether the cushion lies somewhere without its mascot, but with a guest beside it.
    fn is_left(&self) -> bool {
        self.scene.cushion.is_some() && !self.scene.actors.is_empty()
    }

    /// A guest may have left from somewhere else, and so may the own mascot. What stays is at home.
    fn go_home(&mut self) {
        #[cfg(feature = "ambit")]
        if self.moved.is_none() && self.place != self.home {
            self.move_to(self.home);
            self.place = self.home;
        }
    }

    /// Shows the cushion at home while a guest goes about. Says when to look at it again.
    fn keep_cushion(&mut self, asked: Option<Instant>) -> Option<Duration> {
        if !self.is_left() {
            self.cushion = None;
            return None;
        }
        let painted = |scale| Painted {
            scene: Scene { cushion: self.scene.cushion.clone(), ..Scene::default() },
            words: None,
            marks: Vec::new(),
            style: Style { asked: is_asked(asked), scale, bodies: false, is_high: false },
        };
        let paint = |window: &Window, painted: &Painted| {
            window.set_overlay(self.painter.paint(&painted.scene, None, &[], painted.style));
        };
        let now = Instant::now();
        let Some(left) = &mut self.cushion else {
            let window = open(&self.tell).inspect_err(|error| eprintln!("the cushion got no window: {error}")).ok()?;
            window.resize(self.painter.size);
            window.move_to(self.home.0, self.home.1);
            let painted = painted(window.scale());
            paint(&window, &painted);
            window.show();
            // Some window managers find a place of their own for a window that comes up.
            window.move_to(self.home.0, self.home.1);
            self.cushion = Some(Left { window, painted, place: self.home, settles: now + REPORTED });
            return Some(LOOK);
        };
        let wanted = painted(left.window.scale());
        if left.painted != wanted {
            paint(&left.window, &wanted);
            left.painted = wanted;
        }
        if left.place != self.home {
            left.window.move_to(self.home.0, self.home.1);
            (left.place, left.settles) = (self.home, now + REPORTED);
        }
        let Frame { x, y, .. } = left.window.frame();
        if left.place != (x, y) && now >= left.settles {
            // The person has moved it, and that is where the mascots are at home.
            (left.place, self.home) = ((x, y), (x, y));
            self.moved = Some(now);
        }
        left.window.follow_pointer().then_some(LOOK)
    }

    /// An answer to the person comes before what the mascots say to each other.
    fn words(&mut self) -> Option<Words> {
        if let Some((_, words)) = self.signs_of_look() {
            return Some(words);
        }
        if let Some((place, bubble, to_person)) = self.speech.tick(&self.scene, &self.painter, Instant::now()) {
            return Some(Words { place, bubble: bubble.clone(), to_person });
        }
        #[cfg(feature = "ambit")]
        if let Some((place, line)) = self.artist.line() {
            let bubble = self.painter.bubbles(&line).swap_remove(0);
            return Some(Words { place, bubble, to_person: false });
        }
        None
    }

    fn paint(&mut self, asked: Option<Instant>) {
        let is_high = is_high(&self.window);
        let mut wanted = Painted {
            scene: Scene {
                cushion: self.scene.cushion.clone().filter(|_| !self.is_left()),
                tales: Vec::new(),
                ..self.scene.clone()
            },
            words: self.words(),
            #[cfg(feature = "ambit")]
            marks: self.artist.marks(),
            #[cfg(not(feature = "ambit"))]
            marks: Vec::new(),
            style: Style {
                asked: is_asked(asked),
                scale: self.window.scale(),
                #[cfg(feature = "ambit")]
                bodies: self.artist.has_given_up(),
                #[cfg(not(feature = "ambit"))]
                bodies: true,
                is_high,
            },
        };
        if let Some((lens, _)) = self.signs_of_look() {
            wanted.marks.retain(|mark| mark.place != lens.place);
            if self.needs_sign() {
                wanted.marks.push(lens);
            }
        }
        #[cfg(feature = "ambit")]
        if self.climb.is_up() {
            // A name would be in front of the title of the window.
            for actor in &mut wanted.scene.actors {
                actor.name.clear();
                actor.owner_name = None;
            }
        }
        if self.painted.as_ref() != Some(&wanted) {
            self.window.set_overlay(self.painter.paint(
                &wanted.scene,
                wanted.words.as_ref(),
                &wanted.marks,
                wanted.style,
            ));
            self.painted = Some(wanted);
        }
    }
}

fn open(tell: &Rc<dyn Fn(Event)>) -> Result<Window, String> {
    let tell = tell.clone();
    Window::new(Box::new(move |event| tell(event)))
}

fn is_asked(at: Option<Instant>) -> bool {
    at.is_some_and(|at| at.elapsed() < TELLS)
}

/// Whether the mascots are. What is above their heads need not be, so that they can go up to the top.
fn is_on_screen(window: &Window) -> bool {
    let Frame { x, y, width, height } = window.frame();
    let above = HEAD_TOP * window.units();
    let frame = Frame { x, y: y + above, width, height: height - above };
    window.areas().iter().any(|area| area.contains(&frame))
}

/// Whether the mascots are so close to the top of the screen that a bubble above them would not be on it.
fn is_high(window: &Window) -> bool {
    let (Frame { x, y, width, .. }, units) = (window.frame(), window.units());
    let areas = window.areas();
    let is_free = |down: f64| areas.iter().any(|area| area.has((x + width / 2.0, y + down * units)));
    is_free(HEAD) && !is_free(SPEECH_TOP)
}

/// The bottom right of the main screen.
fn to_corner(window: &Window) {
    if let Some(area) = window.areas().first() {
        let units = window.units();
        window.move_to(area.x + area.width - SIZE.0 * units, area.y + area.height - SIZE.1 * units);
    }
}
