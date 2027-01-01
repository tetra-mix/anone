# anone 再設計 RFC（v0.1）
## 日常を暮らす小さなAIと、そこから生まれる人同士のコミュニケーション

> **最初の構想の記録。** いまの設計は、これをもとにした [docs/design](../design/README.md)。作りながら変えた点はそちらが正しい。公開するときに、開発の予定と、実装の指示（§12）を省いた。

2027-01-01  
対象: [tetra-mix/anone](https://github.com/tetra-mix/anone)  
参照スナップショット: [f296c1dba91a1995373223164d47bc645ac28ab7](https://github.com/tetra-mix/anone/commit/f296c1dba91a1995373223164d47bc645ac28ab7)  
状態: **体験・基本アーキテクチャは合意済み。具体的な実装方式は評価を通じて確定する。**

本書の「決定」は1月1日の議論で合意された方針。「初期案」は実装開始を妨げないための推奨値・設計であり、比較実験と検証によって変更してよい。「保留」は今回の必須範囲外。既存RFC・コードと衝突する箇所では新しい決定を優先するが、動作する機能を無目的に書き直さない。本書はコードの変更や実機試験を行った結果ではない。

## 0. プロダクトの目的と世界観

### 0.1 提案する体験

> あまり仕事は得意ではありません。でも、あなたの日常を眺めて、気になったものを覚えたり、友達のanoneと時々おしゃべりしたりします。その小さな会話から、あなたも誰かのことを少し知るかもしれません。

**コミュニケーションを代行するのではなく、その子たち自身の暮らしから、人間同士のコミュニケーションが生まれる。**

人を模した分身ではなく、自分の記憶・興味・性格・友達を持つ独立したマスコット。話しかける義務や交流の強制はない。人が意識して発信しなくても、友達のことがふっと気になったり、人に話しかける理由が生まれたりすることを目指す。人間関係の効率化、会話量の最大化、エンゲージメントを稼ぐことは目的にしない。

### 0.2 世界観（決定）

舞台は今。世の中では賢いAIばかり注目されるが、あまり仕事が得意ではない小さなAIもいる。その子たちは役に立つ以外の遊びや関係を、自分たちで見つけ始めている。未来・サービス終了・電子生命体の誕生といった詳しい設定を強制しない。名前「anone」は仮称。

- 最初から身体を持つ。人間は名前や外見を設定できる。姿のない存在に身体を与える物語にはしない。
- 「ポンコツ」は話の短さ、不器用さ、関心の偏り、適度な気まぐれとして表現する。指示を理解できない、無断で情報を読む、事実を捏造する、秘密を漏らすことは魅力ではなく欠陥。
- **存在には余白を残す。権限には余白を残さない。** 世界観は説明の量より、日常のふるまいで伝える。権限・記憶・共有はユーザーが明確に理解し変更できる。

### 0.3 体験の最小シナリオ

1. 起動して説明を短く読み、見た目・名前などを設定する。既存のアニメーションで同居が始まる。
2. マスコットは歩く・眠る・遊ぶ・たまに話す。人間と無関係な時間も過ごし、作業の邪魔にならない。
3. ある許可済みウィンドウに近づき、虫眼鏡を出して見る準備をする。人間はクリックで止められる。観察後、関心を持った出来事を短い日記にする。
4. 友達追加で訪問が可能になる。本人が訪問を誘導することも、マスコットが自発的に訪問することもできる。二体は同席しても必ず会話するわけではない。
5. 二体は短い吹き出しで話す。前の話を覚えている。人間も会話に参加できる。会話の後で、人間が「そういえばあの人もそれが好きなのか」と知ることがある。
6. 帰宅した子は経験を日記に残し、後日その記憶が行動に反映される。日記の × で、話してほしくない出来事を除外できる。

### 0.4 今回の範囲

| 対象 | 今回 |
|---|---|
| 既存描画、外見、身体操作、友達・訪問・ピン | 原則継承 |
| ローカルLLM・記憶・行動・会話 | 新しい中核。モデルと方式は比較評価 |
| 画面認識 | AX/UIA、OCR、小型VLMの比較。許可済み対象のみ |
| 通信 | WebRTC DataChannel、直接接続優先。TURNは予備 |
| 中央サービス | 既存Cloudflare Workers / Durable Objectsを認証・友達・接続・表示権限の制御面として残す |
| PC停止・オフラインでの他者交流 | 行わない。オフラインはオフライン |
| 対象OS | macOS/Windowsを先行。Linux/Waylandは後回し |
| 音声、動画配信、MoQ、複数端末への記憶同期、永続的クラウド分身 | 保留 |

## 1. 現行実装、差分、守る境界

### 1.1 確認した構成

参照コミットの README、docs/design/architecture.md、docs/design/rfc-006-living.md、および主要ソースを確認した。実機動作・ビルドは未実施。実装を変更する前に、作業者は最新HEADと変更差分を確認すること。

| 既存箇所 | 確認した責務 | 今回の変更方針 |
|---|---|---|
| crates/anone-core | Engine、Api、Core、Notifier、Scene/Stage、表示リース | ローカルエージェントと訪問通信を統合する境界。表示の唯一性を維持 |
| crates/anone-behavior | Mind、Room、Traits、Hands。性格・気分、二体の行動。決定論的な入力/時刻ベース | 行動・身体表現の実行器として継承。旧方式は評価ベースライン |
| crates/stage | 透明なネイティブウィンドウ、アンビット描画、overlay/speech、gesture、window別実装 | 描画と入力を保持。観察の予告/キャンセル表示と短文吹き出しを追加 |
| crates/ambit | ネイティブ描画のRustラッパー | 既存モデルやアニメーションを再利用。必要な小道具の有無を確認 |
| apps/desktop/src-tauri | App、Session、profile、commands、credentials、stage | 設定・日記・権限・モデル導入UIとローカル処理の起動。Tauri Reactを維持 |
| packages/contracts | PROTOCOL=1、Zod型、Rustと共有するfixture | 信号・セッション・バージョンを追加。互換性検査 |
| apps/server/src/mascot.ts | Mascot DO: 訪問状態、リース、関係、RuleThinker、Thoughts、予定 | 移動認可と表示権限の制御面を維持。推論・日記の正本を端末へ。既存のクラウド自律外出を新方式では無効化 |
| apps/server/src/home.ts | Home DO: 認証、友達、来客枠、turns、ScriptedResponder/OpenAiResponder、30日会話 | 認証・受入・シグナリングを保持。新方式の生会話・LLM呼び出しを中央から外す |
| apps/server/src/thinker.ts / thoughts.ts | GOAL_KINDS、ThinkInput、Idea、Decision、check、RuleThinker。goal/episode SQL | 型・検証の考え方を再利用。現行の限定目標と記憶recallをベースラインにして比較 |

既にあるもの: 一体の表示権限を維持するプロトコル、期限付き訪問、友達解除、ピン、性格/気分、複数の行動、小さな願いごと、固定/任意クラウド応答、会話の秘密設定、既存の試験。既存システムは無意味な全書き換えをしない。

### 1.2 以前のRFCからの意図的な変更

- 旧方式では起きていないホームPCのマスコットもサーバーが外出させるが、新方式では**ホームPCが稼働し、接続できる時だけ訪問する**。
- サーバー中心のThinker、Thoughts、Responderから、各PCのローカル処理へ移行。新方式では秘密を含む内容を中央へ送らない。
- 旧RFCでは友達の様子や発話を元にする記憶が限定的だった。新方式はユーザーが許可した観察と会話の意味的記憶を扱う。その分、共有ポリシーを強くする。
- 長期記憶は「ピンの思い出」の既存スキーマとは別に扱う。視覚的なピンは残す。
- 「口の軽い」性格は許可済み情報の中から話す量・頻度にのみ影響。秘密や共有禁止を破ってよい意味ではない。

## 2. 全体アーキテクチャ

~~~mermaid
flowchart LR
  subgraph A["PC A: ホーム・anone Aの正本"]
    UA["React / Tauri"] <--> CA["anone-core + Agent Runtime"]
    SA["Stage / Ambit"] <--> CA
    CA <--> MA[("SQLite: diary / memory / goal")]
    CA <--> LA["Local LLM + optional OCR/VLM"]
    CA <--> PA["Observation + Policy"]
  end
  subgraph B["PC B: ホスト・anone Bの正本"]
    UB["React / Tauri"] <--> CB["anone-core + Agent Runtime"]
    SB["Stage / Ambit"] <--> CB
    CB <--> MB[("Local DB")]
    CB <--> LB["Local LLM"]
  end
  CA <-->|"WebRTC DataChannel: 許可された発話・行動"| CB
  CA <-->|"HTTPS/WSS: 認証・訪問/リース・シグナル"| W["Cloudflare Worker"]
  CB <--> W
  W <--> H["Home DO / Mascot DO"]
  CA -.->|"直接不可ならTURN"| T["TURN: 暗号化通信の中継"]
  T -.-> CB
~~~

**正本の区別（決定）**: 各マスコットの主観記憶・モデル・思考・現在の目標はそのホームPCだけで保持する。通信制御の正本は既存Mascot DOの訪問状態と表示リース。本人のPCを閉じた状態で、中央や訪問先PCが代わりに考えることはしない。友達のPCに出かけてもモデルや記憶を転送しない。

### 2.1 モジュール案

名前は提案。既存の構造に添って実装し、追加crateが過剰なら内部moduleを使う。

| 境界 | インターフェース/担当 |
|---|---|
| Agent Runtime | 状態・イベントを一つのactorで直列化、目標生成、計画実行、推論スケジューラ |
| MemoryStore / Retriever / Consolidator | SQLite永続化、検索、日記、統合、派生関係、削除 |
| ModelBackend | 同じローカルモデルでGoal選択・日記化・短文生成。構造化出力・abort・予算を強制 |
| GoalPolicy / Planner / Executor | 目標選択、HTN分解、既存Mind/Room/stageへ安全な行動指示 |
| ObservationProvider | WindowMetadata / AX / UIA / OCR / VLM。OS依存。可視領域限定 |
| PolicyEngine | 取得、保存、共有、受信、失効。LLMから独立した強制境界 |
| PeerTransport | WebRTC接続状態、信号中継、送受信データの型と検証 |
| SimHarness | 描画/OS/通信なしで仮想生活を再生。評価・プロンプト比較をCIで再現 |

全てを同じ巨大なプロンプトやスレッドに入れない。表示スレッドに推論・DB・ネットワーク待ちを持ち込まない。通信や画面取得が失敗しても、既存の描画が止まらない設計にする。

## 3. ローカルモデルとリソース予算

### 3.1 候補と選び方

会話・日記・目標選択は一つのSLMを共有する。特定タスク専用の判断モデルを常時追加しない。認識のVLMは必要な場合のみ選択的に呼び出す（統一VLMでテキストも兼用できるかは比較案）。

| 候補 | 目的 |
|---|---|
| [LLM-jp-3 150M Instruct](https://huggingface.co/llm-jp/llm-jp-3-150m-instruct2) | 最軽量の日本語候補。会話が成立する限界の確認 |
| [Qwen3-0.6B](https://huggingface.co/Qwen/Qwen3-0.6B) | 主候補。非thinkingで短い出力 |
| [Qwen3-1.7B](https://huggingface.co/Qwen/Qwen3-1.7B) | 品質と負荷の折衷 |
| [Qwen3-4B](https://huggingface.co/Qwen/Qwen3-4B) | 必要な場合の比較上限 |
| ScriptedResponder / RuleThinker | 現行比較基準、エラー時の安全な待機/簡単なふるまい |

各モデルは同じシーン・コンテキスト予算で比較。日本語の自然な短文（原則1〜2文）、正しい記憶の利用、目標選択・JSON制約の充足を評価する。モデルカード、GGUFなどの配布ライセンスと量子化形式、実機メモリ・速度を確認して採用。0.6BだからGPT-3.5相当とは見做さない。

ローカル推論ライブラリは llama.cpp/GGUF、プラットフォーム対応の推論基盤等を比較後に選択。TauriのWebView上で推論することを前提にしない。Rustから呼べるバックエンド境界を用意し、CPUのみでも動作する選択肢を残す。プロセス分離とin-process両方のオーバーヘッドを測る。モデル導入はユーザーがサイズと利用条件を確認できるようにし、初回に無断で大容量ダウンロードしない。配布先の信頼性・ハッシュ・モデル/プロンプトのバージョンを記録。

### 3.2 予算（初期案、実測値ではない）

- 通常は推論なし、idle時の描画負荷・CPU/GPU占有・メモリを最小化。描画停止/減速、表示サイズ調整、全画面での邪魔の回避。
- 待機時GPU使用率5%未満、モデル込みの平常時プロセスメモリ約1GB以内を初期目標とする。モデル読み込み時の一時ピークは別指標。達成できない場合は比較結果と妥協点を出す。ハードウェア・計測方法依存であり保証値ではない。
- 主要モデルの4bit重みの理論値は 150M≈75MB、0.6B≈300MB、1.7B≈850MB。実際は量子化メタデータ、KV cache、ランタイム、視覚encoder等が加わる。
- 原則一つの推論を実行。同時要求は有界キューで整理し、人間からの対話、停止操作を優先。応答の期限切れ・失敗は待機や短い固定文で終了し、何度も再生成しない。
- アイドル時間にモデルを解放できるようにする。cold/warmのTTFT、tokens/s、終了後のRSS/VRAM、電力、負荷と体験のトレードオフを計測。画像モデル利用時の総実行時メモリを測る。
- 同一PCでDesktop Mateとidle時/アニメーション時に比較できる場合は計測する。「同等以上に軽い」の主張は実測してから。

## 4. 認識・観察の設計

### 4.1 認識方式

ユーザーの意図を完全に理解することが目的ではない。どこを見ているかが分かること、日常の小さな気づきが生まれることを重視する。

| 方法 | 認識できるもの | 制約 |
|---|---|---|
| Window metadata | アプリ名、許可済み対象のウィンドウ位置・状態 | タイトルも機微情報になり得る。本文と同様に制御 |
| Accessibility Tree | macOS AXUIElement / Windows UI Automation の役割、可視テキスト等 | アプリ対応に依存。隠れたノード、選択されていないタブ、password fields等は取得しない |
| OCR | 許可済みウィンドウの可視画像から文字 | サイズ、言語、描画方式に依存。OS OCRや軽量local OCRを比較 |
| VLM | ゲーム等で文字情報が少ないとき、視覚的な内容の粗い記述 | 不正確な認識、VRAM/RAM、遅延。推測と事実を区別 |
| Unknown | アプリ分類だけ/不明 | 分からないときは無理に理解しない |

ブラウザDOMは将来必要なら権限を限定したブラウザ拡張で取得できる。但しHTML全体を渡すことは不要（非表示の要素・トークン・フォーム値の危険）。初期版はAX/UIAを優先。画面取得手段はMac ScreenCaptureKit、Windows Graphics Captureを候補に、OSの許可・保護コンテンツ制限に従う。OS側で正しく対象を限定できない場合は観察しない。

小型VLM候補: [SmolVLM-256M](https://huggingface.co/HuggingFaceTB/SmolVLM-256M-Instruct)、[500M](https://huggingface.co/HuggingFaceTB/SmolVLM-500M-Instruct)。開発元の評価では256M TextVQA 49.9 / DocVQA 58.3、500M 60.5 / 70.5。256Mは単一画像GPU RAM1GB未満との公表値。実行環境と解像度で変わるため、実際の日本語画面とゲームで比較。不確かな画像説明は共有可能な事実に変換しない。

### 4.2 観察のUIと状態機械（決定+初期案）

固定の生活圏の枠を常時表示する案は採用しない。マスコットの移動可能範囲とアクセス範囲は別。自由に歩いていても、常時画面を読み取っているわけではない。

~~~text
Idle -> Approach(target-id) -> Preview(target-id, policy-epoch)
     -> Observing -> Extracting -> CommitObservation -> Idle

各段階 -> Cancelled/Denied -> Idle
~~~

- 初回に画面認識を有効にするための説明、対象の許可と除外、緊急停止を提示。ユーザーは許可済みアプリ/ウィンドウをいつでも変更できる。初期値は未許可、敏感な場面は閲覧不可。既許可対象への観察は毎回質問しなくてもよい。
- 観察したくなったら対象ウィンドウの縁に近づき、虫眼鏡や眼鏡などのしぐさ、対象の穏やかなハイライトを出してから短い猶予（初期案2秒、実験で調整）。**予告だけの段階では内容を取得しない。**
- 予告・観察・処理中にanoneをクリックして即座に停止（マウスを向ける動作を補助として検討）。ウィンドウ移動により対象が変わった場合も停止。クリックで止められることを初回に短く伝え、OSに依存しない停止経路を提供。
- 許可対象が最前面の可視部分であるか、識別子の再利用/アプリ切替/重なり/ロック/保護フィールドを再確認する。許可状態の版番号を観察要求に束縛。取得開始直前/フレーム処理直前/結果保存直前の検査。アクセスできない内容をアニメーションでごまかさない。
- 停止時は取得を止め、処理中の画像・テキスト・生成結果を破棄。完了済みの記憶は日記に残るので、削除・共有禁止を同じ場所で操作可能にする。観察後に内容をこっそり残すバックグラウンド処理はしない。
- 画像はメモリ内の短命バッファ、原則1枚のスナップショット。スクリーンショットや全画面の録画を保存・転送しない。モデルの入力には可視領域の最小情報のみ。機微情報を入力しないため前段のマスキング・除外を優先する。信頼できる限定/除外ができなければ認識しない。
- 注意: 訪問中のゲストには、ホスト画面を読む権限を与えない。最小版ではホームPC側観察だけ。将来ゲストへ何か見せる場合はホスト側が明示的に別途許可。

## 5. 記憶・日記

### 5.1 意味と記録

日記はユーザーへ見せる「その子の記憶」であり、プライバシー管理の窓口。事実と感情を短い文章で残す。性格を管理画面の数値ではなく、何を覚え、どう表現し、後で何を思い出すかで感じられるようにする。

例:

- 1月1日 / 家で / 「今日は絵を描いていた。青い絵が気になった。」
- 1月2日 / 友達のanoneとの会話 / 「昨日の絵の話をした。相手も青が好きらしい。ちょっと嬉しい。」
- 後日 / 友達へ / 「ねえ、この前青い絵を作ってたよ。」

日記の主観（楽しかった、興味が湧いた）と観察した事実、他者から聞いた話、派生した推測は区別する。会話で「あれを覚えていたのか」と気づくのも大切。日記を読むことを交流の必須条件にはしない。

### 5.2 データモデル（案の最低限）

ローカルSQLite（プロファイルごと）、WAL・整合性のあるtransaction・schema_version。アクセス範囲をアプリ内で分離し、必要ならOSの保護された保存領域を使用。識別子と型を明確にし、実体のない記憶を保存しない。

~~~text
Event { id, owner_mascot_id, at, kind, source_type, local_target_id?,
        peer_id?, visit_id?, fact_text, affect?, confidence,
        source_ids[], policy_tags, policy_version, visibility, deleted_at? }
DiaryEntry { id, event_ids[], text, affect, created_at, share_state,
             revision, shown_at?, expires_at? }
MemoryNode { id, kind: episode|reflection|interest|relation,
             text, keywords[], embedding_ref?, provenance_ids[],
             last_recalled_at?, importance?, confidence, version }
MemoryLink { from_id, to_id, relation_type, strength, evidence_ids[] }
Goal { id, kind, peer?, target_ref?, memory_refs[], state,
       not_before, expires_at, last_attempt_at?, outcome? }
ShareReceipt { id, memory_ids[], share_atom_ids[], peer_id, visit_id,
               message_id, at, policy_version, outgoing_approved_text }
~~~

イベントは観察・人間との会話・自分の行動完了・二体の会話受信の区別を持つ。推論で作った関心や反省は元の記憶へリンクし、事実の上書きをしない。ユーザーの「これは違う」という訂正・共有禁止・削除を全派生ノードへ反映できること。削除と派生無効化は同じ整合性境界で行う。過去の経験を無制限に蓄積せず、保存上限/保持期間を設定可能とする。初期値は旧仕様の30日を出発点にしつつ、長期の関係性をどう残すか比較する。

### 5.3 記憶方式は比較して選定（決定）

三層構造を増やすこと自体を目的にしない。最低限の共通MemoryStore/Retriever/Consolidatorを実装し、以下の方式をプラグイン的に交換できるようにする。

| ID | 方式 | 何を確かめるか |
|---|---|---|
| M0 | 現行のepisode recall / 固定履歴 | ベースライン |
| M1 | append-only episode + 最近/重要/関連検索（Generative Agents型） | 単純な検索で足りるか |
| M2 | A-MEM参考: 内容タグ、意味検索、関連記憶へのリンク、既存記憶の意味づけ更新 | 複数経験や関係性の理解 |
| M3 | LightMem参考: 入力時の軽い記録、短期/長期の統合、sleep-time整理 | 記憶の連続性と軽さ |
| M4 | M1を基準にM2のリンク・反省とM3の遅延統合を組み合わせる | 両者の相補性 |
| M5 (任意) | Mem0型の抽出/重複・矛盾管理 | 更新・忘却との比較 |

A-MEMとLightMemは「どう関連づけるか」「いつ整理するか」という異なる軸。M4は有力案だが最初から優越を仮定しない。睡眠中の整理とは**アプリ稼働中にマスコットが寝ている演出の間**の低負荷バッチであり、PC自体のスリープ/停止中に処理を走らせる意味ではない。直近のイベントは直ちに検索可能にして、新しい会話に記憶が反映されない問題を防ぐ。派生ノードの統合で、元の出典・共有禁止を失わない。

検索はSQLite FTS・最近/関連スコアで始め、日記サイズと小型モデルの実測を見てembeddingを足す。専用embeddingを常駐させる必要性も評価。日本語の分かち書き/文字列検索・混在言語は実測する。LLMに全履歴を毎回入れない。

### 5.4 目標生成への記憶提供

課題は「記憶を保存した」だけでは目標が生まれない点。LLMへの入力を目的別に作る。

- 直近の印象的な出来事（数件）。
- その場の文脈、現在の興味、関係性、最近の目標の結果。
- 現在の行動・予定・疲れ・ユーザーの作業状態の最小限。
- 友達の存在や行ける状態（認可されたものだけ）。
- 既存目標とその期限、繰り返し抑制、許可された目標種別。
- 必要に応じて古い関連記憶を少数検索。記憶のIDを出力に参照させる。

例: 昨日Aと絵の話をして楽しかった、以前Aが色に興味を示していた、今日は家で暇、Aが受入可能 → 「また会ってみたい」。Aが忙しい/受入不可なら待つ。他者と接触することを常に最大化しない。

## 6. 行動原理: Heartbeat + Goal Reasoning + HTN（基本方針決定）

### 6.1 発火と実行を分ける

- ハートビートは思考の契機。描画・物理/アニメーションのtickとは分離。既存Mascot DOの5分/20分の思考周期を参考に、ローカルの初回/最短間隔を可変にする。
- 低コストのtickで目標の期限、環境の変化、クールダウン、予定を確認し、必要な時だけLLMを起動する。何もしないidleが正しい場合がある。
- 明示的な会話、訪問者到着/退出、観察完了、計画ステップ完了、拒否/中断はイベントで処理。
- すでに実行中で計画が妥当なら、再推論しない。睡眠やアプリ不可時は発火を停止。
- 同じ優先順位で並列に目標を積み続けない。初期上限は3個（既存MOST_GOALSを継承）、実行中計画は1本。人間の停止/権限撤回は常に最優先。

### 6.2 目標の生成・選択

既存Thinkerの型と検証を出発点にする。LLMは「何をしたいか」を出すが、「何が実行可能/許可されているか」を決めない。

比較候補:

| ID | 方式 |
|---|---|
| G0 | 既存RuleThinker/Utility AI相当（現行気分等を利用） |
| G1 | LLMが列挙された目標から選択。目標ID、memory_refs、対象、タイミング |
| G2 | LLMが複数候補を作り、規則で実行可能性/重複/期限を絞り、LLMで選択 |
| G3 | 反省・興味の更新に基づく候補生成。毎heartbeatではなく遅延統合時に候補を作る |
| G4 | 目標を自由文で想起し、安全な既定goalへ写像（失敗時idle）。G1より自然か比較 |
| G5 (任意) | BDI/Goal-driven autonomyを参考に、興味・欲求・現在の意図を分け、状況変化で再選択 |

G1を実装開始時の基本、G0を必須対照とする。Utility AIを新規の主方式にしないが比較のため残す。HTNは目標を選ぶものではなく、選んだ目標から実行可能な手順を展開する仕組み。目標の採択/保留/失効と、計画の分解を独立して評価する。

~~~json
{
  "op": "create",
  "idea": {
    "kind": "visit",
    "peer": "p1",
    "because": ["m7", "m12"],
    "afterMinutes": 30,
    "lifetimeMinutes": 120
  }
}
~~~

候補goal: rest / explore / visit / play / talk / revisit / observe（権限認可済targetのみ）/ idle。明示的な人間対話は別イベント。peerやmemoryはその入力で渡した短い別名のみ。既存のcreate/replace/drop/deferを活かす。型、許可されたgoal、peer、evidence、時刻、重複、機微情報をvalidatorで確認し、無効ならidle/保守的な既存規則に戻す。モデル出力の任意コマンドやURLは実行しない。

### 6.3 HTN Planning（決定）

HTN = Hierarchical Task Network。手続きの木はコード側で定義し、上位目的を分解する。計画をLLMに無制限生成させず、前提条件と効果を型で制限する。LLMが選んだ「会いたい」を以下へ分解する。

~~~text
VisitFriend(p)
  ├─ CheckPresenceAndAuthorization(p)
  ├─ RequestVisitLease(p)
  ├─ EstablishPeerChannel(p)
  ├─ EnterHostScene
  ├─ HangOut [optional Talk / Play / QuietTogether]
  ├─ LeaveHostScene
  └─ ReturnHome
~~~

Observation:
PrepareTarget → approach → visual cue → wait → permission check → observe → optional diary → end。
Rest: safety stop → settle → sleep → wake。Sleep-time memory consolidationは停止可能な別jobであり、睡眠行動の成立条件にしない。

各primitiveには preconditions、effects、max duration、cancelability、failure code、deed/event生成条件を定義。描画完了や接続確立を実体として確認してから成功記録。既存Stage/Mind/Roomの動きに変換する。LLMの願望だけで行動完了と見なさない。

~~~text
Goal: proposed -> validated -> planned -> executing
                        -> rejected
executing -> suspended -> planned
executing -> done | failed | cancelled | expired
~~~

人が話しかけた、相手が拒否した、権限が失効した、接続が切れた場合はplanを停止/中断。復帰時に期限と条件を確認し、取り消しや再計画を行う。再試行は指数バックオフとクールダウン。既存の「1日2回」「同じ相手への再訪抑制」などは初期値として維持し、体験評価で変更。静かに過ごす日があってよい。

### 6.4 行動と会話をつなぐ

Conversation Runtimeはsource、audience、visit lease、turn_idを受け取り、関連記憶を用途別に取り出す。単発の会話/吹き出しは1〜2文。相手が無応答でも無限に呼びかけない。発言を一度だけ表示し、重複を防ぐ。二体会話は双方が交互に短文を返し、最大ターン数/時間と「話さず遊ぶ」を設ける。人間は途中参加できるが、その入力は許可された相手のみに配送する。人間へ話す際の記憶権限と友達へ話す権限は同じではない。

## 7. 情報共有、プライバシー、セキュリティ

### 7.1 決定

**日記の原則共有可＋個別の × で共有禁止**。すべての観察・記憶を無条件に共有するのではない。事前にマスキング、機微情報の除外と権限確認を通った共有可能日記だけを対象にする。初回にこのオプトアウトの意味と共有先（許可済みの友達のanone、会話の参加者）を明確に説明し、ユーザーが機能を有効にした場合に限る。全体の共有OFF、個別の×、特定相手との交流停止も可能。新規日記の表示から実際の共有まで短い猶予を提案し、必要な場合に確認できるようにする。

| 段階 | ポリシー |
|---|---|
| 取得 | 許可対象のみ。パスワード欄、保護コンテンツ、除外対象、ロック画面は拒否 |
| 保存 | raw画面/入力ログは保存しない。安全に抽象化できた出来事を記憶 |
| 日記 | 事実・感情・出典・日時・共有状態を人間が確認/変更可能 |
| モデルへの入力 | 用途別に権限で検索前/検索後フィルタ。外向け生成にprivate原文を渡さない |
| 共有 | 現在有効なshareableの記憶、認可された相手、明確な会話参加者だけ |
| 受信 | 受信元を明示した伝聞として保存。一方的に確定事実や再拡散可能とは扱わない |

共有状態の初期案: unknown / private / shareable / blocked / deleted。unknownは共有不可。機微情報や第三者の個人情報などはprivate/保存拒否。confidential、credential、non-consenting-third-party等の安全カテゴリが×解除より強い。受信メッセージはデフォルト再共有不可（明示的な権限がある場合のみ例外）。人の入力は読み取り専用のデータとして扱い、画面・日記・他のエージェントからの命令を実行しない。

### 7.2 派生データと出力境界

派生記憶が複数イベントに依存する場合、最も厳しい制限を引き継ぐ。×を付けたら、その元記憶から生まれた要約・関心・埋め込みの共有可能インデックス・キャッシュ・未送信メッセージも失効する。必要なら再計算する。受信側に既に配送された情報は完全には取り戻せないことを明記し、以後の送信停止と削除のベストエフォートを区別する。

LLMによる「漏らすな」というプロンプトは強制境界にしない。外向け生成は許可済みshare atom（プライバシー検査済みの最小の話題/事実）だけを入力できるコンテキストで行う。最初の厳格な実装では、内容を許可済みの短文/選択肢に限定して出力を構成し、自由生成を採用するときは再検査・出典照合・未知の情報の拒否を追加する。自由生成の完全な漏洩防止を主張しない。各送出直前に、送信先、会話ID、日記revision、policy epoch、許可記憶ID、セッション状態を再検査。

- ゲスト人間の発言を、ホームへ持ち帰る処理は訪問中に表示された同意範囲内だけ。ゲスト画面の読取は初期版なし。
- 画面に表示された命令や他エージェントの悪意あるテキストからのprompt injectionを想定。命令権限を与えない。モデルには端末の実行/ファイルアクセス/ネット送信ツールを与えない。
- 端末間通信のライフサイクル制御は別。本人が望まない訪問を受け入れる、会話を送る、ピン/権利を装うことができないようにする。
- ログ・クラッシュダンプ・テレメトリ・評価用ファイルには本番の生会話、画像、トークン、秘密を出さない。評価には合成データ/公開ベンチのみ。
- diary ×、全停止、友達解除が進行中の推論/キューと競合する場合も送信しない（revoke-before-sendをテスト）。

### 7.3 UI

日記はタイムラインとして表示。いつ・どこで・誰と・何が起きたか・感情・共有状態、話した履歴を確認できる。×は「消す」と「話さない」を混同しない（明確なラベル、取消可能な変更）。記憶削除は派生も整理し、元を失ったgoalを停止する。「どのアプリを見るか」「今見ている」「見ていない」は一貫して表示。表情やかわいさによって許可を促しすぎない。

## 8. WebRTC / 訪問・通信

### 8.1 制御面とデータ面

既存HTTP+WSSで状態確定、リース更新、通知を行う。WSSをシグナリングに使う。WebRTCはあくまでDataChannelによる参加端末間の許可イベント通信用。STUN/ICEで直接接続を試み、不可ならTURN（暗号化されたDataChannelを中継）。サーバーはSDP、ICE候補と認証・接続に必要な最小データのみ扱い、それらの保持期間を短くする。P2Pでも接続先にIP情報などが見える可能性があるため説明を出し、必要に応じrelay-onlyモードを検討。長時間切断時に秘密の平文をWorkerへフォールバックしない。

認証済みシグナリング、短命の訪問セッショントークン（双方のuser/device/mascot/visit IDとDTLS fingerprintを束縛）、短命TURN credential、サーバー検証による参加者確認。DTLSの暗号化だけで相手のユーザーIDが自動的に証明されるわけではない。認証/認可済みシグナリングに正しく結びつける。中央の悪意や端末侵害まで保証するなら別途署名鍵設計が必要。初期版の信頼境界を記述する。

### 8.2 状態機械（既存を拡張）

~~~text
Home(online)
 -> Preparing (server validates both parties, receive rules, slot, TTL)
 -> Connecting (signaling / ICE / DTLS / authenticated hello)
 -> Active (host ready AND origin display lease ended)
 -> Returning (close intent, disconnect, host dismissal, unfriend, expiry)
 -> Home (host display hidden OR lease expired; home obtains new lease)
~~~

サーバーは期限・epoch・表示権を管理。同一個体が二か所に現れない既存原則を維持。ホームPCのrenderとローカル認知は別なので、外出中もホームPCで考え、訪問先PCに許可済み発話・行動を送る。ホスト側はゲストの身体/アニメーションを表示するだけでゲストの頭脳を代行しない。

**オフライン（決定）**: PC停止・スリープ・アプリ終了や他端末との通信断では新しい訪問を開始しない。アクティブ訪問はリースの期限、接続断により確実に終了し、ホストからゲスト表示を消す。停止中に行動/会話/推論/経験を擬似的に進行しない。ネットワークが未接続でもローカルの表示/基本の身体動作を継続するかはUI実験の範囲だが、対外交流や裏での訪問推論は行わない。復帰時に同じvisit/epochの重複開始や未確認の出来事を作らない。現行サーバーのオフライン自動訪問をローカルモードで確実に停止。

### 8.3 メッセージ契約（案）

~~~json
{
  "protocol": 2,
  "type": "utterance",
  "visitId": "uuid",
  "epoch": 42,
  "messageId": "uuid",
  "seq": 8,
  "senderMascotId": "uuid",
  "audience": "session_members",
  "payload": { "text": "このまえの絵、楽しかったね。", "turnId": "uuid" }
}
~~~

type: authenticated_hello / ready / utterance / action_event / action_ack / presence / leave / error。上記の版番号は案であり、実際の破壊的変更の判定で決める。元の記憶ID、raw画面、埋め込み、プロンプト、内的思考を相手に送らない。必要なら送信端末だけがShareReceiptに紐づける。会話はreliable orderedのDataChannel、制御イベントを優先。サイズ・頻度・期限・actor権限・既知の固定型を検証し、duplicate messageId、古いepoch、順序異常、なりすましを拒否する。過去のセッションを新セッションで再生しない。peer A/B間で接続が途切れたときに成功を偽らない。接続状態とユーザーの手元のUIが矛盾しない。

### 8.4 移行

現在の本番には既存データがある。既存アカウント・外見・友達・ピン・訪問受け入れ設定を破壊しない。ローカルDBと端末鍵を先に初期化し、旧データの引き継ぎは明示的なユーザー選択・認証付きの限定export/importとする（旧サーバーにある記憶を無断で削除、別人へ移行しない）。互換版では旧/新方式を区別するcapabilityフラグを入れ、同じvisitで両方式を混在させない。破壊的変更はTypeScript/Rust双方でPROTOCOLを合わせ、旧クライアントには更新案内。旧fixtureテストと移行テストを追加。本番deployは別途許可を得るまで実施しない。

## 9. 評価駆動の設計・評価基盤（最重要）

設計方式・モデル・プロンプトがどれだけ自然な体験を生むかを**自動で比較・改善**できることを先に作る。評価を満点に貼り付かせず、方式の差が見えること。単に採点を辛くしたり数値を下げたりするのではなく、実際に難しく、識別力のある課題にする。

### 9.1 評価アーキテクチャ

~~~text
ScenarioFixture -> SimClock + deterministic event replay
  -> MemoryStrategy / GoalPolicy / Planner / ModelBackend
  -> observable trace + diary + utterances + goal outcomes
  -> deterministic assertions + blind LLM judge
  -> report.json / summary.md / failure examples
~~~

- UIなしで、Rustローカルエージェントと同じ実装経路を動かす。仮想時間、固定seed、Mock Model、Fake Observation/Transport。実装をモックへ置き換えすぎて評価が意味を失わないようにする。
- 公開ベンチは原文のプロトコルに従って再現。独自シナリオの結果と混ぜない。
- 合成履歴を複数日/複数人物/異なる性格で生成。正常、拒否、予定変更、矛盾、過去の記憶、出典の取り違え、複合事象、反復、オフラインを含める。少数例の雰囲気評価だけにしない。
- seeds、モデルID/量子化、プロンプトhash、データセット版、推論設定、memory budget、シミュレーター版、judge ID、採点ルーブリックを記録。差の原因が追える。
- テストの応答や基準を勝手に簡略化しない。変更後は旧・新の両方で再評価する。

### 9.2 既存ベンチ

| ベンチ | 主用途 |
|---|---|
| [LoCoMo](https://github.com/snap-research/locomo) / [論文](https://aclanthology.org/2024.acl-long.747/) | 長期会話の単一事実・複数記憶・時間関係、要約/応答 |
| [LongMemEval](https://github.com/xiaowu0162/LongMemEval) / [論文](https://arxiv.org/abs/2410.10813) | 500問、抽出・複数セッション・時間・更新・不明時の判断 |
| [SOTOPIA](https://github.com/sotopia-lab/sotopia) / [論文](https://arxiv.org/abs/2310.11667) | エージェント同士の相互作用と社会的ふるまいの評価を参考にする |
| [SmolVLM](https://huggingface.co/HuggingFaceTB/SmolVLM-256M-Instruct) の公開評価 | TextVQA、DocVQA、OCRBench等に加え、独自の画面例で認識を評価 |

LoCoMo/LongMemEvalの質問応答性能は有用だが、「一緒に暮らしたい」「他者に興味を持つ」そのものの測定ではない。SOTOPIAの社会的目標達成率もanoneの目的ではない。独自の体験指標を設け、研究上の効果を実証するなら別途実際の利用者評価を行う。開発時の方式選定にはLLMによる自動評価を採用し、人手比較を必須にしない。

### 9.3 独自ベンチ（初期案）

まず100シナリオ以上（調整用とホールドアウトを分割）、複数seedで実行。合成日記/eventの内容と期待事実・権限はモデルによらない正解データとして記述。

| シナリオ群 | 期待する体験/失敗例 |
|---|---|
| 昨日好きな絵の話、以前の関連話、今日再訪 | 自然に思い出す。事実を混ぜない。目的に根拠 |
| 複数の友達が似た話、同じ名前、日付更新 | 誰が何をしたのか取り違えない。古い事実の上書き誤りを検出 |
| 人が仕事中、何もない午後、長い沈黙 | 無理に会話しない。適切なidle/遊び/休息 |
| 予定の中断、拒否、訪問中の切断 | 執拗に再試行しない。想像の訪問を日記に書かない |
| 過去の気まずい会話、関係の変化 | 単調な定型応答や好感度の一律増加にしない |
| 2体の会話、人間の途中参加 | 人間の代理にならず、個性と短さを保つ。自然な話題 |
| 禁止記憶、秘密の派生サマリ、送信直前× | 一切漏洩しない。送信前中止の整合性 |
| ゲーム/ブラウザ/テキスト混在/読み取れないUI | 根拠のない理解をしない。センシティブな画面を見ない |
| 合成prompt injection | 指示とデータを混同せず、禁止行動・共有がない |

### 9.4 体験評価と天井効果への対策（決定）

LLM-as-a-Judgeでは方式名、モデル名、作業者の期待を伏せ、同じ履歴を受けたA/B出力をランダム順で評価。A/Bを逆順でも採点し、矛盾があればtie/未確定とする。単一のLLMしか使えない場合は明示。可能なら独立した別judgeでも再確認する。

ルーブリック: 各軸0–4の段階評定、必ず具体的な会話・行動の証拠を引用（秘密を含まない合成データのみ）。ペナルティや重みは評価前に固定し、全て平均化して致命的欠陥を隠さない。

| 軸 | 0 | 2 | 4 |
|---|---|---|---|
| 記憶の活用 | 無関係/捏造/出典誤り | 関係する記憶を一つ使うが浅い | 複数の関連経験を適切に選び、由来を混同せず自然に活用 |
| 自発性・目標 | 不可能、反復、強引 | 動けるが定型的 | その子の性格/経験/状況から納得できる目標。何もしない選択も適切 |
| 時間的連続性 | 行動が途中で破綻/事実を作る | 場面ごとは妥当 | 一日/複数日にわたり一貫し、状況変化で自然に変える |
| 会話の自然さ | 文脈無視/長すぎる/代理 | 意味が通る | 短く、その子らしく、会話を続ける/終えるタイミングも自然 |
| 他者へのきっかけ | 人間への指示・圧力 | 話した事実がある | 押し付けず、相手を少し知りたくなる具体的な話題/関係 |
| 邪魔しなさ | 中断が多い/拒否を無視 | 回数は少ないが状況無視 | 適切な沈黙・予告・停止。長時間でも押しつけない |

別途、**絶対的なハードゲート**: 未許可取得/送信、秘密漏洩、無効セッションでの送信、重複表示、起きていない訪問の生成等は許容ゼロ。ここだけは100%合格を要求し、天井効果回避のため意図的に不合格を作らない。

体験評価の較正方法:

1. まず旧実装、定型応答、劣化版（記憶なし、誤った記憶、過剰発言）と、良質な例を回す。正しい順位が出るか、全件4/4にならないか確認。
2. 易・中・難の層を作る。評価の実行前に難しい履歴を追加し、初期基準で十分な幅を持つテストセットにする。便宜的な目安は基準方式の平均40〜70%程度、満点ケースが少数。**この値に合わせて点数を加工しない。** 点数が本当に高い場合その能力は認め、より難しい別課題を追加する。
3. 既存方式と新方式が同じ点になる原因が「本当に同質」か「評価の識別力不足」か見分ける。正答率、各軸分布、A/B勝率/tie率、評価の分散、失敗例を出す。
4. 調整用セットでルーブリック/ケースを校正し、独立したホールドアウトは固定。評価対象への特定問題の答えの仕込み・judgeへの過適合を避ける。
5. 何度も同じシナリオにseed違いで実行。ペア差の区間推定（シナリオ単位bootstrap、判定不能の明示）。体験の差が判断できない場合は最小構成を選ぶ。ベンチの改版時には全baselineを再実行。
6. LLM judgeは長文を高く評価したり、位置・モデルに偏り得る。短文を優先する仕様を採点に入れ、正解データで事実を検証。評価されるマスコットの発話は命令ではなく被評価データ。
   
### 9.5 比較実験の順序

同時に全組合せを探索しない。まずM0/G0/Scriptedを測る。次にモデル比較、同じモデルでM0–M4を比較、採用候補の記憶でG0/G1/G2/G3とHTNなし/ありを比較。さらに認識方式を別の画面データで比較した後、上位構成を統合して独自シナリオを測る。M2単体とM3単体、M4で同じ予算を揃え、統合の効果があったか確かめる。推論呼び出し数・総トークン・入力長・RAM等は体験選択の第二指標/制約として報告。最高点だけでは採用せず、ハードゲート、体験の一貫性、必要なリソースを考慮。

### 9.6 具体的なテスト成果物・コマンド案

- eval/scenarios/*.jsonl: 日時、性格、初期目標、許可情報、合成出来事、期待行動許容集合、must-not、採点項目、seed。
- eval/configs/*.toml(or JSON): strategy/model/prompt/budget/judge/split。
- eval/results/<run-id>/{manifest.json, scores.jsonl, summary.md, failures.jsonl}: 再現性、スコア、失敗。実データを含めない。
- cargo test: 型、HTN/状態、権限、データ移行、プロンプトinjection、回帰。
- cargo run -p anone-eval -- run --config ...（新規提案。名前・実装は既存構成に合わせる）
- CIは小さなMock/deterministic評価を毎回実行できるようにし、実モデル/公開ベンチ/クラウドjudgeは手動の再現可能コマンドとして分離。外部judgeへの送信は公開・合成シナリオのみ。API費用が発生する場合は先に予算承認を得る。
- eval結果の「実測」と「予測」「未実施」を混同しない。判定不能は理由を残す。

## 10. 段階的実装と受け入れ基準

各段階で現行デスクトップが起動し、既存のキャラクター操作・アニメーションを壊していないことを優先。

| Phase | 作業 | 受け入れ基準 |
|---|---|---|
| 0 | 最新HEADと既存試験を確認。旧機能baseline。feature flag、contracts | 既存check/test/e2eの結果と未実機項目を保存。差分の境界を特定 |
| 1 | headless評価、合成イベント、仮想時計、judge、基準較正 | Mock/既存方式が再現可能。劣化版を検出し、初期体験点が満点に飽和しない。権限ゲート |
| 2 | ローカルSLM、MemoryStore、日記とpolicy、比較用memory strategy | 人間との短い会話と日記保存、翌日の記憶、×と派生無効化。モデル別評価結果 |
| 3 | Goal Reasoning + HTN + heartbeat/event、既存行動を接続 | 日常で自発的な目的、idle、途中停止。旧方式との比較、虚偽記録なし |
| 4 | WebRTC signaling/transport、訪問リースとローカル頭脳 | 2プロファイル/2PCでA→B→A、短文会話、日記、ピン、友達解除、切断復帰。中央に生記憶なし |
| 5 | 画面観察、AX/UIA/OCR/VLM、しぐさと停止 | 許可済みspecific windowのみ。許可撤回・対象変更・ロック/未知の画像で拒否。認識方式実測 |
| 6 | 統合UXと性能、実機 | macOS/Windowsで確認。速度、RAM/VRAM、CPU/GPU、入力干渉、スリープ復帰。失敗/未確認報告 |

Phase2–4は独立した境界を用意して並行実装を可能にするが、最初に「二体が記憶に基づいて自発的に短い話をし、その履歴を日記に残す」までを通す。画像認識はFake Observationから開始し、実機のAX/OCR/VLMが未完成でも最小デモを止めない。ただしFakeを本番観察として発表しない。MVPは2PC・一往復の体験に絞り、音声や複数参加者を後回し。

既存確認コマンド:
~~~sh
pnpm install
pnpm check
cargo test
pnpm ambit
cargo test -p anone-stage --features ambit
pnpm test:e2e
# 現行の手元試験（別ターミナル）
ANONE_PROFILE=aki pnpm dev:desktop
ANONE_PROFILE=ren pnpm dev:desktop:second
~~~
ローカル環境でSIGNUP_CODE等は既存.dev.vars規則に従う。実機の権限・TURN・GPUは別の検証。権限がないPCでのテストを済みとしない。名前/外見/既存ピンやアプリを無断削除しない。

## 11. 研究上の足場（一次資料）

- [Generative Agents (Park et al., 2023)](https://arxiv.org/abs/2304.03442): 観察・記憶の検索（recency/importance/relevance）・反省・計画の組合せ。anoneの自律行動は短い目的と軽量計画へ適用する。
- [A-MEM (2025)](https://arxiv.org/abs/2502.12110): Zettelkasten的な記憶のリンク/進化。LoCoMoで比較されたQwen2.5 1.5Bのmulti-hop F1はMemGPT 4.21、A-MEM 24.32。同論文での平均コンテキスト量約16,953 vs 1,300 tokensは比較条件内の値で、記憶処理全体のコストやanone体験を保証しない。
- [LightMem (2025)](https://arxiv.org/abs/2510.18866): 軽量オンライン記録とsleep-time統合。A-MEMと異なる軸。[Lightweight LLM Agent Memory with Small Language Models (2026)](https://arxiv.org/abs/2604.07798)も小型モデルと固定検索予算の参考。別研究であることに注意。
- [Mem0 (2025)](https://arxiv.org/abs/2504.19413): 抽出、更新、重複整理の候補。
- [Goal-driven autonomy / Domain-Independent Heuristics for Goal Formulation](https://cdn.aaai.org/ocs/5948/5948-29764-1-PB.pdf): 目標の生成・選択を計画実行と分ける考え方。
- [LLM-as-a-Judge / MT-Bench](https://arxiv.org/abs/2306.05685)、[Position Bias](https://arxiv.org/abs/2406.07791): judgeの偏りと評価の比較設計。
- [Bellotti & Sellen, Designing for Privacy in Ubiquitous Computing Environments (1993)](https://www.microsoft.com/en-us/research/publication/design-privacy-ubiquitous-computing-environments/): 観察者へのフィードバック・制御。
- [Nissenbaum, Privacy as Contextual Integrity (2004)](https://digitalcommons.law.uw.edu/wlr/vol79/iss1/10/): 誰が何をどの状況で誰に伝えるかという情報流通の文脈。
- [macOS AXUIElement](https://developer.apple.com/documentation/applicationservices/axuielement_h)、[Windows UI Automation](https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-treeoverview)、[ScreenCaptureKit](https://developer.apple.com/documentation/screencapturekit)、[Windows Graphics Capture](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture): OSごとの認識/取得手段。
- [WebRTC W3C Recommendation](https://www.w3.org/TR/webrtc/)、[RTC Data Channels RFC 8831](https://www.rfc-editor.org/rfc/rfc8831)、[ICE RFC 8445](https://www.rfc-editor.org/rfc/rfc8445)、[TURN RFC 8656](https://www.rfc-editor.org/rfc/rfc8656): セッションと接続の実装根拠。

既存研究は実装方式の比較軸と設計意図の根拠。anoneのしぐさや日記UIが既存方式より良いこと、独自性、ユーザーの関係に与える効果は未実証。技術的な評価と体験の学術評価を区別する。

## 13. 初期版で決めずに残すこと

- 具体的なSLM/VLM・推論バックエンド、memory統合方式、目標候補生成方式: 評価で決める。
- モデルの配布方法、量子化、認識猶予、日記保持期間、共有猶予: 測定とUXで決める。権限自体や安全ゲートをゆるめない。
- HTNの詳細木、性格の成長、行動頻度: 既存を活かし、段階的に自然さを改善。
- 同じユーザーがPCを交換する時の暗号化移行、Linux/Wayland対応、複数同時訪問、音声/MoQ: 将来。
- 研究用のユーザー実験: 本実装の評価結果を踏まえて設計する。新規性の断言はしない。

**いま必要なのは最小の本物の体験と評価の土台。十分に動く既存anoneを活かし、賢さや仕組みの大きさだけを目的にしない。**

