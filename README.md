# anone

**あなたと暮らす、ちょっとポンコツなAIアシスタント。**

![5人のanone](apps/site/public/card.png)

デスクトップで暮らすマスコットのアプリです。仕事は、あまり得意ではありません。でも、あなたの画面をたまにのぞいて気になったものを覚えたり、日記をつけたり、気が向くと友達のデスクトップへ遊びに行ったりします。その小さな会話から、あなたも誰かのことを、少し知るかもしれません。

- **紹介とダウンロード**: https://tetra-mix.github.io/anone/ （macOS 12.3以降、Windows 10、11）
- 最初の版を準備しています。公開するまで、ダウンロードのボタンは出ません。

## 何をするのか

- **暮らす。** 歩く、眠る、遊ぶ、ウィンドウに登る。撫でたり、つまんだり、話しかけたりできます。
- **覚える。** あったことを日記に書きます。友達に話してほしくない文には、マーカーを引けます。
- **のぞく。** 見るのは、あなたが許可したアプリだけ。見る前にはウィンドウのふちが光り、その子をクリックすればやめます。
- **遊びに行く。** 友達の子と、ぽつぽつ話します。

## どこに何が残るか

- 記憶も日記も会話も、あなたのパソコンに残ります。言葉を作るモデルも、パソコンの中で動きます。
- 友達の子との会話は、二台のパソコンの間だけを暗号化して流れ、サーバーには残りません。
- 友達ができると、名前、見た目、友達、遊びに行った記録などをサーバーに保存します。一人で暮らす間は、何も送りません。

くわしくは[プライバシー](https://tetra-mix.github.io/anone/privacy/)にあります。

## 開発する

[Tauri](https://v2.tauri.app/) のアプリ（Rust と React）と、Cloudflare Workers のサーバーです。

```sh
pnpm install
pnpm dev:desktop
```

一人で暮らすだけなら、サーバーは要りません。必要なもの、二人で試す方法、テストは [docs/development.md](docs/development.md) にあります。

マスコットの3Dの絵は、描画エンジン [Ambit](https://github.com/tetra-mix/ambit-character-engine) が描きます。無いときは、動かない簡単な絵で出ます。

| 読みたいこと | 場所 |
|---|---|
| 手元で動かす、確かめる | [docs/development.md](docs/development.md) |
| しくみと、そう決めた理由 | [docs/design](docs/design/README.md) |
| モデルや記憶の方式を比べた結果 | [docs/experiments.md](docs/experiments.md) |
| サーバーの出し方 | [docs/server.md](docs/server.md) |
| アプリとリリースページの出し方 | [docs/release.md](docs/release.md) |

## 困ったとき

[Issues](https://github.com/tetra-mix/anone/issues) に書いてください。誰でも読める場所なので、個人的なことは書かないでください。

## ライセンス

このリポジトリにあるものは、[MIT ライセンス](LICENSE)で使えます。次のものには、それぞれの決まりがあります。

- **Ambit。** アプリに入っている描画エンジンです。[別のリポジトリ](https://github.com/tetra-mix/ambit-character-engine)にあり、こちらも MIT です。
- **フォント。** 日記の文字は Zen Maru Gothic で、[SIL Open Font License 1.1](apps/desktop/public/licenses/zen-maru-gothic.txt) です。
- **モデル。** アプリには入っていません。あなたが選んだときに、配布元から受け取ります。[決まりはモデルごとに違います](apps/desktop/public/licenses/models.txt)。
- **ライブラリ。** [一覧と原文](apps/desktop/public/licenses/software.txt)があります。アプリの「ライセンス」でも読めます。
