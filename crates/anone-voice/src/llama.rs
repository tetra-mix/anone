//! llama.cpp, on the processor only: the graphics card is there for drawing.

use crate::{serve::Engine, wire::Ask};
use anone_mind::model::ModelError;
use llama_cpp_2::{
    context::{LlamaContext, params::LlamaContextParams},
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaModel, params::LlamaModelParams},
    sampling::LlamaSampler,
    token::{LlamaToken, data::LlamaTokenData, data_array::LlamaTokenDataArray},
};
use std::{num::NonZeroU32, path::Path, thread::available_parallelism};

const CONTEXT: u32 = 2_048;
/// So many at once, and then it looks whether anyone still waits.
const BATCH: usize = 128;

/// What was asked last, without its last token.
const ASKED: i32 = 0;
/// The answer goes here, so that the same can be asked again without reading it all once more.
const ANSWER: i32 = 1;
/// From here on are the examples that it has read. There are only a few different ones, and they are longer than all the rest.
const STEMS: i32 = 2;
const MOST_STEMS: usize = 4;

struct Stem {
    tokens: Vec<LlamaToken>,
    sequence: i32,
}

type GoOn<'a> = &'a dyn Fn() -> Result<(), ModelError>;

pub struct Llama {
    /// It is never given back: the process ends before.
    model: &'static LlamaModel,
    context: LlamaContext<'static>,
    asked: Vec<LlamaToken>,
    /// The one that was used last is at the end.
    stems: Vec<Stem>,
}

impl Llama {
    pub fn open(file: &Path) -> Option<Self> {
        let mut backend = LlamaBackend::init().ok()?;
        backend.void_logs();
        let backend: &'static LlamaBackend = Box::leak(Box::new(backend));
        // It puts the weights in another order to be faster. With the file mapped, both of them would stay in memory.
        let params = LlamaModelParams::default().with_n_gpu_layers(0).with_use_mmap(false);
        let model: &'static LlamaModel = Box::leak(Box::new(LlamaModel::load_from_file(backend, file, &params).ok()?));
        // The rest is for the mascots, and for whatever the person is doing.
        let threads = available_parallelism().map_or(2, |all| (all.get() / 2).clamp(1, 4)) as i32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(CONTEXT))
            .with_n_batch(BATCH as u32)
            .with_n_ubatch(BATCH as u32)
            .with_n_seq_max(STEMS as u32 + MOST_STEMS as u32)
            .with_kv_unified(true)
            .with_offload_kqv(false)
            .with_op_offload(false)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);
        let context = model.new_context(backend, params).ok()?;
        Some(Self { model, context, asked: vec![], stems: vec![] })
    }

    fn forget(&mut self) {
        self.context.clear_kv_cache();
        self.asked.clear();
        self.stems.clear();
    }

    /// All of it. Some models cannot go back in what they have read, but to let go of it works with any.
    fn drop_all(&mut self, sequence: i32) -> Result<(), ModelError> {
        self.context.kv_cache_seq_rm(sequence, None, None).map_err(|_| ModelError::Failed)
    }

    fn copy(&mut self, from: i32, to: i32) -> Result<(), ModelError> {
        self.drop_all(to)?;
        self.context.kv_cache_seq_cp(from, to, None, None).map_err(|_| ModelError::Failed)
    }

    /// Reads `tokens` from `at` on, so that `ASKED` has all of them.
    fn read(&mut self, tokens: &[LlamaToken], at: usize, go_on: GoOn) -> Result<(), ModelError> {
        for (i, part) in tokens[at..].chunks(BATCH).enumerate() {
            go_on()?;
            self.decode(part, at + i * BATCH, ASKED)?;
        }
        Ok(())
    }

    /// Gets `tokens` into `ASKED`. The first `stem` of them are likely to come again.
    fn prepare(&mut self, tokens: &[LlamaToken], stem: usize, room: usize, go_on: GoOn) -> Result<(), ModelError> {
        if self.asked == tokens {
            return Ok(());
        }
        self.asked.clear();
        self.drop_all(ANSWER)?;
        self.drop_all(ASKED)?;
        if let Some(at) = self.stems.iter().position(|known| known.tokens == tokens[..stem]) {
            let known = self.stems.remove(at);
            self.copy(known.sequence, ASKED)?;
            self.stems.push(known);
        } else if stem > 0 {
            let used = |stems: &[Stem]| stems.iter().map(|stem| stem.tokens.len()).sum::<usize>();
            while self.stems.len() >= MOST_STEMS
                || (!self.stems.is_empty() && used(&self.stems) + tokens.len() + room > CONTEXT as usize)
            {
                let oldest = self.stems.remove(0);
                self.drop_all(oldest.sequence)?;
            }
            self.read(&tokens[..stem], 0, go_on)?;
            let is_free = |sequence: &i32| self.stems.iter().all(|stem| stem.sequence != *sequence);
            let sequence = (STEMS..).find(is_free).expect("there is room for one more");
            self.copy(ASKED, sequence)?;
            self.stems.push(Stem { tokens: tokens[..stem].to_vec(), sequence });
        }
        self.read(tokens, stem, go_on)?;
        self.asked = tokens.to_vec();
        Ok(())
    }

    fn decode(&mut self, tokens: &[LlamaToken], at: usize, sequence: i32) -> Result<(), ModelError> {
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        for (i, token) in tokens.iter().enumerate() {
            let is_last = i + 1 == tokens.len();
            batch.add(*token, (at + i) as i32, &[sequence], is_last).map_err(|_| ModelError::Failed)?;
        }
        self.context.decode(&mut batch).map_err(|_| ModelError::Failed)
    }

    /// The next token. To hold all of them against the grammar takes longer than the model itself, so first it only looks whether
    /// the one it would take anyway is fine.
    fn pick(&self, chance: &mut LlamaSampler, grammar: Option<&mut LlamaSampler>) -> Result<LlamaToken, ModelError> {
        let take = |mut all: LlamaTokenDataArray, chance: &mut LlamaSampler| {
            all.apply_sampler(chance);
            all.selected_token().ok_or(ModelError::Failed)
        };
        let token = take(self.context.token_data_array_ith(-1), chance)?;
        let Some(grammar) = grammar else { return Ok(token) };
        let mut one = LlamaTokenDataArray::new(vec![LlamaTokenData::new(token, 0.0, 0.0)], false);
        one.apply_sampler(grammar);
        let token = if one.data[0].logit().is_finite() {
            token
        } else {
            let mut all = self.context.token_data_array_ith(-1);
            all.apply_sampler(grammar);
            all.data.retain(|token| token.logit().is_finite());
            if all.data.is_empty() {
                return Err(ModelError::Failed);
            }
            take(all, chance)?
        };
        grammar.accept(token);
        Ok(token)
    }

    fn write(&mut self, ask: &Ask, go_on: GoOn) -> Result<String, ModelError> {
        let vocab = self.model.vocab();
        // The examples end with the last empty line. What looks like a mark of the model in there is only text.
        let (stem, rest) = ask.prompt.split_at(ask.prompt.rfind("\n\n").map_or(0, |at| at + 2));
        let mut tokens = if stem.is_empty() { vec![] } else { vocab.tokenize(stem.as_bytes(), true, false) };
        let stem = tokens.len();
        tokens.extend(vocab.tokenize(rest.as_bytes(), stem == 0, false));
        let last = tokens.pop().ok_or(ModelError::Failed)?;
        if tokens.len() < stem || tokens.len() + 1 + ask.tokens > CONTEXT as usize {
            return Err(ModelError::Failed);
        }
        let mut grammar = match &ask.grammar {
            Some(rules) => Some(LlamaSampler::grammar(self.model, rules, "root").map_err(|_| ModelError::Failed)?),
            None => None,
        };
        let mut chance = if ask.temperature > 0.0 {
            LlamaSampler::chain(
                [
                    LlamaSampler::top_k(40),
                    LlamaSampler::top_p(0.9, 1),
                    LlamaSampler::temp(ask.temperature),
                    LlamaSampler::dist(ask.seed),
                ],
                true,
            )
        } else {
            LlamaSampler::greedy()
        };
        self.prepare(&tokens, stem, 1 + ask.tokens, go_on)?;
        self.copy(ASKED, ANSWER)?;

        let mut text = Vec::new();
        let mut next = last;
        for at in tokens.len()..tokens.len() + ask.tokens {
            go_on()?;
            self.decode(&[next], at, ANSWER)?;
            next = self.pick(&mut chance, grammar.as_mut())?;
            if vocab.is_eog(next) {
                break;
            }
            text.extend(vocab.token_to_piece(next, false, None));
            if text.contains(&b'\n') {
                break;
            }
        }
        let text = String::from_utf8_lossy(&text);
        Ok(text.lines().next().unwrap_or_default().trim().into())
    }
}

impl Engine for Llama {
    fn complete(&mut self, ask: &Ask, go_on: GoOn) -> Result<String, ModelError> {
        let text = self.write(ask, go_on);
        if text == Err(ModelError::Failed) {
            self.forget();
        }
        text
    }
}
