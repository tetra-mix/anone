//! Runs a model in this process. The app has its own in `anone-voice`; this one only has to be good enough to compare them.

use anone_mind::model::{Limits, Model, ModelError, Prompt, Stop};
use llama_cpp_2::{
    context::{LlamaContext, params::LlamaContextParams},
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaModel, params::LlamaModelParams},
    sampling::LlamaSampler,
    token::LlamaToken,
};
use std::{num::NonZeroU32, time::Instant};

const MOST_TOKENS: u32 = 2048;

pub struct Llama {
    model: &'static LlamaModel,
    context: LlamaContext<'static>,
    /// What is in the context. The examples at the start are the same every time, and need not be read again.
    read: Vec<LlamaToken>,
}

impl Llama {
    /// Stays in memory until the program ends.
    pub fn open(path: &std::path::Path) -> Self {
        let mut backend = LlamaBackend::init().expect("there is only one");
        backend.void_logs();
        let backend: &'static LlamaBackend = Box::leak(Box::new(backend));
        let model = LlamaModel::load_from_file(backend, path, &LlamaModelParams::default()).expect("it is a model");
        let model: &'static LlamaModel = Box::leak(Box::new(model));
        let threads = std::thread::available_parallelism().map_or(4, |n| n.get() as i32);
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(MOST_TOKENS))
            .with_n_batch(MOST_TOKENS)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);
        let context = model.new_context(backend, params).expect("there is enough memory");
        Self { model, context, read: vec![] }
    }
}

impl Model for Llama {
    fn complete(&mut self, prompt: &Prompt, limits: &Limits, stop: &Stop) -> Result<String, ModelError> {
        let started = Instant::now();

        let tokens = self.model.vocab().tokenize(prompt.text().as_bytes(), true, true);
        if tokens.len() + limits.tokens >= MOST_TOKENS as usize {
            return Err(ModelError::Failed);
        }
        let same = tokens.iter().zip(&self.read).take_while(|(a, b)| a == b).count().min(tokens.len() - 1);
        // Some models cannot forget only the end.
        let same = match self.context.clear_kv_cache_seq(Some(0), Some(same as u32), None) {
            Ok(true) => same,
            _ => {
                self.context.clear_kv_cache();
                0
            }
        };
        self.read.truncate(same);
        let mut batch = LlamaBatch::new(MOST_TOKENS as usize, 1);
        for (i, token) in tokens.iter().enumerate().skip(same) {
            batch.add(*token, i as i32, &[0], i + 1 == tokens.len()).map_err(|_| ModelError::Failed)?;
        }
        self.context.decode(&mut batch).map_err(|_| ModelError::Failed)?;
        self.read = tokens;
        let mut chain = Vec::new();
        if let Some(grammar) = &limits.grammar {
            chain.push(LlamaSampler::grammar(self.model, grammar, "root").map_err(|_| ModelError::Failed)?);
        }
        if limits.temperature > 0.0 {
            chain.push(LlamaSampler::penalties(self.model.n_vocab(), 64, 1.05, 0.0, 0.0));
            chain.push(LlamaSampler::top_p(0.9, 1));
            chain.push(LlamaSampler::temp(limits.temperature));
            chain.push(LlamaSampler::dist(limits.seed));
        } else {
            chain.push(LlamaSampler::greedy());
        }
        let mut sampler = LlamaSampler::chain_simple(chain);
        let mut said = Vec::new();
        for _ in 0..limits.tokens {
            if stop.is_stopped() {
                return Err(ModelError::Stopped);
            }
            if started.elapsed() > limits.within {
                return Err(ModelError::Late);
            }
            let token = sampler.sample(&self.context, -1);
            if self.model.vocab().is_eog(token) {
                break;
            }
            let piece = self.model.vocab().token_to_piece(token, false, None);
            if let Some(end) = piece.iter().position(|byte| *byte == b'\n') {
                said.extend(&piece[..end]);
                break;
            }
            said.extend(piece);
            batch.clear();
            batch.add(token, self.read.len() as i32, &[0], true).map_err(|_| ModelError::Failed)?;
            self.context.decode(&mut batch).map_err(|_| ModelError::Failed)?;
            self.read.push(token);
        }
        String::from_utf8(said).map_err(|_| ModelError::Failed)
    }
}
