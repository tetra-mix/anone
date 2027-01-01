# サーバーを公開する

Cloudflare Workers の `anone`（https://anone.ryouma1128.workers.dev）に出す。`wrangler login` を済ませた PC で実行する。アカウントが複数あるときは、`CLOUDFLARE_ACCOUNT_ID` で選ぶ。

```sh
pnpm check && pnpm test:e2e
pnpm --filter @anone/server run deploy
```

アプリも変わるときは、サーバーを先に出す。

## 守ること

公開先にはみんなのデータがある。

- 保存の形を変えるときは、前の形のデータを読み替える処理も一緒に出す。
- 通信の型を、前のアプリが読めない形に変えるときは、`PROTOCOL` を TypeScript と Rust の両方で上げる。前のアプリには「アプリを更新してください」と出る。

くわしくは [09 サーバー](design/09-server.md)。

## 秘密の値

`pnpm --filter @anone/server exec wrangler secret put <名前>` で入れる。

| 名前 | 働き | 無いとき |
|---|---|---|
| `SIGNUP_CODE` | 運営のコード。知っている人は、一日の登録の数に入らない。長い乱数にする | 誰もが、一日の登録の数に入る |
| `IROH_RELAY_TOKEN` | その中継に入るための合言葉。訪問する二人のアプリに渡る | 合言葉なしで中継につなぐ |
| `OPENAI_API_KEY` | 版1の頭を使う古いアプリに、OpenAI で返事を作る | 決まった文を返す |

訪問で使う iroh の中継の URL（`IROH_RELAYS`）は秘密ではないので、`wrangler.jsonc` に置く。いまは n0 の無料の公開中継。空にすると、新しい訪問は始まらない。

コードなしの登録は、全体で1日100件まで（`apps/server/src/door.ts` の `MOST_PER_DAY`）。本番には `PACE` を入れない。
