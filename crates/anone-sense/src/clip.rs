//! Tells pictures apart with the half of CLIP that looks at them. What it makes of a picture is held against what the other half has
//! made of a few words, which is in `words.bin` (see `crates/anone-eval/screens/vectors.py`). It writes nothing, and only points at one
//! of them. How well that goes is in `docs/design/v2/results.md`.

use crate::picture::{Judge, Part, Picture};
use anone_mind::sight::Motif;
use std::{path::PathBuf, sync::Arc};
use tract_onnx::prelude::*;

const SIZE: usize = 224;
const LENGTH: usize = 512;
/// What it has learned with.
const MEAN: [f32; 3] = [0.481_454_66, 0.457_827_5, 0.408_210_73];
const SPREAD: [f32; 3] = [0.268_629_54, 0.261_302_6, 0.275_777_1];
const SHARPNESS: f32 = 100.0;
/// How sure it has to be, as found out with the screens for trying things out.
const SURE: f32 = 0.5;

static WORDS: &[u8] = include_bytes!("words.bin");

/// The last is for all that is nothing in particular. Someone and their face are one.
const MOTIFS: [Option<Motif>; 28] = [
    Some(Motif::Dog),
    Some(Motif::Cat),
    Some(Motif::Bird),
    Some(Motif::Fish),
    Some(Motif::Horse),
    Some(Motif::Rabbit),
    Some(Motif::Bear),
    Some(Motif::Elephant),
    Some(Motif::Giraffe),
    Some(Motif::Person),
    Some(Motif::Person),
    Some(Motif::Flower),
    Some(Motif::Forest),
    Some(Motif::Mountain),
    Some(Motif::Sea),
    Some(Motif::NightSky),
    Some(Motif::City),
    Some(Motif::House),
    Some(Motif::Car),
    Some(Motif::Train),
    Some(Motif::Plane),
    Some(Motif::Ship),
    Some(Motif::Food),
    Some(Motif::Guitar),
    Some(Motif::Piano),
    Some(Motif::Robot),
    Some(Motif::Dragon),
    None,
];

pub struct Clip {
    file: PathBuf,
    /// Only while it is needed, because it takes up some 200 MB.
    model: Option<Arc<TypedRunnableModel>>,
}

impl Clip {
    pub fn new(file: PathBuf) -> Self {
        Self { file, model: None }
    }

    fn open(&self) -> TractResult<Arc<TypedRunnableModel>> {
        tract_onnx::onnx()
            // What the file says about sizes does not go with a picture at a time.
            .with_ignore_output_shapes(true)
            .with_ignore_value_info(true)
            .model_for_path(&self.file)?
            .with_input_fact(0, f32::fact([1, 3, SIZE, SIZE]).into())?
            .into_optimized()?
            .into_runnable()
    }

    /// How close a part of a picture is to each of the words.
    fn close_to(&self, picture: &Picture, part: Part) -> Option<Vec<f32>> {
        let mut pixels = picture.squeezed(part, SIZE);
        for (colour, pixels) in pixels.as_chunks_mut::<{ SIZE * SIZE }>().0.iter_mut().enumerate() {
            pixels.iter_mut().for_each(|pixel| *pixel = (*pixel - MEAN[colour]) / SPREAD[colour]);
        }
        let input = Tensor::from_shape(&[1, 3, SIZE, SIZE], &pixels).ok()?;
        let output = self.model.as_ref()?.run(tvec!(input.into())).ok()?;
        let output = output.first()?.to_plain_array_view::<f32>().ok()?;
        let seen = output.as_slice().filter(|seen| seen.len() == LENGTH)?;
        let length = seen.iter().map(|x| x * x).sum::<f32>().sqrt();
        let (numbers, _) = WORDS.as_chunks::<4>();
        let words = numbers.as_chunks::<LENGTH>().0.iter();
        Some(
            words
                .map(|word| word.iter().zip(seen).map(|(a, b)| f32::from_le_bytes(*a) * b).sum::<f32>() / length)
                .collect(),
        )
    }
}

impl Judge for Clip {
    /// It takes about a second.
    fn ready(&mut self) -> bool {
        if self.model.is_none() {
            self.model = self.open().ok();
        }
        self.model.is_some()
    }

    fn judge(&mut self, picture: &Picture) -> Option<Motif> {
        surest(&self.close_to(picture, picture.heart())?, &MOTIFS, SURE).flatten()
    }
}

/// The one that is closest, those that mean the same taken together, if it is so by enough.
fn surest<T: Copy + PartialEq>(close: &[f32], meanings: &[T], enough: f32) -> Option<T> {
    let most = close.iter().copied().fold(f32::MIN, f32::max);
    let parts: Vec<f32> = close.iter().map(|close| ((close - most) * SHARPNESS).exp()).collect();
    let all: f32 = parts.iter().sum();
    let share = |meaning: T| {
        meanings.iter().zip(&parts).filter(|(other, _)| **other == meaning).map(|(_, part)| part / all).sum::<f32>()
    };
    let (sure, meaning) =
        meanings.iter().map(|meaning| (share(*meaning), *meaning)).max_by(|a, b| a.0.total_cmp(&b.0))?;
    (sure >= enough).then_some(meaning)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_words_for_everything() {
        let (numbers, rest) = WORDS.as_chunks::<4>();
        assert!(rest.is_empty());
        assert_eq!(numbers.len(), MOTIFS.len() * LENGTH);
        for word in numbers.as_chunks::<LENGTH>().0 {
            let length: f32 = word.iter().map(|x| f32::from_le_bytes(*x).powi(2)).sum();
            assert!((length - 1.0).abs() < 1e-3);
        }
    }

    #[test]
    fn says_nothing_if_it_is_not_sure() {
        assert_eq!(surest(&[0.20, 0.25, 0.20], &[1, 2, 3], 0.5), Some(2));
        assert_eq!(surest(&[0.245, 0.25, 0.245], &[1, 2, 3], 0.5), None);
        // Two that mean the same add up.
        assert_eq!(surest(&[0.25, 0.25, 0.25], &[1, 1, 2], 0.5), Some(1));
        assert_eq!(surest(&[f32::NAN, f32::NAN], &[1, 2], 0.5), None);
    }
}
