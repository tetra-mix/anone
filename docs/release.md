# リリースを出す

アプリは、起動の1分後と、そのあと6時間ごとに、GitHub Releases の最新の版を見る。新しい版があれば、その子のそばの小さな窓、右クリックのメニュー、「家」と設定、トレイに出し、持ち主が押すと入れ替わる。小さな窓は、その子が見えていて、邪魔をしてよいときだけ出て、答えるまで残る。「あとで」を押すと、次にアプリを開くまで、その版のことは小さな窓には出さない。受け取ったファイルは、署名が `tauri.conf.json` の公開鍵に合うときだけ使う。

## 出すたびに

1. `tauri.conf.json` と `Cargo.toml` の `version` を上げる。依存が変わっていたら `node scripts/licenses.mjs` でライセンスの一覧を作り直す。原文の無いものがあれば止まるので、`scripts/licenses` に足す。
2. サーバーも変わるときは、[先に出す](server.md)。
3. Mac、Windows、Linux のアプリを、それぞれ固める。`pnpm ambit` を先に済ませておく。Linux は[下の方法](#linux-のアプリを固める)で固める。

   ```sh
   ANONE_SERVER_URL=https://anone.ryouma1128.workers.dev pnpm --filter @anone/desktop tauri build \
     --features ambit,llama --config src-tauri/tauri.ambit.conf.json
   ```

   - `ANONE_SERVER_URL` が無いと、`http://localhost:8787` につながるアプリになる。
   - `llama` が無いと、モデルを受け取れず、決まった文でしか話せない。
   - 3D モデルは、アプリが読むファイルだけを `scripts/models.mjs` が `vendor/models` に集めて入れる。作り方のコードや、アプリに出てこないキャラクターは入れない。

4. Mac で、載せるファイルをそろえる。アプリの封が壊れていれば、ここで止まる。そのまま配ると、Mac で「壊れている」と出て開けない。

   ```sh
   TAURI_SIGNING_PRIVATE_KEY_PATH=~/.tauri/anone.key TAURI_SIGNING_PRIVATE_KEY_PASSWORD=… \
     node scripts/release.mjs <anone.app のあるフォルダ> <dmg> <setup.exe> <AppImage> <deb> "変わったこと"
   ```

5. `target/release-files` の中身をすべて、`v<version>` という名前のリリースに載せる。リリースの説明は、アプリの「リリースノートを開く」から読まれる。公開した時点で、みんなのアプリに新しい版が見える。

Mac のアプリは、Apple の確認を受けていない（`signingIdentity` が `-`）。はじめて開く人には警告が出るので、開き方をリリースページに書いてある。固めたあとで `.app` の中を変えると封が壊れるので、変えない。

## Linux のアプリを固める

Docker のある x86_64 の Linux で、次を実行する。`target/linux` に deb と AppImage ができる。

```sh
pnpm ambit
scripts/linux/build.sh
```

- 固めた所より古い Linux では動かないので、Ubuntu 24.04 の中で固める。22.04 の WebKit（2.50.4）は、ときどき落ちるので使わない。
- Linux 版はベータ。リリースページにも、そう書いてある。
- 更新は種類ごとに分かれる。AppImage で入れた人には AppImage、deb で入れた人には deb が届く。deb の更新では、パスワードを聞かれる。

## 更新用の鍵

鍵はもう作ってあり、公開鍵は `apps/desktop/src-tauri/tauri.conf.json` の `plugins.updater.pubkey` に入っている。秘密の鍵は、リポジトリやチャットには置かず、パスワードと一緒に、別の場所にも控えを取る。**なくすと、配ったアプリを二度と更新できない。**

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
