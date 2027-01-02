//! llama.cpp, on the graphics chip of a Mac with Apple silicon, and on the processor anywhere else: there the graphics card is for
//! drawing.

use crate::{pieces::Pieces, serve::Engine, wire::Ask};
use anone_mind::model::ModelError;
use llama_cpp_2::{
    LlamaBackendDeviceType,
    context::{LlamaContext, params::LlamaContextParams},
    list_llama_ggml_backend_devices,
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
/// More than any model has.
const ALL_LAYERS: u32 = 999;

/// What was asked last, without its last token.
const ASKED: i32 = 0;
/// The answer goes here, so that the same can be asked again without reading it all once more.
const ANSWER: i32 = 1;
/// From here on are the examples that it has read. There are only a few different ones, and they are longer than all the rest.
const STEMS: i32 = 2;
const MOST_STEMS: usize = 4;

/// And from here on what it compares.
const WEIGHED: i32 = STEMS + MOST_STEMS as i32;
const MOST_WEIGHED: usize = 8;

struct Stem {
    tokens: Vec<LlamaToken>,
    sequence: i32,
}

/// Lets go of the examples that were not used for the longest time, until there is room for one more with `needs` tokens. Gives the
/// sequences that are free then.
fn makes_room(stems: &mut Vec<Stem>, needs: usize) -> Vec<i32> {
    let mut free = vec![];
    let used = |stems: &[Stem]| stems.iter().map(|stem| stem.tokens.len()).sum::<usize>();
    while !stems.is_empty() && (stems.len() >= MOST_STEMS || used(stems) + needs > CONTEXT as usize) {
        free.push(stems.remove(0).sequence);
    }
    free
}

type GoOn<'a> = &'a dyn Fn() -> Result<(), ModelError>;

pub struct Llama {
    /// It is never given back: the process ends before.
    model: &'static LlamaModel,
    context: LlamaContext<'static>,
    /// For a model that was taught with other pieces than llama.cpp cuts.
    pieces: Option<Pieces>,
    asked: Vec<LlamaToken>,
    /// The one that was used last is at the end.
    stems: Vec<Stem>,
}

/// Sarashina has the same kind of pieces as Ruri, and llama.cpp takes them for those of another kind: "こんにちは", which is one piece,
/// gets to it as three that it has never seen together. The file does not tell, so it goes by the name.
fn pieces(model: &LlamaModel) -> Option<Pieces> {
    if !model.meta_val_str("general.name").ok()?.to_lowercase().starts_with("sarashina") {
        return None;
    }
    let vocab = model.vocab();
    let all = vocab.tokens().filter(|id| !vocab.is_control(*id));
    Some(Pieces::new(all.filter_map(|id| Some((id.0, vocab.text(id)?.to_str().ok()?, vocab.score(id))))))
}

/// Whether there is a graphics chip that works in the same memory as the processor, so that it can take the weights right from the
/// file. A virtual Mac may have none.
fn has_shared_graphics() -> bool {
    cfg!(all(target_os = "macos", target_arch = "aarch64"))
        && list_llama_ggml_backend_devices()
            .iter()
            .any(|one| matches!(one.device_type, LlamaBackendDeviceType::Gpu | LlamaBackendDeviceType::IntegratedGpu))
}

fn start(
    backend: &'static LlamaBackend,
    file: &Path,
    on_graphics: bool,
) -> Option<(&'static LlamaModel, LlamaContext<'static>)> {
    // The processor wants the weights in another order to be faster. With the file mapped, both of them would stay in memory. The
    // graphics chip takes them as they are in the file, and then the system can drop them and read them again, without any swap.
    let params = LlamaModelParams::default()
        .with_n_gpu_layers(if on_graphics { ALL_LAYERS } else { 0 })
        .with_use_mmap(on_graphics);
    let model: &'static LlamaModel = Box::leak(Box::new(LlamaModel::load_from_file(backend, file, &params).ok()?));
    // The rest is for the mascots, and for whatever the person is doing.
    let threads = available_parallelism().map_or(2, |all| (all.get() / 2).clamp(1, 4)) as i32;
    let params = LlamaContextParams::default()
        .with_n_ctx(NonZeroU32::new(CONTEXT))
        .with_n_batch(BATCH as u32)
        .with_n_ubatch(BATCH as u32)
        .with_n_seq_max(WEIGHED as u32 + MOST_WEIGHED as u32)
        .with_kv_unified(true)
        .with_offload_kqv(on_graphics)
        .with_op_offload(on_graphics)
        .with_n_threads(threads)
        .with_n_threads_batch(threads);
    Some((model, model.new_context(backend, params).ok()?))
}

impl Llama {
    pub fn open(file: &Path) -> Option<Self> {
        let mut backend = LlamaBackend::init().ok()?;
        backend.void_logs();
        let backend: &'static LlamaBackend = Box::leak(Box::new(backend));
        let on_graphics = || has_shared_graphics().then(|| start(backend, file, true)).flatten();
        let (model, context) = on_graphics().or_else(|| start(backend, file, false))?;
        let pieces = pieces(model);
        Some(Self { model, context, pieces, asked: vec![], stems: vec![] })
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
        self.drop_all(ANSWER)?;
        // All of them share the same room. What is read already of these examples counts only once, with `tokens`.
        let known = self.stems.iter().position(|known| known.tokens == tokens[..stem]);
        let known = known.map(|at| self.stems.remove(at));
        for sequence in makes_room(&mut self.stems, tokens.len() + room) {
            self.drop_all(sequence)?;
        }
        let is_there = self.asked == tokens;
        if !is_there {
            self.asked.clear();
            self.drop_all(ASKED)?;
        }
        if let Some(known) = known {
            if !is_there {
                self.copy(known.sequence, ASKED)?;
            }
            self.stems.push(known);
        } else if !is_there && stem > 0 {
            self.read(&tokens[..stem], 0, go_on)?;
            let is_free = |sequence: &i32| self.stems.iter().all(|stem| stem.sequence != *sequence);
            let sequence = (STEMS..).find(is_free).expect("there is room for one more");
            self.copy(ASKED, sequence)?;
            self.stems.push(Stem { tokens: tokens[..stem].to_vec(), sequence });
        }
        if !is_there {
            self.read(tokens, stem, go_on)?;
            self.asked = tokens.to_vec();
        }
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

    /// What looks like a mark of the model in there is only text.
    fn cut(&self, text: &str, is_first: bool) -> Vec<LlamaToken> {
        let vocab = self.model.vocab();
        match &self.pieces {
            Some(pieces) => {
                let begins = is_first.then(|| vocab.bos());
                begins.into_iter().chain(pieces.cut(text).into_iter().map(LlamaToken)).collect()
            }
            None => vocab.tokenize(text.as_bytes(), is_first, false),
        }
    }

    /// The prompt, and how much of it are the examples, which end with the last empty line.
    fn cut_prompt(&self, prompt: &str) -> (Vec<LlamaToken>, usize) {
        let (stem, rest) = prompt.split_at(prompt.rfind("\n\n").map_or(0, |at| at + 2));
        let mut tokens = if stem.is_empty() { vec![] } else { self.cut(stem, true) };
        let stem = tokens.len();
        tokens.extend(self.cut(rest, stem == 0));
        (tokens, stem)
    }

    fn weigh(&mut self, ask: &Ask, go_on: GoOn) -> Result<String, ModelError> {
        let (mut tokens, stem) = self.cut_prompt(&ask.prompt);
        let last = tokens.pop().ok_or(ModelError::Failed)?;
        let texts: Vec<Vec<LlamaToken>> =
            ask.weighs.iter().map(|text| self.cut(&format!(" {text}\n"), false)).collect();
        let longest = texts.iter().map(Vec::len).max().unwrap_or_default();
        // As much as it reads at once, below.
        let room = texts.iter().map(Vec::len).sum::<usize>().min(BATCH);
        if tokens.len() < stem || longest >= BATCH || tokens.len() + room > CONTEXT as usize {
            return Err(ModelError::Failed);
        }
        self.prepare(&tokens, stem, room, go_on)?;
        let mut weights = Vec::with_capacity(texts.len());
        // As many together as it reads at once, each in a sequence of its own. One by one takes several times as long.
        let mut rest = &texts[..];
        while !rest.is_empty() {
            go_on()?;
            let mut size = 0;
            let fits = |text: &&Vec<LlamaToken>| {
                size += text.len();
                size <= BATCH
            };
            let (part, others) = rest.split_at(rest.iter().take(MOST_WEIGHED).take_while(fits).count());
            let mut batch = LlamaBatch::new(BATCH, 1);
            for (sequence, text) in (WEIGHED..).zip(part) {
                self.copy(ASKED, sequence)?;
                for (i, token) in [last].iter().chain(text).take(text.len()).enumerate() {
                    batch.add(*token, (tokens.len() + i) as i32, &[sequence], true).map_err(|_| ModelError::Failed)?;
                }
            }
            self.context.decode(&mut batch).map_err(|_| ModelError::Failed)?;
            let mut at = 0;
            for (sequence, text) in (WEIGHED..).zip(part) {
                let sum: f32 = text.iter().zip(at..).map(|(token, at)| self.chance(at, *token)).sum();
                weights.push(sum / text.len() as f32);
                at += text.len() as i32;
                self.drop_all(sequence)?;
            }
            rest = others;
        }
        serde_json::to_string(&weights).map_err(|_| ModelError::Failed)
    }

    /// The log probability of `token` after the one at `i` of what was read last.
    fn chance(&self, i: i32, token: LlamaToken) -> f32 {
        let all = self.context.get_logits_ith(i);
        let most = all.iter().copied().fold(f32::NEG_INFINITY, f32::max);
        let sum: f32 = all.iter().map(|one| (one - most).exp()).sum();
        all[token.0 as usize] - most - sum.ln()
    }

    fn write(&mut self, ask: &Ask, go_on: GoOn) -> Result<String, ModelError> {
        let vocab = self.model.vocab();
        let (mut tokens, stem) = self.cut_prompt(&ask.prompt);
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
        let text = if ask.weighs.is_empty() { self.write(ask, go_on) } else { self.weigh(ask, go_on) };
        if text == Err(ModelError::Failed) {
            self.forget();
        }
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stem(sequence: i32, tokens: usize) -> Stem {
        Stem { tokens: vec![LlamaToken(0); tokens], sequence }
    }

    #[test]
    fn the_longest_talk_still_finds_room() {
        let all = || vec![stem(2, 600), stem(3, 500), stem(4, 600)];
        assert!(makes_room(&mut all(), 340).is_empty());
        let mut stems = all();
        assert_eq!(makes_room(&mut stems, 900), [2]);
        assert_eq!(stems.len(), 2);
        assert_eq!(makes_room(&mut all(), CONTEXT as usize), [2, 3, 4]);
        let mut many = vec![stem(2, 1), stem(3, 1), stem(4, 1), stem(5, 1)];
        assert_eq!(makes_room(&mut many, 1), [2], "each needs a sequence of its own");
    }
}
