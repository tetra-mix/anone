"""Makes `crates/anone-sense/src/topics.bin`: where the examples of `topics.tsv` lie for the model, in the same order.

    cargo build --release -p anone-voice --example read --features anone-voice/llama
    python3 topics.py target/release/examples/read MODEL.gguf

MODEL is the one that `READER` in `anone-voice` names. Each place is as many signed bytes as the model has directions.
"""

import subprocess
import sys
from pathlib import Path

PREFIX = "トピック: "  # as in topics.rs
source = Path(__file__).parents[2] / "anone-sense/src"
examples = [line.split("\t")[1] for line in (source / "topics.tsv").read_text("utf-8").splitlines()]
lines = "".join(f"{PREFIX}{example}\n" for example in examples)
found = subprocess.run(sys.argv[1:3], input=lines, capture_output=True, text=True, check=True).stdout.split()
assert len(found) == len(examples)
(source / "topics.bin").write_bytes(b"".join(map(bytes.fromhex, found)))
print(len(found), "places")
