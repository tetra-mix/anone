# anone（仮称）

自分と暮らす一体のマスコットが、気が向くと友達のデスクトップへ遊びに行き、見聞きしたことを持って帰ってくるアプリです。

いまは友達どうしで試すための版です。返事は決まった文です。マスコットは仮の絵か、Ambit のネイティブ描画で出ます。

- 設計: [docs/design/architecture.md](docs/design/architecture.md)、二体の暮らし方は [RFC 006](docs/design/rfc-006-living.md)
- 描画エンジン: [ambit-character-engine](https://github.com/tetra-mix/ambit-character-engine)（別リポジトリ）

## 構成

| 場所 | 中身 |
|---|---|
| `packages/contracts` | 通信の型（Zod）と、TypeScript・Rust の両方で読む見本データ |
| `apps/server` | Cloudflare Workers と Durable Objects |
| `crates/anone-core` | 端末側の状態、通信、表示の権利。画面に依存しない |
| `crates/anone-behavior` | マスコットの性格、気分、二体のやりとり。画面も通信も、人の言葉も知らない |
| `crates/anone-mind` | v2 の頭。記憶、許し、目標。設計は [docs/design/v2](docs/design/v2/README.md) |
| `crates/ambit` | Ambit の描画ライブラリを Rust から呼ぶ層 |
| `crates/stage` | マスコットの窓。WebView を使わない |
| `apps/desktop` | Tauri 2 のアプリと、会話・家の React の画面 |
| `apps/site` | リリースページ。Vite と React で作り、HTML に書き出す |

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

子の頭（記憶、考えること、ことば）は、アプリの側にあります。`ANONE_BRAIN=server` を付けると、版1のようにサーバーが考えます。

`ANONE_PACE=10` を付けると、考える間隔と、日記を話すまでの10分が、10倍の速さで過ぎます（開発用のビルドだけ）。時計は変わらないので、夜は出かけません。

版1の頭では、マスコットは数時間に一度しか出かけません。すぐ見たいときは、`.dev.vars` に `PACE=60` を足すと、60倍の速さで一日が過ぎます。`THINKING=off` を足すと、マスコットは自分で次のことを決めなくなります。

どちらも、コードなしで始まります。友達になるには、1人目が「友達を招待する」で招待コードを作り、2人目がそれを「招待コードを入力」で入れます。はじめての日の途中でも、あとから「家」の「友達」でもできます。

### UI部品の一覧

実際の部品を、状態ごとに並べたページです。

```sh
pnpm --filter @anone/desktop gallery
```

机の上の絵を変えたときは、`cargo run -p anone-stage --features ambit --example gallery` で `apps/desktop/gallery/made` を作り直します。

### Ambit で描く

ほかに要るもの: [ambit-character-engine](https://github.com/tetra-mix/ambit-character-engine) を読める git の設定。Rust のほかに足す道具はありません。

```sh
pnpm ambit    # ambit.json の版を vendor/ambit に取り込む
ANONE_PROFILE=aki pnpm dev:desktop --features ambit
ANONE_PROFILE=ren pnpm dev:desktop:second --features ambit
```

配布用に固めるときは、モデルも入れます。

```sh
pnpm --filter @anone/desktop tauri build --features ambit --config src-tauri/tauri.ambit.conf.json
```

### うまく動かないとき

描画や保存の失敗は、ログに残ります。場所は macOS が `~/Library/Logs/dev.tetra-mix.anone/`、Windows が `%LOCALAPPDATA%\dev.tetra-mix.anone\logs\`、Linux が `~/.local/share/dev.tetra-mix.anone/logs/` です。

## サーバーを公開する

Cloudflare Workers の `anone`（https://anone.ryouma1128.workers.dev）に出します。`wrangler login` を済ませた PC で実行します。アカウントが複数あるときは、`CLOUDFLARE_ACCOUNT_ID` で選びます。

```sh
pnpm check && pnpm test:e2e
pnpm --filter @anone/server run deploy
pnpm --filter @anone/server exec wrangler secret put SIGNUP_CODE    # 初回だけ。長い乱数にする
```

返事を OpenAI に作らせるときは、`OPENAI_API_KEY` も同じように `secret put` で入れます。入れないと、決まった文を返します。

直接つながらない PC どうしを中継するには、Cloudflare の TURN の鍵を作り（ダッシュボードの Realtime）、`TURN_KEY_ID` と `TURN_KEY_SECRET` を同じように入れます。入れないと、直接つながる相手のところへしか行けません。月 1,000 GB まで無料で、その後は 1 GB あたり 0.05 ドルです。

コードなしの登録は、全体で1日100件までです（`apps/server/src/door.ts` の `MOST_PER_DAY`）。`SIGNUP_CODE` を知っている人は、この数に入らずに登録できます。本番には `PACE` を入れません。

公開先にはみんなのデータがあります。次の二つを守ります。

- 保存の形を変えるときは、前の形のデータを読み替える処理も一緒に出す。
- 通信の型を、前のアプリが読めない形に変えるときは、`PROTOCOL` を TypeScript と Rust の両方で上げる。前のアプリには「アプリを更新してください」と出る。

配るアプリは、つなぐ先を入れて固めます。入れないと `http://localhost:8787` につながります。

```sh
ANONE_SERVER_URL=https://anone.ryouma1128.workers.dev pnpm --filter @anone/desktop tauri build --features ambit --config src-tauri/tauri.ambit.conf.json
```

## リリースページ

https://tetra-mix.github.io/anone/ に、`main` に入ると自動で出ます（`.github/workflows/site.yml`）。

```sh
pnpm --filter @anone/site dev
pnpm --filter @anone/site build    # dist/index.html に中身まで書き出す
```

ダウンロードのボタンは、GitHub Releases の最新の版を指します。リリースには、いつも `anone-mac.dmg` と `anone-windows-setup.exe` の名前で載せます。最初のリリースを出したら、`apps/site/src/release.ts` の `isOut` を `true` にします。それまでは「もうすぐ公開します」と出ます。

## リリースを出す

アプリは、起動の1分後と、そのあと6時間ごとに、GitHub Releases の最新の版を見ます。新しい版があれば「家」とトレイに出し、持ち主が押すと入れ替わります。受け取ったファイルは、署名が `tauri.conf.json` の公開鍵に合うときだけ使います。公開鍵が空の間は、何も見に行きません。

はじめの一度だけ、鍵を作ります。

```sh
pnpm --filter @anone/desktop tauri signer generate -w ~/.tauri/anone.key
```

- `~/.tauri/anone.key` が秘密の鍵です。リポジトリやチャットには置かず、パスワードと一緒に、別の場所にも控えを取ります。なくすと、配ったアプリを二度と更新できません。
- `~/.tauri/anone.key.pub` の中身を、`apps/desktop/src-tauri/tauri.conf.json` の `plugins.updater.pubkey` に書きます。こちらは見られてもかまいません。

出すたびに、次の順で進めます。

1. `tauri.conf.json` と `Cargo.toml` の `version` を上げる。依存が変わっていたら `node scripts/licenses.mjs` でライセンスの一覧を作り直す。
2. Mac と Windows のアプリを、上の「サーバーを公開する」のコマンドで固める。サーバーも変わるときは、サーバーを先に出す。
3. Mac で、載せるファイルをそろえる。アプリの封が壊れていれば、ここで止まる。そのまま配ると、Mac で「壊れている」と出て開けない。

   ```sh
   TAURI_SIGNING_PRIVATE_KEY_PATH=~/.tauri/anone.key TAURI_SIGNING_PRIVATE_KEY_PASSWORD=… \
     node scripts/release.mjs <anone.app のあるフォルダ> <dmg> <setup.exe> "変わったこと"
   ```

4. `target/release-files` の中身をすべて、`v<version>` という名前のリリースに載せる。公開した時点で、みんなのアプリに新しい版が見える。

Mac のアプリは、Apple の確認を受けていません（`signingIdentity` が `-`）。はじめて開く人には警告が出るので、開き方をリリースページに書いてあります。固めたあとで `.app` の中を変えると封が壊れるので、変えません。

## 確認

```sh
pnpm check        # 型と TypeScript のテスト
cargo test        # Rust のテスト
cargo test -p anone-stage --features ambit    # Ambit を使う部分（pnpm ambit の後）
cargo run -p anone-stage --example check    # 窓を出し、本物のマウスを動かして確かめる
pnpm test:e2e     # サーバーを立て、二台分の端末で一往復を通す
```
