//! What the mascots and their things cast on the screen: a soft outline behind them, as the light comes from the top left, and
//! a shadow on the ground. Off the ground that one fades, and the outline sinks away from them.

use crate::ledge::FEET;
use ambit::{Ground, Shadow};
use std::time::Duration;

/// In how many seconds most of the way from the ground to the air is done.
const RISES: f64 = 0.09;
/// This far up, in logical pixels, the ground shows the least of someone who bounces.
const FAR_UP: f64 = 38.0;
/// Near enough to be there.
const CLOSE: f64 = 0.005;

/// How far off the ground they are, from 0 to 1. The window goes along with them, so its place does not tell.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Height(f64);

impl Height {
    /// None of the time before counts when `passed` is zero, as after they were not to be seen.
    pub fn advance(&mut self, is_off_the_ground: bool, passed: Duration) {
        let to = f64::from(u8::from(is_off_the_ground));
        let left = (self.0 - to) * (-passed.as_secs_f64() / RISES).exp();
        self.0 = if passed.is_zero() || left.abs() < CLOSE { to } else { to + left };
    }
}

/// The shadow of a mascot, in physical pixels. `x` is its middle in the window and `lift` how far it is above its feet, both
/// in logical pixels. `size` is how large it is, and `stretch` how tall.
pub fn mascot(height: Height, x: f64, lift: f64, size: f64, stretch: f64, scale: f64) -> Shadow {
    let up = (lift / FAR_UP).clamp(0.0, 1.0);
    let near = size * (1.0 - 0.35 * up);
    let ground = Ground {
        middle: (x * scale, (FEET + 1.0) * scale),
        // Who is pressed flat is wider.
        half: (54.0 * near * (2.0 - stretch) * scale, 19.0 * near * scale),
        opacity: 0.42 * (1.0 - height.0) * (1.0 - 0.75 * up),
    };
    Shadow { ground, ..outline(height, scale) }
}

/// That of a thing, which is small and close to the one who has it.
pub fn thing(height: Height, scale: f64) -> Shadow {
    let Shadow { shift: (x, y), blur, opacity, .. } = outline(height, scale);
    Shadow { shift: (x / 2.0, y / 2.0), blur: blur / 2.0, opacity, ..Shadow::default() }
}

/// It stays inside the window, where there is less room at the right than below.
fn outline(Height(height): Height, scale: f64) -> Shadow {
    Shadow {
        shift: ((8.0 + 2.0 * height) * scale, (8.0 + 18.0 * height) * scale),
        blur: (5.0 + 3.0 * height) * scale,
        opacity: 0.36 - 0.08 * height,
        ground: Ground::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::SIZE;

    fn after(mut height: Height, is_off: bool, millis: u64) -> Height {
        for _ in 0..millis / 20 {
            height.advance(is_off, Duration::from_millis(20));
        }
        height
    }

    #[test]
    fn the_ground_is_left_and_found_again() {
        let at = |height| mascot(height, 247.0, 0.0, 1.0, 1.0, 2.0);
        let stands = at(Height::default());
        let rises = at(after(Height::default(), true, 60));
        let held = at(after(Height::default(), true, 1000));
        assert!(stands.ground.opacity > rises.ground.opacity && rises.ground.opacity > 0.0);
        assert_eq!(held.ground.opacity, 0.0);
        // It sinks away from them, and gets softer.
        assert!(held.shift.1 > rises.shift.1 && rises.shift.1 > stands.shift.1);
        assert!(held.blur > stands.blur && held.opacity < stands.opacity);
        assert_eq!(at(after(after(Height::default(), true, 1000), false, 1000)), stands);
        // Nobody has seen how they came there.
        let mut height = Height::default();
        height.advance(true, Duration::ZERO);
        assert_eq!(at(height), held);
    }

    #[test]
    fn a_bounce_makes_it_small_and_faint_and_a_blow_wide() {
        let at = |lift, stretch| mascot(Height::default(), 247.0, lift, 1.0, stretch, 1.0).ground;
        assert!(at(18.0, 1.0).opacity < at(0.0, 1.0).opacity && at(18.0, 1.0).half < at(0.0, 1.0).half);
        assert!(at(0.0, 0.8).half.0 > at(0.0, 1.0).half.0);
    }

    #[test]
    fn it_ends_inside_the_window() {
        let ground = mascot(Height::default(), 247.0, 0.0, 1.06, 0.9, 1.0).ground;
        assert!(ground.middle.0 + ground.half.0 <= SIZE.0 && ground.middle.1 + ground.half.1 <= SIZE.1);
        // What is left of the blur there is too faint to see.
        for shadow in [Height(0.0), Height(1.0)].map(|height| outline(height, 1.0)) {
            assert!(247.0 + 62.0 + shadow.shift.0 + 1.3 * shadow.blur <= SIZE.0, "{shadow:?}");
            assert!(FEET + shadow.shift.1 + 2.0 * shadow.blur <= SIZE.1, "{shadow:?}");
        }
    }
}
