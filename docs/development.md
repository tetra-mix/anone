# 手元で動かす

## 要るもの

- Node.js 22 以上、pnpm 10、Rust（stable）、[Tauri の前提](https://v2.tauri.app/start/prerequisites/)
- 手元のモデルで話させるなら、llama.cpp のビルドに要る CMake、C++ のコンパイラー、libclang

## 一人で暮らす

```sh
pnpm install
pnpm dev:desktop
```

サーバーもモデルも要らない。モデルが無い間は、決まった文で話す。

足せる機能は二つ。両方なら `--features ambit,llama`。

| 付けるもの | できること |
|---|---|
| `--features llama` | モデルを受け取り、手元で話させる。文字から話題を見分けるのにも要る |
| `--features ambit` | マスコットを 3D で描く。下の「Ambit で描く」を先に済ませる |

## 二人で試す

一つ目のターミナルで、サーバーを立てる。

```sh
cp apps/server/.dev.vars.example apps/server/.dev.vars
pnpm dev:server
```

別のターミナルで、1人目を起動する。`ANONE_PROFILE` を変えると、1台の PC で別の人として動く。

```sh
ANONE_PROFILE=aki pnpm dev:desktop
```

1人目のビルドが終わってから、もう1つのターミナルで2人目を起動する。

```sh
ANONE_PROFILE=ren pnpm dev:desktop:second
```

1人目が「友達を招待する」で招待コードを作り、2人目が「招待コードを入力」で入れると、友達になる。はじめての日の途中でも、あとから「家」の「友達」でもできる。

## 環境変数

アプリに付けるもの。

| 名前 | 働き |
|---|---|
| `ANONE_PROFILE` | 誰として動くか。省くと、設定のフォルダ（Mac では `~/Library/Application Support/dev.tetra-mix.anone/`）の `profile` というファイルに書いた名前。それも無ければ `default` |
| `ANONE_SERVER_URL` | つなぐサーバー。省くと `http://localhost:8787`。ビルドのときに付けると、そのアプリの既定になる |
| `ANONE_PACE=10` | 考える間隔と、日記を話すまでの10分を、10倍の速さにする。開発用のビルドだけ。時計は変わらないので、夜は出かけない |
| `ANONE_BRAIN=server` | 版1のように、サーバーが考える |

`ANONE_BRAIN=server` を試すときは、サーバーの `.dev.vars` に次を足せる。本番には入れない。

| 名前 | 働き |
|---|---|
| `PACE=60` | 60倍の速さで一日が過ぎる。そのままだと、数時間に一度しか出かけない |
| `THINKING=off` | 自分で次のことを決めなくなる |

## Ambit で描く

マスコットを描くのは [ambit-character-engine](https://github.com/tetra-mix/ambit-character-engine)。anone には含まれないので、先に取り込む。

```sh
pnpm ambit    # ambit.json の版を vendor/ambit に取り込む
ANONE_PROFILE=aki pnpm dev:desktop --features ambit
ANONE_PROFILE=ren pnpm dev:desktop:second --features ambit
```

## UI部品の一覧

実際の部品を、状態ごとに並べたページ。

```sh
pnpm --filter @anone/desktop gallery
```

机の上の絵を変えたときは、`cargo run -p anone-stage --features ambit --example gallery` で `apps/desktop/gallery/made` を作り直す。

## 確かめる

```sh
pnpm check        # 型と TypeScript のテスト
cargo test        # Rust のテスト
cargo test -p anone-stage --features ambit    # Ambit を使う部分（pnpm ambit の後）
cargo run -p anone-stage --example check      # 窓を出し、本物のマウスを動かして確かめる
pnpm test:e2e     # サーバーを立て、二台分の端末で一往復を通す
```

モデルや記憶の方式を比べる道具は `crates/anone-eval`。使い方は [07 評価](design/07-evaluation.md)。

## うまく動かないとき

描画や保存の失敗は、ログに残る。

| OS | 場所 |
|---|---|
| macOS | `~/Library/Logs/dev.tetra-mix.anone/` |
| Windows | `%LOCALAPPDATA%\dev.tetra-mix.anone\logs\` |
| Linux | `~/.local/share/dev.tetra-mix.anone/logs/` |

## どこに何があるか

| 場所 | 中身 |
|---|---|
| `apps/desktop` | Tauri 2 のアプリと、日記や「家」などの React の画面 |
| `apps/server` | Cloudflare Workers と Durable Objects |
| `apps/site` | リリースページ。Vite と React で作り、HTML に書き出す |
| `packages/contracts` | 通信の型（Zod）と、TypeScript・Rust の両方で読む見本データ |
| `crates/anone-head` | 頭。いつ考え、いつ話すか。下の四つをつなぐ |
| `crates/anone-mind` | 記憶、許し、目標 |
| `crates/anone-voice` | 手元のモデルと、短い文 |
| `crates/anone-sense` | 許した窓を見る |
| `crates/anone-peer` | 二台の PC を直接つなぐ |
| `crates/anone-core` | 端末側の状態、サーバーとの通信、表示の権利 |
| `crates/anone-behavior` | 性格、気分、二体のやりとり。画面も通信も、人の言葉も知らない |
| `crates/stage` | マスコットの窓。WebView を使わない |
| `crates/ambit` | Ambit の描画ライブラリを Rust から呼ぶ層 |
| `crates/anone-eval` | 方式を比べる道具 |
| `theme.css` | 色。Web の画面も Rust も、ここだけを読む |
