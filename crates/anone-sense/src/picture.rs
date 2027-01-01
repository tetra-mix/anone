//! One picture of one window, and what can be told from it. It is only ever in memory, and gone once it has been looked at.

use anone_mind::sight::Motif;

/// Three bytes for each pixel, without any padding. It has no `Debug` and no way into a file.
pub struct Picture {
    width: usize,
    height: usize,
    rgb: Vec<u8>,
}

/// A part of a picture, in pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Picture {
    /// From rows of pixels of four bytes each, where `order` says at which of them red, green and blue are. None if it does not add up,
    /// or if there is nothing on it.
    pub fn new(width: usize, height: usize, row: usize, pixels: &[u8], order: [usize; 3]) -> Option<Self> {
        let is_whole =
            width > 0 && height > 0 && row >= width.checked_mul(4)? && pixels.len() >= row.checked_mul(height)?;
        if !is_whole || order.iter().any(|at| *at > 3) {
            return None;
        }
        let rgb: Vec<u8> = pixels
            .chunks_exact(row)
            .take(height)
            .flat_map(|row| row[..width * 4].as_chunks::<4>().0)
            .flat_map(|pixel| order.map(|at| pixel[at]))
            .collect();
        // What an app does not want to be seen comes out in one colour.
        let is_empty = rgb.as_chunks::<3>().0.windows(2).all(|two| two[0] == two[1]);
        (!is_empty).then_some(Self { width, height, rgb })
    }

    #[cfg(all(test, any(target_os = "macos", target_os = "windows")))]
    pub(crate) fn colour_at(&self, x: f64, y: f64) -> [u8; 3] {
        let at = (self.height as f64 * y) as usize * self.width + (self.width as f64 * x) as usize;
        self.rgb.as_chunks().0[at]
    }

    /// Where the thing itself mostly is, with the tools and the lists around it left out: a square a bit to the left of the middle.
    pub(crate) fn heart(&self) -> Part {
        let side = ((self.height as f64 * 0.85) as usize).clamp(1, self.width);
        let from = |whole: usize, at: f64| {
            ((whole as f64 * at - side as f64 / 2.0).max(0.0) as usize).min(whole.saturating_sub(side))
        };
        Part { x: from(self.width, 0.35), y: from(self.height, 0.45), width: side, height: side.min(self.height) }
    }

    /// That part as a square of `size` by `size`, from 0 to 1, one colour after the other.
    pub(crate) fn squeezed(&self, part: Part, size: usize) -> Vec<f32> {
        let (across, down) = (weights(part.width, size), weights(part.height, size));
        let mut out = vec![0.0; 3 * size * size];
        for colour in 0..3 {
            // First each row that is needed, then the rows with each other.
            let rows: Vec<f32> = (0..part.height)
                .flat_map(|y| {
                    let start = ((part.y + y) * self.width + part.x) * 3 + colour;
                    across.iter().map(move |(first, weights)| {
                        let pixels = self.rgb[start + first * 3..].iter().step_by(3);
                        weights.iter().zip(pixels).map(|(weight, pixel)| weight * f32::from(*pixel)).sum::<f32>()
                    })
                })
                .collect();
            for (y, (first, weights)) in down.iter().enumerate() {
                for x in 0..size {
                    let sum: f32 =
                        weights.iter().enumerate().map(|(i, weight)| weight * rows[(first + i) * size + x]).sum();
                    out[(colour * size + y) * size + x] = (sum / 255.0).clamp(0.0, 1.0);
                }
            }
        }
        out
    }
}

/// For each pixel of the result, the first one that it is made of, and how much of each from there on. When it gets smaller, all that
/// it covers counts, so that thin lines do not get lost.
fn weights(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let scale = from as f32 / to as f32;
    let reach = scale.max(1.0);
    (0..to)
        .map(|i| {
            let middle = (i as f32 + 0.5) * scale;
            let first = (middle - reach).floor().max(0.0) as usize;
            let last = ((middle + reach).ceil() as usize).min(from);
            let mut weights: Vec<f32> =
                (first..last).map(|at| (1.0 - ((at as f32 + 0.5 - middle) / reach).abs()).max(0.0)).collect();
            let sum: f32 = weights.iter().sum();
            weights.iter_mut().for_each(|weight| *weight /= sum);
            (first, weights)
        })
        .collect()
}

/// Whoever can tell what is on a picture. It can only say what is on a list, so nothing that is written on the screen can get through.
pub trait Judge {
    /// Gets ready before there is a picture, so that none has to wait. False if it cannot.
    fn ready(&mut self) -> bool;

    /// What is to be seen in the middle of it. None if it is not sure.
    fn judge(&mut self, picture: &Picture) -> Option<Motif>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_what_adds_up() {
        // Two by two, with four bytes too many in each row.
        let pixels = [1, 2, 3, 0, 4, 5, 6, 0, 9, 9, 9, 9, 7, 8, 9, 0, 10, 11, 12, 0, 9, 9, 9, 9];
        let picture = Picture::new(2, 2, 12, &pixels, [2, 1, 0]).unwrap();
        assert_eq!(picture.rgb, [3, 2, 1, 6, 5, 4, 9, 8, 7, 12, 11, 10]);
        assert!(Picture::new(2, 2, 12, &pixels[..20], [2, 1, 0]).is_none());
        assert!(Picture::new(2, 2, 4, &pixels, [2, 1, 0]).is_none());
        assert!(Picture::new(0, 2, 12, &pixels, [2, 1, 0]).is_none());
        assert!(Picture::new(2, 2, 8, &[7; 16], [0, 1, 2]).is_none(), "there is nothing on it");
    }

    #[test]
    fn squeezes_without_losing_anything() {
        let (width, height) = (400, 300);
        let pixels: Vec<u8> =
            (0..width * height).flat_map(|i| [if i % width < 200 { 255 } else { 0 }, 51, 0, 0]).collect();
        let picture = Picture::new(width, height, width * 4, &pixels, [0, 1, 2]).unwrap();
        let small = picture.squeezed(Part { x: 0, y: 0, width, height }, 10);
        assert!((small[..10].iter().sum::<f32>() - 5.0).abs() < 0.01);
        assert!(small[0] > 0.99 && small[9] < 0.01);
        assert!(small[100..200].iter().all(|green| (green - 0.2).abs() < 0.001));
        for (width, height) in [(400, 300), (100, 300), (1, 300), (300, 1)] {
            let pixels: Vec<u8> = (0..width * height * 4).map(|i| i as u8).collect();
            let picture = Picture::new(width, height, width * 4, &pixels, [0, 1, 2]).unwrap();
            let Part { x, y, width: w, height: h } = picture.heart();
            assert!(w > 0 && h > 0 && x + w <= width && y + h <= height);
            assert_eq!(picture.squeezed(picture.heart(), 224).len(), 3 * 224 * 224);
        }
    }
}
