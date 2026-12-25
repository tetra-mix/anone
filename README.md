# anone（仮称）

自分と暮らす一体のマスコットが、友達のデスクトップへ遊びに行き、友達が選んだピンをつけて帰ってくるアプリです。

いまは最初の一往復（招待 → 訪問 → ピン → 帰宅）を試すための版です。返事は決まった文です。マスコットは仮の絵か、Ambit のネイティブ描画（macOS と Linux）で出ます。

- 設計: [docs/design/architecture.md](docs/design/architecture.md)
- 描画エンジン: [ambit-character-engine](https://github.com/tetra-mix/ambit-character-engine)（別リポジトリ）

## 構成

| 場所 | 中身 |
|---|---|
| `packages/contracts` | 通信の型（Zod）と、TypeScript・Rust の両方で読む見本データ |
| `apps/server` | Cloudflare Workers と Durable Objects |
| `crates/anone-core` | 端末側の状態、通信、表示の権利。画面に依存しない |
| `crates/ambit` | Ambit の描画ライブラリを Rust から呼ぶ層 |
| `apps/desktop` | Tauri 2 のアプリと React の画面 |

## 手元で動かす

必要なもの: Node.js 22 以上、pnpm 10、Rust（stable）、[Tauri の前提](https://v2.tauri.app/start/prerequisites/)

```sh
pnpm install
cp apps/server/.dev.vars.example apps/server/.dev.vars
pnpm dev:server
```

別のターミナルで、二人分を起動します。`ANONE_PROFILE` を変えると、1台の PC で別の人として動きます。

```sh
ANONE_PROFILE=aki pnpm dev:desktop
```

1人目のビルドが終わってから、もう1つのターミナルで2人目を起動します。

```sh
ANONE_PROFILE=ren pnpm dev:desktop:second
```

1人目は `.dev.vars` の `SIGNUP_CODE` で始めます。2人目は、1人目が「家」で作った招待コードで始めます。

### Ambit で描く（macOS、Linux）

ほかに要るもの: CMake 3.24 以上と、[ambit-character-engine](https://github.com/tetra-mix/ambit-character-engine) を読める git の設定。macOS では Xcode Command Line Tools、Linux では `libgl-dev` と `libegl-dev` も。

```sh
pnpm ambit    # ambit.json の版を vendor/ambit に取り込む
ANONE_PROFILE=aki pnpm dev:desktop --features native
ANONE_PROFILE=ren pnpm dev:desktop:second --features native
```

配布用に固めるときは、モデルも入れます。

```sh
pnpm --filter @anone/desktop tauri build --features native --config src-tauri/tauri.native.conf.json
```

## 確認

```sh
pnpm check        # 型と TypeScript のテスト
cargo test        # Rust のテスト
cargo test -p anone-desktop --features native    # Ambit を使う部分（pnpm ambit の後）
pnpm test:e2e     # サーバーを立て、二台分の端末で一往復を通す
```
