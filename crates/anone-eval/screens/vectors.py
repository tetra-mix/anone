"""Makes `crates/anone-sense/src/words.bin`: what CLIP makes of the words that `clip.rs` holds a picture against.

    python3 vectors.py FOLDER OUT

FOLDER has `onnx/text_model_quantized.onnx` and `tokenizer.json` of https://huggingface.co/Xenova/clip-vit-base-patch32, in the version
that `PICTURES` in `anone-voice` names. It needs `numpy`, `onnxruntime` and `tokenizers<0.23`. The order is that of `MOTIFS` in `clip.rs`:
512 little-endian floats of length one each.
"""

import sys
from pathlib import Path

import numpy as np
import onnxruntime
from tokenizers import Tokenizer

MOTIFS = [
    "a dog", "a cat", "a bird", "a fish", "a horse", "a rabbit", "a bear", "an elephant", "a giraffe", "a person", "a person's face",
    "flowers", "trees in a forest", "a mountain", "the sea", "a starry night sky", "a city with buildings", "a house", "a car", "a train",
    "an airplane", "a ship", "food on a plate", "a guitar", "a piano", "a robot", "a dragon",
]  # fmt: skip
NOTHING = ["an abstract pattern", "a blank white page", "text", "random scribbles", "a user interface"]

folder, out = map(Path, sys.argv[1:])
session = onnxruntime.InferenceSession(folder / "onnx/text_model_quantized.onnx")
tokenizer = Tokenizer.from_file(str(folder / "tokenizer.json"))
tokenizer.no_padding()


def unit(vector):
    return vector / np.linalg.norm(vector)


def one(text):
    ids = tokenizer.encode(text).ids
    ids += [49407] * (77 - len(ids))
    return unit(session.run(["text_embeds"], {"input_ids": np.array([ids], np.int64)})[0][0])


ways = ["{}", "a photo of {}", "a drawing of {}", "a cartoon of {}", "a sketch of {}"]
groups = [[way.format(motif) for way in ways] for motif in MOTIFS] + [NOTHING]
out.write_bytes(np.array([unit(np.mean([one(text) for text in group], 0)) for group in groups], "<f4").tobytes())
print(len(groups), "vectors")
