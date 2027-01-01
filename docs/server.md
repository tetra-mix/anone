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
| `TURN_KEY_ID`、`TURN_KEY_SECRET` | 直接つながらない PC どうしを中継する。鍵は Cloudflare のダッシュボードの Realtime で作る。月 1,000 GB まで無料、その後は 1 GB あたり 0.05 ドル | 直接つながる相手のところへしか行けない |
| `IROH_RELAYS` | 訪問で使う iroh の中継の URL。空白で区切って並べる。両方のアプリが対応していれば、新しい訪問は iroh になる | 訪問はすべて WebRTC |
| `IROH_RELAY_TOKEN` | その中継に入るための合言葉。訪問する二人のアプリに渡る | 合言葉なしで中継につなぐ |
| `OPENAI_API_KEY` | 版1の頭を使う古いアプリに、OpenAI で返事を作る | 決まった文を返す |

コードなしの登録は、全体で1日100件まで（`apps/server/src/door.ts` の `MOST_PER_DAY`）。本番には `PACE` を入れない。
