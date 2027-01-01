//! Mascots that act inside a window of the app, where a web view shows each picture of them. What they do comes from there.
//! How their bodies give way to it is as on the desktop. Everything belongs to the main thread.

use crate::{
    body::{Body, Face, Pose},
    cast::{expression, expressions},
};
use ambit::{Error, Rect, Renderer, Result, Surface};
use anone_core::types::{CHARACTER, Look};
use serde::Deserialize;
use std::{collections::HashMap, path::Path, time::Duration};

/// The square of a mascot on the desktop, which the numbers of [`Body`] are for, and how far down in it the feet are.
const SIDE: f64 = 166.0;
const DOWN: f64 = 135.0 / SIDE;
/// How long a motion may wait for the one before it to end.
const WAITS: Duration = Duration::from_secs(2);
/// The surface only has sizes that are a multiple of this, so that it does not change with every picture.
const GRID: i32 = 64;
const LARGEST: i32 = 4096;

/// What one of them does in one picture. Lengths are logical pixels of the window.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Act {
    pub who: String,
    /// None is a thing and not a mascot.
    pub look: Option<Look>,
    pub thing: Option<String>,
    /// Where its feet are.
    pub x: f64,
    pub y: f64,
    /// How wide its square is.
    pub side: f64,
    pub yaw: f64,
    pub pitch: f64,
    pub lean: f64,
    pub surprise: f64,
    pub smile: f64,
    pub lids: f64,
    pub blush: f64,
    pub stretch: Option<f64>,
    pub face: Option<String>,
    /// It has just come down this fast.
    pub lands: Option<f64>,
    pub crouches: bool,
    /// A motion of Ambit that begins now.
    pub plays: Option<String>,
}

/// A part of the window, in physical pixels: RGBA, with the alpha apart from the colors, as a canvas wants it.
#[derive(Debug, Default)]
pub struct Picture {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u8>,
}

struct Member {
    number: u64,
    look: Option<Look>,
    body: Body,
    waits: Option<(String, Duration)>,
}

pub struct Theater {
    renderer: Renderer,
    members: HashMap<String, Member>,
    numbers: u64,
}

impl Theater {
    pub fn new(catalog: &Path) -> Result<Self> {
        let renderer = Renderer::new(Surface::offscreen(GRID, GRID)?, catalog)?;
        Ok(Self { renderer, members: HashMap::new(), numbers: 0 })
    }

    /// The picture after `step`, with the last one in front. Whoever does not act is gone. `size` is that of the window in
    /// logical pixels, and `scale` how many physical ones each of them has.
    pub fn draw(&mut self, acts: &[Act], size: (f64, f64), scale: f64, step: Duration, still: bool) -> Result<Picture> {
        let renderer = &mut self.renderer;
        self.members.retain(|who, member| {
            let stays = acts.iter().any(|act| act.who == *who);
            if !stays {
                renderer.unload(member.number);
            }
            stays
        });
        let mut places = Vec::new();
        for act in acts {
            places.push(self.act(act, scale, step, still)?);
        }

        let edge = |at: f64| ((at * scale).round() as i32).clamp(0, LARGEST);
        let (right, bottom) = (edge(size.0), edge(size.1));
        let all = |least: fn(&Rect) -> i32, most: fn(&Rect) -> i32, end: i32| {
            let from = places.iter().map(|(_, rect)| least(rect)).min().unwrap_or(0).clamp(0, end);
            let to = places.iter().map(|(_, rect)| most(rect)).max().unwrap_or(0).clamp(from, end);
            (from, to - from)
        };
        let (x, width) = all(|r| r.x, |r| r.x + r.width, right);
        let (y, height) = all(|r| r.y, |r| r.y + r.height, bottom);
        let on_grid = |length: i32| (length + GRID - 1) / GRID * GRID;
        // Nobody may be in the window right now, and they live on all the same.
        let (wide, high) = (on_grid(width).max(GRID), on_grid(height).max(GRID));
        self.renderer.resize(wide, high)?;
        for (_, rect) in &mut places {
            (rect.x, rect.y) = (rect.x - x, rect.y - y);
        }
        self.renderer.frame(&places, step)?;
        if width == 0 || height == 0 {
            return Ok(Picture::default());
        }
        let mut pixels = self.renderer.read()?;
        pixels.as_chunks_mut::<4>().0.iter_mut().filter(|pixel| !matches!(pixel[3], 0 | 255)).for_each(|pixel| {
            let alpha = u32::from(pixel[3]);
            for color in &mut pixel[..3] {
                *color = ((u32::from(*color) * 255 + alpha / 2) / alpha).min(255) as u8;
            }
        });
        Ok(Picture { x, y, width: wide, height: high, pixels })
    }

    fn act(&mut self, act: &Act, scale: f64, step: Duration, still: bool) -> Result<(u64, Rect)> {
        let renderer = &mut self.renderer;
        if !self.members.contains_key(&act.who) {
            let number = self.numbers + 1;
            renderer.load(number, act.thing.as_deref().unwrap_or(CHARACTER))?;
            self.numbers = number;
            renderer.set_gestures(number, false)?;
            renderer.set_reduced_motion(number, still)?;
            self.members.insert(act.who.clone(), Member { number, look: None, body: Body::default(), waits: None });
        }
        let Member { number, look, body, waits } = self.members.get_mut(&act.who).expect("it is there by now");
        let number = *number;
        if let Some(wanted) = act.look.as_ref().filter(|wanted| look.as_ref() != Some(wanted)) {
            match renderer.dress(number, &wanted.preset()) {
                Err(Error::Refused(why) | Error::Unsupported(why)) => eprintln!("a look cannot be shown: {why}"),
                result => result?,
            }
            *look = Some(wanted.clone());
        }
        if act.crouches {
            body.crouches();
        }
        if let Some(speed) = act.lands {
            body.lands(speed);
        }
        let pose = Pose {
            lean: act.lean,
            surprise: act.surprise,
            smile: act.smile,
            lids: act.lids,
            blush: act.blush,
            stretch: act.stretch.unwrap_or(1.0),
            face: act.face.as_ref().and_then(|name| Face::ALL.into_iter().find(|face| expression(*face) == name)),
            ..Pose::default()
        };
        body.advance(&pose, (0.0, 0.0), step, still);
        renderer.face(number, act.yaw, act.pitch)?;
        if act.thing.is_none() {
            renderer.bend(number, body.roll(), body.stretch())?;
            for (name, weight) in expressions(body) {
                match renderer.express(number, name, weight) {
                    Ok(()) | Err(Error::Unsupported(_)) => {}
                    Err(error) => return Err(error),
                }
            }
        } else {
            renderer.bend(number, act.lean, 1.0)?;
        }
        if let Some(motion) = &act.plays {
            *waits = Some((motion.clone(), WAITS));
        }
        if let Some((motion, left)) = waits.take() {
            match renderer.play(number, &motion) {
                Err(Error::Blocked) => *waits = left.checked_sub(step).map(|left| (motion, left)),
                Ok(()) | Err(Error::Unsupported(_)) => {}
                Err(error) => return Err(error),
            }
        }

        let (side, units) = (act.side * body.size(), act.side / SIDE);
        let (right, up) = body.shift();
        let edge = |at: f64| (at * scale).round() as i32;
        let (x, y) = (edge(act.x - side / 2.0 + right * units), edge(act.y - side * DOWN - up * units));
        let side = edge(side).max(1);
        Ok((number, Rect { x, y, width: side, height: side }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ambit::DEV_CATALOG;

    const STEP: Duration = Duration::from_millis(33);

    #[test]
    fn it_gives_only_the_part_of_the_window_where_they_are() {
        let mut theater = Theater::new(Path::new(DEV_CATALOG)).unwrap();
        let own = Act { who: "own".into(), x: 200.0, y: 200.0, side: 100.0, ..Act::default() };
        let mut draw = |acts: &[Act]| theater.draw(acts, (400.0, 300.0), 2.0, STEP, false).unwrap();
        let first = draw(std::slice::from_ref(&own));
        assert_eq!((first.x, first.width), (300, 256));
        assert_eq!(first.pixels.len(), (first.width * first.height * 4) as usize);
        assert!(first.pixels.chunks(4).any(|pixel| pixel[3] == 255));

        let other = Act { who: "other".into(), x: 60.0, smile: 1.0, lands: Some(300.0), ..own.clone() };
        let glass = Act { who: "glass".into(), thing: Some("magnifier".into()), x: 120.0, ..own.clone() };
        let all = draw(&[own.clone(), other, glass]);
        assert!(all.x < first.x && all.width > first.width);

        // Half of it is out of the window, and then all of it.
        assert_eq!(draw(&[Act { x: 0.0, ..own.clone() }]).x, 0);
        assert!(draw(&[Act { x: -200.0, ..own }]).pixels.is_empty());
        assert!(draw(&[]).pixels.is_empty());
    }
}
