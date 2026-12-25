//! How a body gives way to the hand that carries it, and how it lands. Ambit only shows the outcome.

use anone_behavior::{Temper, Traits};
use std::{f64::consts::TAU, time::Duration};

/// How far a mascot is lifted when it is held, in logical pixels.
const LIFTED: f64 = 18.0;
/// In logical pixels and seconds. Lighter than in the world, or nobody would see it fall.
const GRAVITY: f64 = 1300.0;
/// How much of its speed is left after it hits the ground, and below which speed it stays there.
const BOUNCE: f64 = 0.45;
const RESTS: f64 = 60.0;
/// Degrees that the body hangs back for each logical pixel in a second, and at most.
const HANGS_BACK: f64 = 0.02;
const MOST_ROLL: f64 = 28.0;
/// Swings in a second, and how soon they end.
const SWINGS: (f64, f64) = (1.5, 0.22);
const SQUASHES: (f64, f64) = (3.2, 0.28);
/// How fast a hand is, in logical pixels in a second, that flurries a mascot as much as can be.
const HURRIES: f64 = 800.0;
const TREMBLES: f64 = 9.0;
/// A hand that turns round this fast shakes. After so many times, each of them soon forgotten, a mascot is dizzy.
const SHAKES: f64 = 450.0;
const DIZZY: f64 = 5.0;

const STEP: f64 = 1.0 / 120.0;
/// Nobody has seen the time between.
const GAP: Duration = Duration::from_millis(400);

/// How a mascot takes it when it is carried. Everyone is flurried, each in its own way.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Manner {
    /// How much, around 1.
    pub panic: f64,
    /// How long it takes to find out what is happening.
    pub delay: Duration,
    /// It comes to like it, and looks around.
    pub enjoys: bool,
}

impl Manner {
    pub fn of(traits: &Traits) -> Self {
        let temper = traits.temper();
        let is_slow = temper == Temper::Sleepy || traits.neuroticism < 32.0;
        Self {
            panic: 0.7 + 0.6 * f64::from(traits.neuroticism) / 100.0,
            delay: Duration::from_millis(if is_slow { 700 } else { 0 }),
            enjoys: temper == Temper::Curious || traits.curiosity >= 66.0,
        }
    }
}

/// What a body is to come to.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    pub held: bool,
    /// What it stands on moves, which it feels less.
    pub rides: bool,
    /// In degrees, clockwise.
    pub lean: f64,
    /// From 0 to 1.
    pub surprise: f64,
    pub worry: f64,
    pub smile: f64,
    pub lids: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Body {
    /// Logical pixels above the ground, and in a second.
    lift: f64,
    rises: f64,
    roll: f64,
    spins: f64,
    stretch: f64,
    stretches: f64,
    /// The speed of the hand that holds it.
    carried: (f64, f64),
    /// From 0 to 1.
    flurry: f64,
    shaken: f64,
    /// Which way the hand last went fast.
    way: f64,
    trembles: f64,
    surprise: f64,
    worry: f64,
    smile: f64,
    lids: f64,
}

impl Default for Body {
    fn default() -> Self {
        Self {
            lift: 0.0,
            rises: 0.0,
            roll: 0.0,
            spins: 0.0,
            stretch: 1.0,
            stretches: 0.0,
            carried: (0.0, 0.0),
            flurry: 0.0,
            shaken: 0.0,
            way: 0.0,
            trembles: 0.0,
            surprise: 0.0,
            worry: 0.0,
            smile: 0.0,
            lids: 0.0,
        }
    }
}

fn spring(value: &mut f64, speed: &mut f64, to: f64, (often, soon): (f64, f64)) {
    let pull = TAU * often;
    *speed += (pull * pull * (to - *value) - 2.0 * soon * pull * *speed) * STEP;
    *value += *speed * STEP;
}

/// Comes nearer to `to`, two thirds of the way in `takes` seconds.
fn ease(value: &mut f64, to: f64, passed: f64, takes: f64) {
    *value = to + (*value - to) * (-passed / takes).exp();
}

impl Body {
    /// Moves on. `went` is how far the hand has carried it meanwhile. With `still` nothing swings or bounces.
    pub fn advance(&mut self, pose: &Pose, went: (f64, f64), passed: Duration, still: bool) {
        if passed > GAP {
            *self = Self::default();
        }
        let time = passed.min(GAP).as_secs_f64();
        if time == 0.0 {
            return;
        }
        let takes = if pose.surprise > self.surprise { 0.04 } else { 0.2 };
        ease(&mut self.surprise, pose.surprise, time, takes);
        ease(&mut self.worry, pose.worry, time, 0.15);
        ease(&mut self.smile, pose.smile, time, 0.12);
        ease(&mut self.lids, pose.lids, time, 0.2);

        let feels = match () {
            () if pose.held => 1.0,
            () if pose.rides => 0.7,
            () => 0.0,
        };
        let hand = (feels * went.0 / time, feels * went.1 / time);
        ease(&mut self.carried.0, hand.0, time, 0.05);
        ease(&mut self.carried.1, hand.1, time, 0.05);
        let speed = self.carried.0.hypot(self.carried.1);
        let flurry = (speed / HURRIES).min(1.0);
        let takes = if flurry > self.flurry { 0.12 } else { 1.1 };
        ease(&mut self.flurry, flurry, time, takes);
        ease(&mut self.shaken, 0.0, time, 3.0);
        if self.carried.0.abs() > SHAKES && self.carried.0 * self.way <= 0.0 {
            self.shaken += 1.0;
            self.way = self.carried.0;
        }

        if still {
            ease(&mut self.lift, if pose.held { LIFTED } else { 0.0 }, time, 0.05);
            (self.roll, self.spins, self.stretch, self.stretches, self.rises) = (0.0, 0.0, 1.0, 0.0, 0.0);
            return;
        }
        self.trembles = (self.trembles + time * TREMBLES).fract();
        let back = (self.carried.0 * HANGS_BACK).clamp(-MOST_ROLL, MOST_ROLL);
        for _ in 0..(time / STEP).round().max(1.0) as u32 {
            spring(&mut self.roll, &mut self.spins, pose.lean + back, SWINGS);
            spring(&mut self.stretch, &mut self.stretches, if pose.held { 1.05 } else { 1.0 }, SQUASHES);
            if pose.held {
                self.rises = 0.0;
                ease(&mut self.lift, LIFTED, STEP, 0.05);
            } else if self.lift > 0.0 || self.rises > 0.0 {
                self.rises -= GRAVITY * STEP;
                self.lift += self.rises * STEP;
                if self.lift <= 0.0 {
                    self.lift = 0.0;
                    self.stretches += self.rises * 0.014;
                    self.rises = if self.rises < -RESTS { -self.rises * BOUNCE } else { 0.0 };
                }
            }
        }
    }

    /// Someone has just taken hold of it.
    pub fn is_grabbed(&mut self, panic: f64) {
        self.flurry = (0.75 * panic).min(1.0);
        self.stretches -= 3.6;
        self.shaken = 0.0;
        self.way = 0.0;
    }

    /// It gets ready to leap.
    pub fn crouches(&mut self) {
        self.stretches -= 3.4;
    }

    /// It comes down from somewhere, so fast in logical pixels in a second.
    pub fn lands(&mut self, speed: f64) {
        self.stretches -= (speed * 0.012).min(5.0);
        self.rises = (speed * 0.2).min(230.0);
    }

    /// It runs into something at its right, or at its left.
    pub fn bumps(&mut self, right: bool) {
        self.spins += if right { -170.0 } else { 170.0 };
        self.stretches -= 2.2;
    }

    pub fn flurry(&self) -> f64 {
        self.flurry
    }

    pub fn is_dizzy(&self) -> bool {
        self.shaken >= DIZZY
    }

    fn tremble(&self, times: f64) -> f64 {
        if self.lift > 0.0 { (TAU * (self.trembles + times)).sin() * self.flurry } else { 0.0 }
    }

    /// In degrees, clockwise.
    pub fn roll(&self) -> f64 {
        (self.roll + 2.2 * self.tremble(0.25)).clamp(-40.0, 40.0)
    }

    pub fn stretch(&self) -> f64 {
        self.stretch.clamp(0.74, 1.14)
    }

    /// Logical pixels to the right and up.
    pub fn shift(&self) -> (f64, f64) {
        (1.6 * self.tremble(0.0), self.lift)
    }

    pub fn surprise(&self) -> f64 {
        self.surprise
    }

    /// The two do not go together on one face.
    pub fn worry(&self) -> f64 {
        self.worry * (1.0 - self.surprise)
    }

    pub fn smile(&self) -> f64 {
        self.smile
    }

    pub fn lids(&self) -> f64 {
        self.lids
    }

    /// Whether it is on its way to something, for which it takes more pictures.
    pub fn moves(&self) -> bool {
        self.lift > 0.0 || self.spins.abs() > 2.0 || self.stretches.abs() > 0.05
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const FRAME: Duration = Duration::from_millis(20);
    const HELD: Pose = Pose { held: true, rides: false, lean: 0.0, surprise: 0.0, worry: 1.0, smile: 0.0, lids: 0.0 };

    fn run(body: &mut Body, pose: &Pose, went: (f64, f64), frames: usize) {
        for _ in 0..frames {
            body.advance(pose, went, FRAME, false);
        }
    }

    #[test]
    fn it_hangs_back_swings_and_comes_to_rest() {
        let mut body = Body::default();
        body.is_grabbed(1.0);
        run(&mut body, &HELD, (12.0, 0.0), 15);
        assert!(body.roll() > 8.0, "clockwise, so that the chin stays behind: {}", body.roll());
        assert!(body.shift().1 > 0.9 * LIFTED && body.flurry() > 0.6);
        let mut lowest = 0.0;
        for _ in 0..50 {
            run(&mut body, &HELD, (0.0, 0.0), 1);
            lowest = body.roll().min(lowest);
        }
        assert!(lowest < -3.0, "it swings through: {lowest}");
        run(&mut body, &HELD, (0.0, 0.0), 200);
        assert!(body.roll().abs() < 0.5 && body.flurry() < 0.05, "it has calmed down");
    }

    #[test]
    fn it_falls_bounces_and_stays_down() {
        let mut body = Body::default();
        run(&mut body, &HELD, (0.0, 0.0), 30);
        let (mut heights, mut flattest) = (Vec::new(), 1.0);
        for _ in 0..150 {
            run(&mut body, &Pose::default(), (0.0, 0.0), 1);
            heights.push(body.shift().1);
            flattest = body.stretch().min(flattest);
        }
        let landed = heights.iter().position(|height| *height == 0.0).unwrap();
        assert!(heights[landed..].iter().any(|height| *height > 1.0), "it bounces");
        assert!(flattest < 0.95, "{flattest}");
        assert_eq!(heights.last(), Some(&0.0));
        assert!(!body.moves());
    }

    #[test]
    fn whoever_is_shaken_gets_dizzy() {
        let dizzy = |frames: usize, went: f64| {
            let mut body = Body::default();
            for turn in 0..12 {
                run(&mut body, &HELD, (if turn % 2 == 0 { went } else { -went }, 0.0), frames);
            }
            body.is_dizzy()
        };
        assert!(dizzy(8, 20.0));
        assert!(!dizzy(8, 4.0), "not when it is rocked");
        assert!(!dizzy(100, 20.0), "nor when it is moved about");
    }

    #[test]
    fn nothing_swings_under_reduced_motion_and_no_time_is_made_up_for() {
        let mut body = Body::default();
        body.is_grabbed(1.0);
        for _ in 0..30 {
            body.advance(&HELD, (30.0, 0.0), FRAME, true);
        }
        assert_eq!((body.stretch(), body.moves()), (1.0, true));
        assert!(body.worry() > 0.9);
        body.advance(&Pose::default(), (0.0, 0.0), Duration::from_secs(5), false);
        assert!(!body.moves() && body.roll() == 0.0);
        // However often the pictures come, nothing leaves its bounds.
        let mut body = Body::default();
        for (turn, millis) in (0..500).zip([16, 33, 200, 5, 390].into_iter().cycle()) {
            let went = if turn % 2 == 0 { 900.0 } else { -900.0 };
            body.advance(&HELD, (went, went), Duration::from_millis(millis), false);
            assert!((0.74..=1.14).contains(&body.stretch()) && body.roll().abs() <= 40.0);
        }
    }
}
