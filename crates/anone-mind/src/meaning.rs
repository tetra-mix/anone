//! What a text means, as a place among all other texts: what means the same lies close together, whatever words it uses. A small
//! model finds the place. Without one, a mascot goes by the letters alone.

use crate::model::{Limits, Model, ModelError, Prompt, Stop};
use std::{fmt, time::Duration};

/// One byte for each direction is as good as four here.
#[derive(Clone, PartialEq, Eq)]
pub struct Meaning(Vec<i8>);

/// One can guess the text from it, so it gets into no log either.
impl fmt::Debug for Meaning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Meaning")
    }
}

impl Meaning {
    /// None if it points nowhere.
    pub fn new(place: &[f32]) -> Option<Self> {
        let most = place.iter().fold(0.0_f32, |most, x| most.max(x.abs()));
        (most.is_normal() && place.iter().all(|x| x.is_finite()))
            .then(|| Self(place.iter().map(|x| (x / most * 127.0).round() as i8).collect()))
    }

    /// 1 for the same, and less the less they have to do with each other. Only for two that the same model has found.
    pub fn is_like(&self, other: &Self) -> f32 {
        if self.0.len() != other.0.len() {
            return 0.0;
        }
        let times =
            |a: &[i8], b: &[i8]| a.iter().zip(b).map(|(a, b)| i32::from(*a) * i32::from(*b)).sum::<i32>() as f32;
        times(&self.0, &other.0) / (times(&self.0, &self.0) * times(&other.0, &other.0)).sqrt()
    }

    /// Where it is: a direction of length one.
    pub fn place(&self) -> Vec<f32> {
        let length = self.0.iter().map(|x| f32::from(*x).powi(2)).sum::<f32>().sqrt();
        self.0.iter().map(|x| f32::from(*x) / length).collect()
    }

    pub(crate) fn bytes(&self) -> Vec<u8> {
        self.0.iter().map(|x| *x as u8).collect()
    }

    pub(crate) fn from_bytes(bytes: &[u8]) -> Option<Self> {
        bytes.iter().any(|x| *x != 0).then(|| Self(bytes.iter().map(|x| *x as i8).collect()))
    }

    /// For the way from the process of the model, which answers in lines.
    pub fn line(&self) -> String {
        self.bytes().iter().map(|x| format!("{x:02x}")).collect()
    }

    fn from_line(line: &str) -> Option<Self> {
        let bytes: Option<Vec<u8>> =
            line.as_bytes().chunks(2).map(|two| u8::from_str_radix(std::str::from_utf8(two).ok()?, 16).ok()).collect();
        Self::from_bytes(&bytes?)
    }
}

/// `model` is one that answers with [`Meaning::line`].
pub fn meaning(model: &mut dyn Model, text: &str, within: Duration, stop: &Stop) -> Result<Meaning, ModelError> {
    let limits = Limits { tokens: 0, within, grammar: None, seed: 0, temperature: 0.0 };
    let line = model.complete(&Prompt::new(text), &limits, stop)?;
    Meaning::from_line(&line).ok_or(ModelError::Failed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::ScriptedModel;

    #[test]
    fn it_stays_the_same_on_its_way() {
        let here = Meaning::new(&[0.1, -0.2, 0.05]).unwrap();
        let mut model = ScriptedModel::new(&[&here.line(), "no meaning", ""]);
        let mut ask = || meaning(&mut model, "青", Duration::ZERO, &Stop::default());
        assert_eq!(ask().unwrap(), here);
        assert_eq!((ask(), ask()), (Err(ModelError::Failed), Err(ModelError::Failed)));
        assert_eq!(Meaning::from_bytes(&here.bytes()).unwrap(), here);
    }

    #[test]
    fn what_points_the_same_way_is_alike() {
        let of = |place: &[f32]| Meaning::new(place).unwrap();
        assert!((of(&[1.0, 2.0]).is_like(&of(&[0.1, 0.2])) - 1.0).abs() < 0.01);
        assert!(of(&[1.0, 0.0]).is_like(&of(&[0.0, 1.0])).abs() < 0.01);
        assert_eq!(of(&[1.0]).is_like(&of(&[1.0, 0.0])), 0.0, "they are from two models");
        assert!(Meaning::new(&[0.0, 0.0]).is_none() && Meaning::new(&[f32::NAN, 1.0]).is_none());
    }
}
