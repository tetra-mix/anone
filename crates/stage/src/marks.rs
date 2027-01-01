//! The signs beside a head that tell how a mascot feels, as in a comic. They are paths, so that they look the same on every
//! system, and they move by a few pictures in a second, so that they cost next to nothing.

use crate::theme::Theme;
use anone_core::Place;
use std::{f64::consts::TAU, fmt::Write, time::Duration};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sign {
    Sleep,
    Anger,
    Sweat,
    Alert,
    Question,
    Heart,
    Note,
    Dizzy,
    /// It is about to look at a window, or does.
    Lens,
    /// Something is on its mind, and it does not say so.
    Thought(Idea),
}

/// What a mascot can think of, as a picture in a bubble.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Idea {
    RiceBall,
    Cake,
    Ball,
    Book,
    Flower,
    Moon,
    Home,
    Friend,
    Pointer,
    Gift,
    Window,
    Star,
}

/// A sign as it looks for a moment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mark {
    pub place: Place,
    pub sign: Sign,
    /// Counts the pictures.
    pub frame: u32,
    /// How far the head is to the right of its place and above it, in logical pixels.
    pub shift: (i32, i32),
}

impl Sign {
    #[cfg(test)]
    pub const ALL: [Self; 10] = [
        Self::Sleep,
        Self::Anger,
        Self::Sweat,
        Self::Alert,
        Self::Question,
        Self::Heart,
        Self::Note,
        Self::Dizzy,
        Self::Lens,
        Self::Thought(Idea::RiceBall),
    ];

    fn rate(self) -> f64 {
        match self {
            Self::Sleep => 5.0,
            Self::Anger => 6.0,
            _ => 12.0,
        }
    }

    pub fn frame(self, shown: Duration) -> u32 {
        let frame = (shown.as_secs_f64() * self.rate()) as u32;
        // Once a thought is there, it stays as it is and need not be painted again.
        if let Self::Thought(_) = self { frame.min(6) } else { frame }
    }

    /// The picture that shows the sign best, for someone who wants less motion.
    pub fn still(self) -> u32 {
        self.frame(Duration::from_millis(if self == Self::Sleep { 4200 } else { 600 }))
    }

    /// As an SVG around the middle of the head, which reaches about 58 to the sides and 50 up.
    pub fn draw(self, frame: u32, theme: &Theme) -> String {
        let time = f64::from(frame) / self.rate();
        let mut svg = String::new();
        let mut add = |x: f64, y: f64, size: f64, turn: f64, opacity: f64, shape: &str| {
            write!(
                svg,
                r#"<g transform="translate({x:.1} {y:.1}) rotate({turn:.0}) scale({size:.2})" opacity="{:.2}">{shape}</g>"#,
                opacity.clamp(0.0, 1.0)
            )
            .expect("a string takes everything");
        };
        // Comes up a little too large at first.
        let pops = |time: f64| {
            if time < 0.1 {
                0.6
            } else if time < 0.25 {
                1.2
            } else {
                1.0
            }
        };
        let Theme { ink, edge, own, guest, gift, cross, .. } = theme;
        match self {
            Self::Sleep => {
                // One after the other rises, grows and fades.
                const TAKES: f64 = 3.6;
                for count in 0..3 {
                    let time = time - 1.2 * f64::from(count);
                    if time < 0.0 {
                        continue;
                    }
                    let part = (time % TAKES) / TAKES;
                    let (x, y) = (42.0 + 20.0 * part + 3.0 * (TAU * part).sin(), -34.0 - 34.0 * part);
                    let shape = line("M-4 -4.5H4L-4 4.5H4", ink, 2.2);
                    add(x, y, 0.7 + 0.6 * part, -8.0, (6.0 * part).min(3.0 * (1.0 - part)), &shape);
                }
            }
            Self::Anger => {
                let size = pops(time) + 0.08 * (TAU * time * 1.2).sin();
                let shape = "M-2.5 -9V-5Q-2.5 -2.5 -5 -2.5H-9M2.5 -9V-5Q2.5 -2.5 5 -2.5H9M-2.5 9V5Q-2.5 2.5 -5 2.5H-9M2.5 9V5Q2.5 2.5 5 2.5H9";
                add(46.0, -40.0, size, 10.0, 1.0, &line(shape, cross, 3.0));
            }
            Self::Sweat => {
                // They fly off to both sides.
                const TAKES: f64 = 0.8;
                for (count, side) in [(0, 1.0), (1, -1.0), (2, 1.0)] {
                    let part = (time / TAKES + f64::from(count) / 3.0).fract();
                    let far = f64::from(count % 2) * 4.0;
                    let (x, y) = (side * (44.0 + 20.0 * part), -34.0 - far - 22.0 * part + 26.0 * part * part);
                    let shape = solid(
                        "M0 -6.5C2.8 -2.6 4.2 -.6 4.2 1.8A4.2 4.2 0 0 1 -4.2 1.8C-4.2 -.6 -2.8 -2.6 0 -6.5Z",
                        own,
                    );
                    add(x, y, 1.0, side * (35.0 + 25.0 * part), 4.0 * (1.0 - part), &shape);
                }
            }
            Self::Alert => {
                let shape = line("M0 -9V1.5M0 7.6V7.7", ink, 4.0);
                add(48.0, -48.0, pops(time), 12.0, 1.0, &shape);
            }
            Self::Question => {
                let shape = line("M-4.6 -5.2C-4.6 -10.8 4.8 -10.8 4.8 -5.2C4.8 -1.6 0 -1.8 0 2.2M0 8V8.1", ink, 3.2);
                add(48.0, -46.0, pops(time), 10.0 + 6.0 * (TAU * time * 0.7).sin(), 1.0, &shape);
            }
            Self::Heart => {
                // Another one after a while.
                let part = (time % 3.4 / 1.8).min(1.0);
                let shape = solid(
                    "M0 7C-9 .6 -8.4 -6.6 -4 -6.6C-1.8 -6.6 -.5 -5.2 0 -4C.5 -5.2 1.8 -6.6 4 -6.6C8.4 -6.6 9 .6 0 7Z",
                    guest,
                );
                let x = 46.0 + 3.0 * (TAU * part).sin();
                add(x, -36.0 - 24.0 * part, 0.8 + 0.4 * part.min(0.5), 8.0, 3.5 * (1.0 - part), &shape);
            }
            Self::Note => {
                let part = (time % 2.6 / 2.2).min(1.0);
                let turn = 10.0 * (TAU * part * 1.5).sin();
                let shape = format!(
                    "{}{}",
                    line("M2.6 5V-7.5C3.2 -5 6.8 -5 6.8 -1.4", ink, 2.2),
                    solid("M3.7 5.2A3.6 2.9 0 1 1 -3.5 5.2A3.6 2.9 0 1 1 3.7 5.2Z", ink)
                );
                add(46.0 + 8.0 * part, -38.0 - 20.0 * part, 1.05, turn, 3.5 * (1.0 - part), &shape);
            }
            Self::Dizzy => {
                for count in 0..3 {
                    let turn = TAU * (time * 0.8 + f64::from(count) / 3.0);
                    // Those behind the head are smaller.
                    let near = 0.5 + 0.5 * turn.sin();
                    let shape = solid("M0 -7L2 -2.4L7 -2.2L3.1 .9L4.4 5.7L0 3L-4.4 5.7L-3.1 .9L-7 -2.2L-2 -2.4Z", gift);
                    add(40.0 * turn.cos(), -52.0 + 7.0 * turn.sin(), 0.65 + 0.4 * near, 0.0, 0.5 + 0.5 * near, &shape);
                }
            }
            Self::Lens => {
                // It sways over what it is to find.
                let (x, y) = (50.0 + 3.0 * (TAU * time * 0.5).sin(), -22.0 + 2.0 * (TAU * time * 0.9).cos());
                let handle = line("M7.5 7.5L15 15", ink, 5.0);
                let glass = format!(
                    r#"<circle r="11.5" fill="{paper}"/><circle r="10" fill="{own}" fill-opacity=".45" stroke="{ink}" stroke-width="3"/><path d="M-5.4 -2.6A6 6 0 0 1 -1.4 -5.8" fill="none" stroke="{paper}" stroke-width="2.2" stroke-linecap="round"/>"#,
                    paper = theme.paper,
                );
                add(x, y, pops(time), 0.0, 1.0, &format!("{handle}{glass}"));
            }
            Self::Thought(idea) => {
                // Two dots rise from the head, and then the bubble.
                let surface =
                    |shape: &str| format!(r#"<g fill="--paper--" stroke="{edge}" stroke-width="1">{shape}</g>"#);
                for (count, x, y, r) in [(0, 27.0, -48.0, 2.6), (1, 33.0, -54.5, 4.0)] {
                    let time = time - 0.12 * f64::from(count);
                    if time >= 0.0 {
                        add(x, y, pops(time), 0.0, 1.0, &surface(&format!(r#"<circle r="{r}"/>"#)));
                    }
                }
                let time = time - 0.24;
                if time >= 0.0 {
                    let bubble = surface(r#"<rect x="-23" y="-19" width="46" height="38" rx="19"/>"#);
                    add(47.0, -78.0, pops(time), 0.0, 1.0, &format!("{bubble}{}", idea.draw(theme)));
                }
            }
        }
        // White around them, for a dark wall and dark hair.
        svg.replace("--paper--", &theme.paper)
    }
}

impl Idea {
    pub const ALL: [Self; 12] = [
        Self::RiceBall,
        Self::Cake,
        Self::Ball,
        Self::Book,
        Self::Flower,
        Self::Moon,
        Self::Home,
        Self::Friend,
        Self::Pointer,
        Self::Gift,
        Self::Window,
        Self::Star,
    ];

    /// As an SVG that reaches 13 from its middle.
    fn draw(self, theme: &Theme) -> String {
        let Theme { paper, ink, edge, own, guest, gift, cross } = theme;
        match self {
            Self::RiceBall => format!(
                r#"<path d="M-2.6 -9.6Q0 -12 2.6 -9.6Q8.4 -3.4 11.2 4.6Q12.4 9.6 7.4 10H-7.4Q-12.4 9.6 -11.2 4.6Q-8.4 -3.4 -2.6 -9.6Z" fill="{paper}" stroke="{edge}" stroke-width="1.6"/><path d="M-5 2.4H5V10H-5Z" fill="{ink}"/>"#
            ),
            Self::Cake => format!(
                r#"<path d="M-11 -1L9 -7Q11 -4 11 -1Z" fill="{gift}"/><path d="M-11 -1H11V10H-11Z" fill="{gift}"/><path d="M-11 3H11V6H-11Z" fill="{paper}"/><circle cx="3" cy="-8.4" r="3.4" fill="{cross}"/>"#
            ),
            Self::Ball => format!(
                r#"<circle r="10.5" fill="{guest}"/><path d="M-10.5 0Q0 -6 10.5 0M0 -10.5Q-6 0 0 10.5" fill="none" stroke="{paper}" stroke-width="2.2"/>"#
            ),
            Self::Book => format!(
                r#"<path d="M0 -6Q-5 -9.4 -12 -8V7.4Q-5 6 0 9.4Z" fill="{own}"/><path d="M0 -6Q5 -9.4 12 -8V7.4Q5 6 0 9.4Z" fill="{own}"/><path d="M0 -6V9.4M-8.6 -3.6L-3.6 -2.6M-8.6 1L-3.6 2M8.6 -3.6L3.6 -2.6M8.6 1L3.6 2" stroke="{paper}" stroke-width="1.8" stroke-linecap="round"/>"#
            ),
            Self::Flower => {
                let petals: String = (0..5)
                    .map(|n| format!(r#"<circle cy="-6.4" r="4.6" transform="rotate({})" fill="{guest}"/>"#, 72 * n))
                    .collect();
                format!(r#"{petals}<circle r="3.8" fill="{gift}"/>"#)
            }
            Self::Moon => {
                format!(r#"<path d="M4 -10.4A10.6 10.6 0 1 0 10.4 4.6A8.6 8.6 0 0 1 4 -10.4Z" fill="{gift}"/>"#)
            }
            Self::Home => format!(
                r#"<path d="M-8 -1H8V10H-8Z" fill="{gift}"/><path d="M-12 0L0 -10.6L12 0Z" fill="{cross}" stroke="{cross}" stroke-width="1.6" stroke-linejoin="round"/><path d="M-2.8 10V4.4A2.8 2.8 0 0 1 2.8 4.4V10Z" fill="{ink}"/>"#
            ),
            Self::Friend => {
                let head = |x: f64, color: &str| {
                    format!(
                        r#"<g transform="translate({x} 0)"><ellipse rx="7.4" ry="6.8" fill="{color}"/><path d="M-2.4 -1V.8M2.4 -1V.8" stroke="{ink}" stroke-width="1.7" stroke-linecap="round"/></g>"#
                    )
                };
                format!("{}{}", head(-7.6, own), head(7.6, guest))
            }
            Self::Pointer => format!(
                r#"<path d="M-6 -10.4V7.4L-1.6 3.4L1.4 10L4.8 8.4L1.9 2.2H7.6Z" fill="{ink}" stroke="{ink}" stroke-width="1.4" stroke-linejoin="round"/>"#
            ),
            Self::Gift => format!(
                r#"<path d="M-9 -1H9V10H-9Z" fill="{own}"/><path d="M-10.6 -5H10.6V0H-10.6Z" fill="{own}"/><path d="M0 -5V10M-10.6 0H10.6" stroke="{paper}" stroke-width="2.4"/><path d="M0 -5C-8 -5 -7 -12 0 -5C7 -12 8 -5 0 -5Z" fill="none" stroke="{cross}" stroke-width="2.2" stroke-linejoin="round"/>"#
            ),
            Self::Window => format!(
                r#"<rect x="-12" y="-9" width="24" height="18" rx="3" fill="{own}"/><rect x="-10" y="-4" width="20" height="11" rx="1.4" fill="{paper}"/><path d="M-9 -6.4H-8.9M-5.6 -6.4H-5.5" stroke="{paper}" stroke-width="2" stroke-linecap="round"/>"#
            ),
            Self::Star => format!(
                r#"<path d="M0 -10L3 -3.6L10 -3L4.7 1.6L6.4 8.6L0 4.8L-6.4 8.6L-4.7 1.6L-10 -3L-3 -3.6Z" fill="{gift}" stroke="{gift}" stroke-width="1.6" stroke-linejoin="round"/>"#
            ),
        }
    }
}

fn line(path: &str, color: &str, width: f64) -> String {
    let around = width + 2.6;
    format!(
        r#"<g fill="none" stroke-linecap="round" stroke-linejoin="round"><path d="{path}" stroke="--paper--" stroke-width="{around}"/><path d="{path}" stroke="{color}" stroke-width="{width}"/></g>"#
    )
}

fn solid(path: &str, color: &str) -> String {
    format!(
        r#"<path d="{path}" fill="{color}" stroke="--paper--" stroke-width="2.6" stroke-linejoin="round" paint-order="stroke"/>"#
    )
}
