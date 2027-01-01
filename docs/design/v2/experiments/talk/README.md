# 返事の中身もモデルに書かせる実験（2027-01-01）

アプリには入れていない。結果の一覧は build.py が作る。

- `cases.json`: 調整に使った話しかけ。`hold.json`: 使っていない話しかけ。
- 今の版: `cargo run --release -p anone-head --features llama --example talks -- cases.json model.gguf ruri.gguf`
- `v3.py cases.json sara1b sara3b`: 案1と案2。llama.cpp の `llama-server`（b12199）と sentencepiece を使う。モデルの場所は `free.py`。
- `abl.py`: sarashina の言葉の区切りを正しくしただけでは、英語の混ざりは減らなかった（1B: 24→22、3B: 6→5、44文）。効いたのは、文字を日本語に限ること。
