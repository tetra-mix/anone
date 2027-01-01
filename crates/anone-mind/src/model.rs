//! Where a language model comes in. It only ever puts something in words or picks one of several. It has no tools, and nothing that it
//! says is taken for a fact.

use crate::words::one_line;
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

/// Examples and then the same again with the last field left open. Small models do far better with that than with instructions.
#[derive(Clone, Default)]
pub struct Prompt(String);

impl Prompt {
    /// `text` is written by us, and ends with an empty line.
    pub fn new(text: &str) -> Self {
        Self(text.into())
    }

    /// A field with something that we have made.
    pub fn field(mut self, name: &str, value: &str) -> Self {
        self.0 += &format!("{name}: {}\n", value.replace('\n', " "));
        self
    }

    /// A field with the words of someone else. Nothing in them can look like a part of the prompt.
    pub fn said(self, name: &str, words: &str) -> Self {
        let words = one_line(words, 120);
        self.field(name, &words)
    }

    /// What the model is to fill in.
    pub fn open(mut self, name: &str) -> Self {
        self.0 += &format!("{name}:");
        self
    }

    pub fn text(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug)]
pub struct Limits {
    pub tokens: usize,
    pub within: Duration,
    /// In the grammar format of llama.cpp. None: one line of anything.
    pub grammar: Option<String>,
    pub seed: u32,
    /// 0 always takes the likeliest.
    pub temperature: f32,
}

/// Lets go of an answer that nobody waits for any more.
#[derive(Clone, Debug, Default)]
pub struct Stop(Arc<AtomicBool>);

impl Stop {
    pub fn stop(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_stopped(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum ModelError {
    #[error("there is no model")]
    Missing,
    #[error("it took too long")]
    Late,
    #[error("nobody waits for it")]
    Stopped,
    #[error("the model failed")]
    Failed,
}

pub trait Model: Send {
    /// The rest of the line that the prompt leaves open.
    fn complete(&mut self, prompt: &Prompt, limits: &Limits, stop: &Stop) -> Result<String, ModelError>;

    /// How well each of the texts would go on from the prompt: the mean log probability of its tokens, so that a long one is not worse
    /// for that. One for each and in the same order, or none at all. Only for choosing among texts that have passed all checks.
    fn weigh(
        &mut self,
        _prompt: &Prompt,
        _texts: &[&str],
        _within: Duration,
        _stop: &Stop,
    ) -> Result<Vec<f32>, ModelError> {
        Err(ModelError::Missing)
    }
}

/// For a PC without one. Everything works with it, in set phrases.
pub struct NoModel;

impl Model for NoModel {
    fn complete(&mut self, _: &Prompt, _: &Limits, _: &Stop) -> Result<String, ModelError> {
        Err(ModelError::Missing)
    }
}

/// For tests: gives these answers by turns.
pub struct ScriptedModel {
    pub answers: Vec<String>,
    /// Everything that it was asked, to see what gets to a model.
    pub asked: Vec<String>,
}

impl ScriptedModel {
    pub fn new(answers: &[&str]) -> Self {
        Self { answers: answers.iter().map(|answer| (*answer).into()).collect(), asked: vec![] }
    }
}

impl Model for ScriptedModel {
    fn complete(&mut self, prompt: &Prompt, _: &Limits, stop: &Stop) -> Result<String, ModelError> {
        if stop.is_stopped() {
            return Err(ModelError::Stopped);
        }
        let answer = self.answers.get(self.asked.len() % self.answers.len().max(1)).cloned();
        self.asked.push(prompt.text().into());
        answer.ok_or(ModelError::Failed)
    }
}
