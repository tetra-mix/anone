use anone_core::Place;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// How often the mascots go somewhere on their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Roams {
    Never,
    #[default]
    Sometimes,
    Often,
}

impl Roams {
    /// From one trip to the next.
    pub fn pause(self) -> Option<Duration> {
        match self {
            Self::Never => None,
            Self::Sometimes => Some(Duration::from_secs(300)),
            Self::Often => Some(Duration::from_secs(75)),
        }
    }
}

/// Where the window is and may go, from left to right in logical pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ground {
    pub x: f64,
    pub min: f64,
    pub max: f64,
    /// Where the person put it.
    pub home: f64,
    /// The side of the screen that is nearest, as far as it may go there.
    pub side: f64,
    /// Where the window touches the left and the right of the screen.
    pub ends: (f64, f64),
}

/// How far a mascot gets with one hop.
const STRIDE: f64 = 60.0;
/// The LittleHop of Ambit is in the air for this part of it.
const AIR: (f64, f64) = (0.24, 0.66);
const HOP: Duration = Duration::from_millis(950);
/// They turn before they set off.
const TURNS: Duration = Duration::from_millis(500);
/// The one behind follows this much later.
const BEHIND: Duration = Duration::from_millis(250);

/// The mascots hop along the edge of the screen. The window goes with them, and each has its own rhythm in it.
pub struct Trip {
    from: f64,
    stride: f64,
    hops: u32,
    since: Instant,
    walkers: Vec<Walker>,
}

struct Walker {
    place: Place,
    delay: Duration,
    hopped: u32,
}

impl Trip {
    /// Home if they are out, and otherwise somewhere near. None if there is no room.
    pub fn plan(ground: Ground, places: &[Place], count: usize, now: Instant) -> Option<Self> {
        let away = ground.home - ground.x;
        let way = if away.abs() > STRIDE / 2.0 {
            away
        } else {
            let far = STRIDE * [3.0, 5.0, 4.0][count % 3];
            // Mostly to the side with more room, so that they do not stay in a corner.
            let (left, right) = (ground.x - ground.min, ground.max - ground.x);
            if left > right { -far.min(left) } else { far.min(right) }
        };
        Self::by(way, ground, places, now)
    }

    /// To a certain place. None if they are there.
    pub fn to(x: f64, ground: Ground, places: &[Place], now: Instant) -> Option<Self> {
        Self::by(x - ground.x, ground, places, now)
    }

    fn by(way: f64, ground: Ground, places: &[Place], now: Instant) -> Option<Self> {
        let hops = (way.abs() / STRIDE).round();
        if hops < 1.0 {
            return None;
        }
        let ahead = if way < 0.0 { Place::Guest } else { Place::Own };
        let delay = |place| if places.len() > 1 && place != ahead { BEHIND } else { Duration::ZERO };
        let walkers = places.iter().map(|&place| Walker { place, delay: delay(place), hopped: 0 }).collect();
        Some(Self { from: ground.x, stride: way / hops, hops: hops as u32, since: now + TURNS, walkers })
    }

    pub fn goes_right(&self) -> bool {
        self.stride > 0.0
    }

    /// Who hops off now. Each hop is told once.
    pub fn hops(&mut self, now: Instant) -> Vec<Place> {
        let (since, hops) = (self.since, self.hops);
        let due = |w: &&mut Walker| w.hopped < hops && since + w.delay + HOP * w.hopped <= now;
        self.walkers
            .iter_mut()
            .filter(due)
            .map(|walker| {
                walker.hopped += 1;
                walker.place
            })
            .collect()
    }

    /// Ends it with the hop that has begun.
    pub fn stop(&mut self) {
        self.hops = self.walkers.iter().map(|w| w.hopped).max().unwrap_or(0);
    }

    pub fn lasts(&self) -> Duration {
        TURNS + HOP * self.hops + BEHIND
    }

    pub fn is_over(&self, now: Instant) -> bool {
        self.hops == 0 || now >= self.since + HOP * self.hops + BEHIND
    }

    fn way(&self, walker: &Walker, now: Instant) -> f64 {
        let hops = now.saturating_duration_since(self.since + walker.delay).as_secs_f64() / HOP.as_secs_f64();
        let into = hops.fract() * HOP.as_secs_f64();
        let air = ((into - AIR.0) / (AIR.1 - AIR.0)).clamp(0.0, 1.0);
        self.stride * (hops.floor() + air).min(self.hops.into())
    }

    /// Where the window belongs: in the middle of those who walk.
    pub fn x(&self, now: Instant) -> f64 {
        let ways: f64 = self.walkers.iter().map(|walker| self.way(walker, now)).sum();
        self.from + ways / self.walkers.len() as f64
    }

    /// How far a mascot is from its place in the window.
    pub fn shift(&self, place: Place, now: Instant) -> f64 {
        let walker = self.walkers.iter().find(|walker| walker.place == place);
        walker.map_or(0.0, |walker| self.from + self.way(walker, now) - self.x(now))
    }
}
