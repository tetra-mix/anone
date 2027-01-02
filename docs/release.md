# リリースを出す

アプリは、起動の1分後と、そのあと6時間ごとに、GitHub Releases の最新の版を見る。新しい版があれば、その子のそばの小さな窓、右クリックのメニュー、「家」と設定、トレイに出し、持ち主が押すと入れ替わる。小さな窓は、その子が見えていて、邪魔をしてよいときだけ出て、答えるまで残る。「あとで」を押すと、次にアプリを開くまで、その版のことは小さな窓には出さない。受け取ったファイルは、署名が `tauri.conf.json` の公開鍵に合うときだけ使う。

## 出すたびに

1. 次を一つの PR にして、`main` に入れる。
   - `tauri.conf.json` と `Cargo.toml` の `version` を上げる。
   - `docs/releases/<version>.md` に、変わったことを書く。一行目は、アプリが受け取る `latest.json` にも入る。ダウンロードの表などは `docs/releases/always.md` にあり、いつも後ろに付く。
   - 依存が変わっていたら `node scripts/licenses.mjs` でライセンスの一覧を作り直す。原文の無いものがあれば止まるので、`scripts/licenses` に足す。
2. サーバーも変わるときは、[先に出す](server.md)。
3. `main` の自動テストが通ったら、GitHub の [Actions の Release](https://github.com/tetra-mix/anone/actions/workflows/release.yml) で「Run workflow」を押す。

あとは `.github/workflows/release.yml` が、Mac、Windows、Linux のアプリを固め、起動するかを見て、署名し、`v<version>` という名前のリリースに載せて公開する。どれか一つでも失敗したら、公開しない。公開した時点で、みんなのアプリに新しい版が見える。リリースの説明は、アプリの「リリースノートを開く」から読まれる。「公開する」を外して押すと、署名したところで止まり、ファイルは実行の記録（`release-files`）に残る。起動したときの画面も、`screen-` で始まる名前で残る。

Mac のアプリは、Apple の確認を受けていない（`signingIdentity` が `-`）。はじめて開く人には警告が出るので、開き方をリリースページに書いてある。固めたあとで `.app` の中を変えると封が壊れるので、変えない。

## はじめの一度だけ

更新用の鍵を GitHub に登録する。リポジトリの Settings → Environments で `release` を作る。

1. 「Deployment branches and tags」を「Selected branches and tags」にして、`main` だけを足す。ほかの枝からは、鍵を使えなくなる。
2. 「Environment secrets」に、次の二つを足す。

| 名前 | 中身 |
|---|---|
| `TAURI_SIGNING_PRIVATE_KEY` | `~/.tauri/anone.key` の中身。Mac なら `pbcopy < ~/.tauri/anone.key` で写せる |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | その鍵のパスワード |

## 手で固める

同じものを手元でも作れる。どれも `pnpm install` と `pnpm ambit` を先に済ませておく。

| | 動かす所 | 命令 | できる所 |
|---|---|---|---|
| Mac | Apple シリコンの Mac | `scripts/mac/build.sh` | `target/mac` |
| Windows | x86_64 の Linux（mingw-w64） | `scripts/windows/build.sh` | `target/windows` |
| Linux | Docker のある x86_64 の Linux | `scripts/linux/build.sh` | `target/linux` |

- つなぐ先は `ANONE_SERVER_URL` で変えられる。省くと、公開しているサーバーになる。
- モデルを動かす `llama` と、3D で描く `ambit` は、どれにも入る。3D モデルは、アプリが読むファイルだけを `scripts/models.mjs` が `vendor/models` に集めて入れる。作り方のコードや、アプリに出てこないキャラクターは入れない。

署名して、載せるファイルをそろえるのは Mac で行う。アプリの封が壊れていれば、ここで止まる。できた `target/release-files` の中身をすべて、リリースに載せる。

```sh
TAURI_SIGNING_PRIVATE_KEY_PATH=~/.tauri/anone.key TAURI_SIGNING_PRIVATE_KEY_PASSWORD=… \
  node scripts/release.mjs <anone.app のあるフォルダ> <dmg> <setup.exe> <AppImage> <deb> "変わったこと"
```

## Linux のアプリ

- 固めた所より古い Linux では動かないので、Ubuntu 24.04 の中で固める。22.04 の WebKit（2.50.4）は、ときどき落ちるので使わない。
- Linux 版はベータ。リリースページにも、そう書いてある。
- 更新は種類ごとに分かれる。AppImage で入れた人には AppImage、deb で入れた人には deb が届く。deb の更新では、パスワードを聞かれる。

## 更新用の鍵

鍵はもう作ってあり、公開鍵は `apps/desktop/src-tauri/tauri.conf.json` の `plugins.updater.pubkey` に入っている。秘密の鍵は、リポジトリやチャットには置かない。GitHub に登録した後も読み出せないので、パスワードと一緒に、別の場所にも控えを取る。**なくすと、配ったアプリを二度と更新できない。**

一から作るときは次のとおり。配った後に替えると、それまでのアプリは更新を受け取れなくなる。

```sh
pnpm --filter @anone/desktop tauri signer generate -w ~/.tauri/anone.key
```

## リリースページ

https://tetra-mix.github.io/anone/ に、`main` に入ると自動で出る（`.github/workflows/site.yml`）。

```sh
pnpm --filter @anone/site dev
pnpm --filter @anone/site build    # dist/index.html に中身まで書き出す
```

ダウンロードのボタンは、GitHub Releases の最新の版を指す。リリースには、いつも `anone-mac.dmg`、`anone-windows-setup.exe`、`anone-linux.AppImage`、`anone-linux.deb` の名前で載せる。`apps/site/src/release.ts` の `isOut` を `false` にすると、ボタンの代わりに「もうすぐ公開します」と出る。
