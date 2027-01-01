//! Tells what a text is about, by what it means: a small model finds the place of the text among all texts, and the nearest of a few
//! examples says the rest. They are in `topics.tsv`, and their places in `topics.bin`, in the same order (see
//! `crates/anone-eval/screens/topics.py`). The model writes nothing. How well that goes is in `docs/design/v2/results.md`.

use anone_mind::{
    Meaning, meaning,
    model::{Model, Stop},
    sight::Topic,
};
use std::time::Duration;

/// What Ruri was taught to read in front of a text when it is to be put in order by what it is about.
const PREFIX: &str = "トピック: ";
/// It may have to be started first.
const PATIENCE: Duration = Duration::from_secs(20);
/// By how much the nearest has to be nearer than the next, as found out with pages for trying things out.
const SURE: f32 = 0.05;
/// Of each kind so many examples count, the nearest ones.
const COUNT: usize = 2;

const EXAMPLES: &str = include_str!("topics.tsv");
static PLACES: &[u8] = include_bytes!("topics.bin");

/// What someone has made of a text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum About {
    Topic(Topic),
    /// It is nobody's business, such as the person's health or money.
    Private,
    /// Nothing in particular, or nobody knows.
    Nothing,
}

/// Who can tell what a text is about. That is all that it may say of it.
pub trait Reader {
    /// Gets ready. False if it cannot.
    fn ready(&mut self) -> bool;
    fn read(&mut self, text: &str, stop: &Stop) -> About;
}

pub struct Topics {
    /// It answers with a [`Meaning`]. The examples are only right for Ruri v3 70M.
    model: Box<dyn Model>,
    examples: Vec<(About, Vec<f32>)>,
    /// What all of the examples have in common says nothing.
    middle: Vec<f32>,
}

impl Topics {
    pub fn new(model: Box<dyn Model>) -> Self {
        let kinds: Vec<About> = EXAMPLES.lines().filter_map(|line| kind(line.split_once('\t')?.0)).collect();
        let length = PLACES.len() / kinds.len();
        let places: Vec<Vec<f32>> = PLACES
            .chunks_exact(length)
            .map(|place| unit(place.iter().map(|x| f32::from(x.cast_signed())).collect()))
            .collect();
        let middle: Vec<f32> =
            (0..length).map(|i| places.iter().map(|place| place[i]).sum::<f32>() / places.len() as f32).collect();
        let examples = kinds.into_iter().zip(places.iter().map(|place| apart(place, &middle))).collect();
        Self { model, examples, middle }
    }

    fn ask(&mut self, text: &str, stop: &Stop) -> Option<Meaning> {
        meaning(&mut *self.model, &format!("{PREFIX}{text}"), PATIENCE, stop).ok()
    }

    fn nearest(&self, place: &[f32]) -> About {
        if place.len() != self.middle.len() {
            return About::Nothing;
        }
        let place = apart(place, &self.middle);
        let mut kinds: Vec<(About, Vec<f32>)> = vec![];
        for (kind, example) in &self.examples {
            let near = example.iter().zip(&place).map(|(a, b)| a * b).sum();
            match kinds.iter_mut().find(|(other, _)| other == kind) {
                Some((_, all)) => all.push(near),
                None => kinds.push((*kind, vec![near])),
            }
        }
        let mut kinds: Vec<(f32, About)> = kinds
            .into_iter()
            .map(|(kind, mut all)| {
                all.sort_by(|a, b| b.total_cmp(a));
                all.truncate(COUNT);
                (all.iter().sum::<f32>() / all.len() as f32, kind)
            })
            .collect();
        kinds.sort_by(|a, b| b.0.total_cmp(&a.0));
        match kinds[..] {
            // Even if it is not sure.
            [(_, About::Private), ..] => About::Private,
            [(first, kind), (second, _), ..] if first - second >= SURE => kind,
            _ => About::Nothing,
        }
    }
}

impl Reader for Topics {
    fn ready(&mut self) -> bool {
        self.ask("", &Stop::default()).is_some()
    }

    fn read(&mut self, text: &str, stop: &Stop) -> About {
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        if text.is_empty() {
            return About::Nothing;
        }
        self.ask(&text, stop).map_or(About::Nothing, |meaning| self.nearest(&meaning.place()))
    }
}

fn kind(name: &str) -> Option<About> {
    match name {
        "Private" => Some(About::Private),
        "Nothing" => Some(About::Nothing),
        _ => Topic::ALL.into_iter().find(|topic| format!("{topic:?}") == name).map(About::Topic),
    }
}

fn unit(mut place: Vec<f32>) -> Vec<f32> {
    let length = place.iter().map(|x| x * x).sum::<f32>().sqrt().max(f32::MIN_POSITIVE);
    place.iter_mut().for_each(|x| *x /= length);
    place
}

fn apart(place: &[f32], middle: &[f32]) -> Vec<f32> {
    unit(place.iter().zip(middle).map(|(a, b)| a - b).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use anone_mind::model::{NoModel, ScriptedModel};

    #[test]
    fn there_is_a_place_for_every_example() {
        let topics = Topics::new(Box::new(NoModel));
        assert_eq!(topics.examples.len(), EXAMPLES.lines().count(), "each has a name that is known");
        assert_eq!(PLACES.len(), topics.examples.len() * topics.middle.len());
        for topic in Topic::ALL {
            let count = topics.examples.iter().filter(|(kind, _)| *kind == About::Topic(topic)).count();
            assert!(count >= COUNT, "{topic:?}");
        }
    }

    #[test]
    fn says_what_the_nearest_examples_are() {
        let length = PLACES.len() / EXAMPLES.lines().count();
        let of = |name: &str| {
            let at = EXAMPLES.lines().position(|line| line.starts_with(name)).unwrap();
            let place: Vec<f32> = PLACES[at * length..][..length].iter().map(|x| f32::from(x.cast_signed())).collect();
            Meaning::new(&place).unwrap().line()
        };
        let model = ScriptedModel::new(&[&of("Cooking"), &of("Private"), "no meaning"]);
        let mut topics = Topics::new(Box::new(model));
        let mut read = || topics.read("なにか", &Stop::default());
        assert_eq!(read(), About::Topic(Topic::Cooking));
        assert_eq!(read(), About::Private);
        assert_eq!(read(), About::Nothing);
    }
}
