//! The model that finds what a text means. It reads all of it at once, and writes nothing.

use crate::{pieces::Pieces, serve::Engine, wire::Ask};
use anone_mind::{Meaning, model::ModelError};
use llama_cpp_2::{
    context::{
        LlamaContext,
        params::{LlamaContextParams, LlamaPoolingType},
    },
    llama_backend::LlamaBackend,
    llama_batch::LlamaBatch,
    model::{LlamaModel, params::LlamaModelParams},
    token::LlamaToken,
};
use std::{num::NonZeroU32, path::Path, thread::available_parallelism};

/// More than any line in a diary. What is longer counts up to here.
const MOST: usize = 512;

pub struct Reader {
    pieces: Pieces,
    /// What a text begins and ends with.
    ends: [LlamaToken; 2],
    context: LlamaContext<'static>,
}

impl Reader {
    pub fn open(file: &Path) -> Option<Self> {
        let mut backend = LlamaBackend::init().ok()?;
        backend.void_logs();
        let backend: &'static LlamaBackend = Box::leak(Box::new(backend));
        let params = LlamaModelParams::default().with_n_gpu_layers(0).with_use_mmap(false);
        // It is never given back: the process ends before.
        let model: &'static LlamaModel = Box::leak(Box::new(LlamaModel::load_from_file(backend, file, &params).ok()?));
        let threads = available_parallelism().map_or(2, |all| (all.get() / 2).clamp(1, 4)) as i32;
        let params = LlamaContextParams::default()
            .with_n_ctx(NonZeroU32::new(MOST as u32))
            .with_n_batch(MOST as u32)
            .with_n_ubatch(MOST as u32)
            .with_embeddings(true)
            .with_pooling_type(LlamaPoolingType::Mean)
            .with_offload_kqv(false)
            .with_op_offload(false)
            .with_n_threads(threads)
            .with_n_threads_batch(threads);
        let context = model.new_context(backend, params).ok()?;
        let vocab = model.vocab();
        let text = |id| vocab.text(id)?.to_str().ok();
        // What looks like a mark of the model in a text is only text.
        let all = vocab.tokens().filter(|id| !vocab.is_control(*id));
        let pieces = Pieces::new(all.filter_map(|id| Some((id.0, text(id)?, vocab.score(id)))));
        Some(Self { pieces, ends: [vocab.bos(), vocab.eos()], context })
    }
}

impl Engine for Reader {
    fn complete(&mut self, ask: &Ask, go_on: &dyn Fn() -> Result<(), ModelError>) -> Result<String, ModelError> {
        go_on()?;
        let pieces = self.pieces.cut(&ask.prompt).into_iter().take(MOST - 2).map(LlamaToken);
        let tokens: Vec<LlamaToken> = [self.ends[0]].into_iter().chain(pieces).chain([self.ends[1]]).collect();
        let mut batch = LlamaBatch::new(tokens.len(), 1);
        batch.add_sequence(&tokens, 0, true).map_err(|_| ModelError::Failed)?;
        self.context.clear_kv_cache();
        self.context.encode(&mut batch).map_err(|_| ModelError::Failed)?;
        let place = self.context.embeddings_seq_ith(0).map_err(|_| ModelError::Failed)?;
        Meaning::new(place).map(|meaning| meaning.line()).ok_or(ModelError::Failed)
    }
}
