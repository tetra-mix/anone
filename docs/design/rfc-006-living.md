2026-12-25 ｜ 改訂案 3 ＋ 段階0〜2の実装に合わせた修正 ｜ RFC 006 ｜ 人間からの入力がない時間の自律思考・記憶・目標実行を追加

## 0　改訂案3から変えた点

段階0〜2（一人の生活、二体の同席）を作りながら直した。段階3以降の中身は、外出の数値と着手の順を除いて改訂案3のまま。その後の話し合いで、残り全部を続けて作ることに決まった。

| 変えた点 | 改訂案3 | 今の版 | 理由 |
| - | - | - | - |
| 最初の実装単位（冒頭） | 思い出して目標を作り、再起動後に実行 | §8の段階0〜2 | 冒頭と§8が食い違っていた。横に置いておきたいかは、記憶もLLMも無しで確かめられる |
| 寂しさの増え方（§4.4） | 一人で毎分+2 | 一人で毎分+0.1、二体でいる間は毎分+2 | 毎分+2では平均的な子が約5分で外出したくなり、30分で上限に張りつく。相手がそばにいる間なら、+2は「そろそろ話したい」に合う |
| 外出の式（§4.4） | 0.4×company＋0.3×curiosity＋0.3×sociability | 0.5×company＋0.1×curiosity＋0.2×sociability。成立でcompany−40 | 8時間の試算で、元の式はどの性格も始めの15分以内に1回目へ出て、1日2回の枠を必ず使い切る。新しい式は1回目の中央値が社交性80で約1.5時間、50で約3.6時間、20で約5.6時間 |
| 続ける点（§4.4） | 45で一定、始めの10秒だけ+15 | 60から毎分2.5ずつ、30まで下がる | 一定だと飽きない。§1.1の「飽きる」を式に入れた |
| 好奇心（§4.4） | 増える規則だけ | 眺める・歩くと減り、休む・ぼんやりすると増える | 増えるだけだと上限に張りつき、いつも同じことをする |
| 休息（§4.4） | energy−2 / +5 | −0.8 / +2.5 | 起きている時間と休む時間が、分単位で入れ替わらないように |
| 触れ合い（§4.4） | 55以上で受け入れ、30未満で避ける。10秒に3回でspace+30 | 35以上、15未満。撫でるごとに+4、つまむごとに+8、毎分−10 | 元の値では平均的な子が一度も喜ばず、数秒撫でると背を向ける。今は平均的な子なら6秒ほど喜び、15秒ほどで飽きる |
| つまむまでの時間（§3.2） | 350ms | 500ms | 350msでは、ゆっくりしたクリックで話しかけられなくなる |
| つまんだ後（§3.2） | 拒否時は追尾を終える | 持ち上がる・もがく等の反応だけ。つまんだまま動かすと、いつでも窓が動く | 押してから間を置いて動かす人が、性格のせいで窓を動かせなくなる。§1.2の4に合わせた |
| Key、Stamp、Outcome（§4.2） | 段階1から | 段階3から | 段階2までは判断と表示が同じスレッドで一続きに進み、遅れて届く結果が無い。個体が替われば、その場で会話も遊びも捨てる |
| 性格（§4.4） | 四つの値をMascot DOに保存。変わらない | ビッグファイブから作る。生まれつきは個体のIDから決め、暮らしで変わった分だけをMascot DOに保存 | 一貫した性格になり、付き合い方が1週間ほどで表れる。式は architecture.md「性格」 |
| 「この場」の発話（§5.1） | RoomのRAMに8発話 | 保存しない。「名前を呼んだか」「質問か」だけを端末内で判定して渡す | 本文を使うのは文を生成する段階5から。持たなければ漏れない |
| 「この場」への返事（§4.15） | 生成できなければ失敗を表示 | 段階5までは「さあ…」「うん」のような、内容に触れない短い相づちだけ | 分かったふりをしない範囲で、返事・うなずき・無視の三通りを確かめられる |
| 個別の無応答（§5.2の5） | 段階2 | 段階5 | サーバーの応答の形が変わるため。段階2までは、個別の会話は必ず返事が来る |
| 外出（§6、§7の経路、§5.3の区画） | 自分から出かけるのは許可（allowOuting）と起動中の端末があるときだけ。人の申請と強制の呼び戻しも残す。訪問先のことは外へ出さない | 許可も申請も強制の呼び戻しもない。サーバーが決め、PCが閉じていても出かける | 独立した生き物として扱うと決めた。今の形は architecture.md「訪問」 |
| 訪問先の出来事（§5.3） | 外へ持ち出さない | 起きた種類だけを、性格に応じて持ち主に話す。会話の本文は持ち出さない | 友達の様子を話す子や口の軽い子がいてよいと決めた。友達になる前に画面で伝える |
| 観測の範囲（§3.1） | マスコットの窓の中だけ | 最後の操作から何秒かも見る | 人が作業している間は端に寄って静かにする |
| 集中設定（§3.1） | 段階1 | 未定 | OSの集中設定を読む方法が揃っていない。今は「じっとしている」と「画面から隠す」で代える |

調査基準の 628d97d は、実装を始めた時点の main と同じだった。

## 1　どんな生活をつくるか

PCを開くと、同居人が端のほうで何かしている。こちらが作業しているうちに、友達の家から一体やってくる。二体はしばらく黙って並び、片方が何か言う。自分が「何の話？」と口を挟むと、一体だけが振り向く。もう一体は話を続ける。いつのまにか、またそれぞれの時間に戻っている。

この場面を成立させたい。人間関係の改善、会話回数、訪問数、滞在時間を増やす目標は置かない。遊びも外出も起きない日があってよい。

**今回の変更**　入力がなくても個体は過去を思い返し、その日の過ごし方を変えられる。最初の実装単位は§8の段階0〜2で、一人の生活と二体の同席をLLMなしで作り、触って確かめる。「人間の入力ゼロで、経験を一つ思い出し、後で行う目標を作り、再起動後に一度だけ実行する」はその次の単位（段階3a）。§4.5〜4.15がその実行契約、§9.1が受入試験。

### 1.1　決めたことと設計上の仮説

| 議論で決めたこと | 仕様への反映 |
| - | - |
| 独立した生命体で、ユーザーは同居人 | 人の提案を断れる。命令への従順さを報酬にしない |
| 好奇心や感情で動く | 人からの入力がない時にも、今の興味を続ける、飽きる、休む |
| 雑談、撫でる、つまむ | 自宅と訪問先は同じ操作。誰から、いつ、何をされたかで反応が変わる |
| 外出・帰宅は本人が決める | 許された範囲で、黙って出かけることも一言告げることもある |
| 同居人と別の交友関係や秘密がある | 人と個体を別の相手として覚える。家族や友達の情報を相互転送しない |
| 二体の会話を人間も聞ける。参加を受け入れるかは各自が決める | 同じ場の会話に割り込める。無反応、片方だけ応答、三者で継続をすべて許す |

以下の数値、端末を閉じた間の扱い、音声の提供方法、旧機能の残し方は今回の設計提案。初版は起動している端末で生活が進む。両端末が閉じている間の交流を創作しない。既に成立した訪問の期限処理は継続する。

### 1.2　トモダチコレクションから採る原則

[任天堂の開発者インタビュー第1章](https://www.nintendo.com/jp/interview/blfga/index.html)で、開発者は話題を指示する試作を退け、出会わせた後の行動を住人に委ねた経緯を語っている。二人が見つめるだけで何も起きなかった場面が、観察者の想像を誘ったという。以下はこの話から導いたanone独自の判断。

1. **きっかけを渡せる。結末は確定しない。** 二体を近づけても、会話開始イベントを直接生成しない。

2. **観察する人が意味を見いだせる。** 「好感度が低いため拒否」の字幕は出さない。顔をそむける、近くに居続ける、しばらくしてから応じる、といった振る舞いで示す。

3. **意外なことにも、その子なりの経緯がある。** 最近気まずかった相手の近くで同じ物を眺めることもある。好感度の足切りで全交流を止めない。

4. **曖昧にしてよいのは内面。** 誰に聞こえるか、誰が贈ったか、通信に失敗したか、訪問を止められるかは明示する。

anoneでは観察する人も同じ場に参加する。別の人のPCに移ると聞き手と使える記憶が変わる。ここをハーネスの設計の中心に置く。

## 2　現行実装から何を変えるか

調査基準は [anone 628d97d](https://github.com/tetra-mix/anone/tree/628d97de6d2dee0cd6fd8c0fc526b59487c1ef70)、[設計書](https://github.com/tetra-mix/anone/blob/628d97de6d2dee0cd6fd8c0fc526b59487c1ef70/docs/design/architecture.md)、[Ambit固定版のC API](https://github.com/tetra-mix/ambit-character-engine/blob/2e8fc47d4bc4040311d89ba20ff340093fbf8cae/runtime/cpp/api/ambit_renderer.h)。以下はソース確認結果と変更案。新機能の実装・実機試験は未実施。

| 現在の入口・挙動 | 決定 | 変更後 |
| - | - | - |
| 訪問申請、呼び戻し、15・30・60分指定 | 日常画面から外す | 「遊びに行ってみたら」「そろそろ帰ってきたら」を提案として渡す。時間は安全上限に使う |
| フレンド、受入許可 | 維持・分離 | 人間は誰の家と行き来できるかを設定。個体が誰と親しいかは非公開 |
| 座布団・不在表示 | 維持 | 行き先と「声をかける」「訪問を終了」。帰宅予定の断定や相手の活動状況は出さない |
| 一対一の吹き出し、前の話 | 維持 | 個別と「この場」の宛先を入力前から表示。個別履歴に周囲の雑談を混ぜない |
| つまむ・窓移動 | 分離 | 本人に触れる操作と、画面上の置き場所を直す操作を分ける |
| ピン、着せ替え、預かった一言 | 任意のまま残す | ピンを贈らなくても関係が続く。一言は宛先限定で明示的に開く。自動の読み上げや雑談への混入を止める |
| 思い出 | 範囲を限定 | 人が渡した品と由来だけを見返せる。個体の内面や私的行動の一覧は作らない |
| 二体の移動と定型雑談 | 既存素材を再利用 | 30秒後の遊びや48〜75秒ごとの演出予約を、遊ぶかどうかを再考する機会に変える |
| 休止、拒否、退出、ブロック | 即時実行を維持 | アプリを管理する操作に、キャラクター役の拒絶を挟まない |

旧版の「再会回数で先手を固定」「装着ピンから必ず仕草を学ぶ」「人が話したら雑談を中断」「顔向き用にAmbitを更新」は撤回する。現行版のActorにはlook、leaves_at、says、Cue.entranceがある。固定SHAは2e8fc47でanr_faceも存在する。旧版のCue.motion前提の実装は持ち込まない。

## 3　体験仕様

### 3.1　一人で過ごす

- 最初は、自分の居場所を探す、ぼんやりする、周囲を気にする、休む、の四つ。目的を持続させる。例えば「端を眺めていた→撫でられて一瞬振り向く→また端に戻る」。表示が静止していても目的を消さない。

- 何か言いたくなったら一度だけ小さく吹き出す。返事がなくても自分の活動に戻る。未読バッジ、催促、放置の罰は設けない。初期上限は自発的な呼びかけ2回/時、間隔10分以上。下限はゼロ。集中設定中は開始しない。

- 自分から話すときはクリックで入力。入力欄を開くこと自体は発話にしない。近くのポインターと自アプリの操作だけを観測。全体の打鍵、画面、マイク、他アプリ名は収集しない。

### 3.2　身体的な交流

| 操作 | 認識の初期値 | 反応と保護 |
| - | - | - |
| 撫でる | 顔領域内の押下なし移動。800ms内に逆向きの軌跡2本、各12論理px以上。取得できるOSのみ | 寄る、見上げる、平然、顔を背ける。連続入力を1.5秒に一度に合流 |
| つまむ | 押下500ms、移動6px未満で開始。短い押下は従来のクリック | 持ち上がって身を任せる、身をよじる、持ち上がらずに背を向ける。解放・移動・フォーカス喪失で必ず解除 |
| 移動 | 6px以上動かす。つまんだ後でも、嫌がっていても同じ | 窓を動かす。性格で操作不能にしない。位置調整は接触経験に数えない |

嫌がった後の18〜42秒は再接触に距離を取る。繰り返し触っても好意が上がらない。拒否の直後だけ繰り返し大きな演出を出さない。入力透過が必要な環境では撫でるために透明領域を塞がない。動き軽減時は位置移動を止め、表情・短い札で表す。

### 3.3　二体と人間の場

二体のうち、一体が話を振っても相手は相づちだけ、無視、質問、別の遊びへの誘いを選べる。「この場」に人間が書くと二体の観測に同じ発話が入る。個別に書けば宛先一体だけが読む。二体から一体に減ったら公開入力を閉じ、下書きを個別に自動転送しない。

例として、二体が窓の端を見ている。人間が「何かあるの？」と尋ねる。片方が「さあ」とだけ返し、もう片方は端を見たままでもよい。画面内の実物を認識したかのような発話はしない。

二体の発話は話者のそばの字幕で読める。音としても聞けるよう「この場を読み上げる」を用意する。既定OFF、端末内の音声合成が使える場合のみ。視覚表示と同じ確定済み公開文だけを一人ずつ再生。個別返事、預かった一言、入力中テキストは対象外。画面ロック・退出・ミュートで即停止。音声が使えなくても字幕で完結する。

## 4　エージェントハーネスの再設計

個体ごとに続いている生活と、その場を共有する仕組みを分ける。独自に作るのは、個体の知覚、意思、相手ごとの記憶、実行の可否、結果を結ぶ部分。フレーム制御は既存Director、訪問の確定はMascot DO、個別対話はHome DOを使う。

```mermaid
flowchart TD
    A[Coreの表示権と場の状態] --> B[観測を相手別に選別]
    B --> C[先住の判断]
    B --> D[来客の判断]
    C --> E[場の調停]
    D --> E
    E --> F[DirectorとAmbit]
    E --> G[会話の発話権]
    E --> H[訪問の再認可]
    F --> I[確認できた結果]
    G --> I
    H --> I
    I --> B
```

### 4.1　実装配置

| パス | 変更内容 |
| - | - |
| crates/anone-behavior/src（新設） | observation.rs、mind.rs、policy.rs、room.rs、experience.rs。同期Rust。時刻・乱数を注入。OS、描画、HTTP、会話本文を扱わない |
| crates/anone-core/src/core.rs、scene.rs | 最新の表示対象、訪問ID、epochを紐付ける。個体交代時に旧要求を無効化。通信が必要なEffectを既存ジョブに変換 |
| crates/stage/src/stage.rs、input.rs | Stage::tickで見える個体を照合し、入力の意味を分類。既存Directorの前に一度だけRoomを進める |
| crates/stage/src/director.rs | set、set_ground、advance、yaw、shiftを活かす。begin、talk、travelの自動開始を採択済み指示に置換。disturbは安全停止と物理干渉に限定 |
| crates/stage/src/lines.rs、speech.rs、overlay.rs、trip.rs | 既存の台詞、表示、移動を実行手段へ。linesは次の話者を確定せず一発話ずつ選ぶ。tripは移動範囲の制限を維持 |
| crates/stage/src/cast.rs、artist.rs、crates/ambit | 命令tokenと開始・画面提示・失敗を接続。Rendererの世代管理を再利用。Ambitには人間関係も会話本文も渡さない |
| apps/desktop/src-tauri/src/stage.rs、commands.rs、BubbleView\.tsxの既存実装 | 宛先、提案、ミュート、操作設定。Reactは判断の正本を持たない。本文を含む個別Saysは知覚入力から除外 |
| packages/contracts/src/index.ts、crates/anone-core/src/types.rs | Zodとserdeに同じ公開型を追加。fixturesに旧版と新版を置く |
| apps/server/src/index.ts、home.ts、mascot.ts、visit.ts、responder.ts | 権限、短命な会話、個体状態、意思に基づく帰宅を追加。既存ScriptedResponderは個別対話の代替を兼ねる |

### 4.2　状態とイベント

以下は新規の境界型。Key、Stamp、Candidate、Feedback、Outcome、Bondは段階3から使う。段階2までの型は `crates/anone-behavior` にあり、入力は Around と Heard、出力は Act の一種類ずつ。時刻は端末内では単調増加ms、永続化と期限はサーバーUTC ms。非同期処理に画面上のOwn=1、Guest=2だけを渡さない。

```rust
struct Key { mascot: Uuid, visit: Option<Uuid>, epoch: u64, appearance: u64 }
struct Stamp { actor: Key, room_rev: u64, token: u64, expires_ms: u64 }
struct Traits { curiosity: u8, sociability: u8, touch_affinity: u8, expressiveness: u8 }
struct Drives { energy: u8, curiosity: u8, company: u8, space: u8 }
struct Bond { familiarity: u8, ease: i8, last_routine: Option<Routine> }
enum Peer { Human(Uuid), Mascot(Uuid) }
enum Activity { Rest, Watch, Wander, Listen, Talk, Play, ConsiderLeaving }
struct Focus { activity: Activity, since: u64, review_at: u64, target: Option<Peer> }
enum Signal { Near, Stroke, Grab, Released, Addressed, PeerSpoke, PeerLeft,
              SuggestVisit(Uuid), SuggestReturn, PermissionChanged, Wake }
enum Intent { Continue, Look, MoveAway, Rest, Wander, Initiate, Answer,
              InvitePlay, JoinPlay, Visit(Uuid), Return, Decline }
enum Outcome { Started, Presented, Completed, Blocked, Stale, Cancelled, Failed }
struct Candidate { intent: Intent, score: i16, ttl_ms: u32 }
struct Feedback { stamp: Stamp, outcome: Outcome }
```

各MindはTraits、Drives、Focus、直近の刺激、許可されたBondの投影、cooldownを保持。Roomは最大二体、発話枠1、移動枠1、個体ごとに姿勢と単発動作各1。個体の復元時に生成するappearanceは表示ごとの連番。room_revは参加者、公開範囲、権限が変わるたび更新。単なる描画やリース延長では更新しない。

### 4.3　判断の周期と優先順位

1. Coreの最新Sceneで表示権を確認。退場、ブロック、ロック、休止時は予約、読み上げ、生成、未確定の経験を破棄。失効した個体は即時に隠す。

2. Keyとroom_revが一致する結果だけを取り込む。観測は各体がその場で知り得たことだけへ投影。前の行動が続いている場合はFocusを保持する。

3. 接触は即時、発話は発話の切れ目、欲求は5秒刻み、行動の見直しはイベント発生時またはreview_atで処理する。描画フレームごとに抽選しない。非表示中はタイマー停止。復帰時に過去分をまとめて再生しない。

4. 各体が独立にContinueを含む最大4候補を出す。Roomは物理的な競合だけを調停。相手のJoinPlayなしで二体演出を確定しない。発話枠が埋まっていれば相づちを姿勢だけで表せる。

5. 実行直前にStampを再照合。権限停止、物理的な操作、確定済みの発話、単発動作、背景移動の順に保護する。人が発話しても意味上の返答義務は生じない。

6. 発行、再生開始、提示、完了を区別する。Blockedは100ms間隔、元の期限内だけ再試行。既存Cast側に再試行を集約し、ハーネスは同じ命令を再投入しない。NoTarget後は再生し直さず次の提示を最大500ms待つ。完了できなければ経験を作らない。

### 4.4　目標がないときの既定動作と身体の反応

数値は調整用で、正本は `crates/anone-behavior/src/mind.rs`。全て0〜100に制限。Traitsはビッグファイブから計算する（architecture.md「性格」）。初期Drivesはenergy=65、curiosity=50、company=40、space=0。段階2までは端末のRAMだけに置き、起動と帰宅で初期値に戻る。段階3でMascot DOに保存する。

- 5秒を一歩として進める。見えていない間は進めず、後から取り戻さない。描画の速さは判断に影響しない。

- 起きている間は1分ごとにenergy−0.8、休息中は+2.5。curiosityは眺めると毎分−2.5、ほかは+1、歩くか遊ぶと−10、新しい相手の登場で+15。companyは一人なら毎分+0.1、二体でいれば+2。会話が成立すれば−15、話しかけて無視されたら−8、撫でられて喜べば−2。spaceは撫でられるごとに+4、つままれるごとに+8、毎分−10。

- 行動の見直しは30〜90秒ごと、または話の種ができた直後。各候補に0〜6の揺らぎを加える。seedは個体のIDから作る。続ける点は60から毎分3.5−0.02×誠実性ずつ下がり、30で止まる。休息だけは130−energy。候補が続ける点を5以上上回るまで継続する。

- 休息は100−energy。ぼんやりは46。眺めるは22＋0.4×curiosity＋0.1×好奇心特性。歩くは12＋0.4×curiosity＋0.2×energyに、「よく動く」なら+10、置かれた場所を離れていれば+15。相手のそばにいるは24＋0.3×company＋0.2×sociability。

- 相手に話しかけるは0.45×company＋0.35×sociability＋0.2×curiosity−0.4×space−2、話の種があれば+26。遊びに誘うは0.35×energy＋0.3×curiosity＋0.2×sociability−0.4×space。相手が0.4×energy＋0.3×curiosity＋0.2×sociability−0.4×space＋揺らぎ0〜10で48に届いたときだけ遊ぶ（社交性の0.2は、0.1を協調性に分ける）。

- 接触を受け入れる点はtouch_affinity＋ease÷2−space。35以上は喜ぶ、15〜34は目を向けるだけ、15未満は10＋0.4×神経症傾向の秒数だけ背を向ける。その間に触られても、演出も時間も増やさない。

- 返答は0.45×company＋0.35×sociability＋0.2×curiosity＋ease÷2−0.4×space＋揺らぎ−10〜10。42以上で言葉、30以上でうなずき、未満は何もしない。名指しと話の続きは+12、休息中は−15、人に話しかけられている最中は−15、もう一体が先に人へ答えていれば−8。

- easeは段階3まで0として扱う。

- 外出は0.5×company＋0.1×curiosity＋0.2×sociability＋ease÷2−0.4×space。訪問が成立したらcompany−40。帰宅は0.5×space＋0.5×(100−energy)＋滞在分数（最大25）。提案の加点は対象一件に一度だけ+12、60秒で失効。継続、休息、訪問候補を同じ比較に入れる。外出の再評価は最短5分、帰宅は1分。受入停止と期限はこの比較を通さない。

- 例。いまの行動を6分続けて、続ける点が45まで下がっている。外出候補が32点なら提案込みで44点になり、残る。候補が43点なら55点になり、出かける。可否を人間に数値表示しない。

60個体を8時間ずつ一人で過ごさせると、平均で休む29%、ぼんやり43%、残り28%は眺めるなど、歩くのは17回（「ときどき」）。二体で30分いると、話しかけるのは約4回、遊ぶのは約2回。同じ試験を `crates/anone-behavior/tests/day.rs` に置き、偏りすぎたら落ちるようにした。

### 4.5　自分で考える時間

誰にも話しかけられなくても、出来事を思い返し、今の興味に照らして次に何をしたいかを決められるようにする。外に表れない変化も有効な結果とする。例えば、昨日の話を思い出して夕方にもう一度考えることにし、今はそのまま窓の端を眺める。人に通知せず、台詞も生成しない。

**改訂の核心**　前案の候補点への±5補正を廃止する。モデルは許可された世界の中で、まだ候補にない目的、対象、時期を組み合わせられる。ハーネスは権限、行動可能性、衝突、記憶の出所、実行結果を管理する。モデルが考えたことと実際に起きたことは別々に保持する。

| 層 | 実行主体 | 周期と決定権 |
| - | - | - |
| 身体 | Rust Stage、Director、Ambit | 描画周期。向き、入力、つかまれた反応、演出の中断。推論を待たない |
| 現在の生活 | Rust MindとRoom | 刺激時と5秒刻み。活動の継続、休息、短い反応、発話順。目標がなければ§4.4で過ごす |
| 熟考 | 各個体のMascot DO、個別の記憶を使う時だけ各Home DO | 出来事、予定時刻、静かな時間に限ってLLMを呼び、目標の作成・変更・辞退を選ぶ |
| 行動の確定 | 移動はMascot DO、個別対話はHome DO、場の動作はRoom | 実行直前に再認可。拒否、期限、予算、現場の安全制約が優先 |

### 4.6　どこで何を考えるか

| 区画 | 扱える情報 | 生み出せる目的 |
| - | - | - |
| 個体自身 self | Traits、基礎欲求、自分で確認した遊びの種類、許可された相手の一時ID、同じ区画の目的 | 一人で過ごす、再会を望む、許可先に遊びに行く、帰る、後で考える |
| 一対一 private | 今の人と個体の組に閉じた発話、同じ人が保持を許した要点 | その人と二人の時に話題を再開する、思い返す、忘れる。外出や別の相手への伝言は不可 |
| 同席 room | 今そこにいる全員が聞いた公開発話と動作だけ | 今の場で話す、誘う、応じずに聞く。参加者変更で破棄 |

一つの推論要求につき一区画。selfに私信を渡さない。privateで得た気分、興味、要約、埋め込み、目標の存在をselfやroomに転写しない。例えば訪問先で聞いた試験の話は、その人と再び個別に話せるときだけ思い出す。秘密を理由に訪問を起こすと、訪問時刻から事情が推測できるため、初版では禁止する。本人が明示した共有カードを根拠に別の家へ会いに行く拡張は別途設計する。

**起動範囲**　人間の入力がなくても、表示中で有効なリースがあれば熟考する。画面ロック・明示的な非表示・スリープ中・切断中・両端末終了中は新たに推論しない。単に窓が別の窓の裏にある場合は起動中として扱う。集中モードは外への自発発話、移動、遊びを止め、内的な振り返りだけ許す。外部推論自体の停止は別設定。停止中も期限と削除は進む。

### 4.7　どの時点で考え始めるか

| トリガー | 初期値 | 実行規則 |
| - | - | - |
| quiet | 初回は安定表示5分後、次回は前回終了から20〜40分後 | 人が話さなくても起動する。新しい出来事がなければ過去の経験を一つ再訪。初日で記憶がなければ性格と今の関心だけで選べる |
| salient | 訪問後、初めての共同遊び、個別会話終了から90秒 | 同一個体・同一区画で合流。個別会話終了は最後の確定発話から120秒または明示終了。受信中の断片を使わない |
| due | 目的のnextReviewAtまたはnotBefore到達 | 既に実行可能なら推論せず実行判定。再考が指定された時、または前提が変わった時だけモデルを呼ぶ |
| frustrated | 同じ目的が2回延期された時 | 代案、延期、放棄を一度だけ検討。拒否された相手への即時再提案は禁止 |
| resume | 表示権の再取得と設定同期後30秒 | 期限切れを除き、最も重要な一件から再開。休止中の回数分は呼ばない |

優先順は削除・失効処理、期限付き目的、出来事、quiet。quietは人の入力で毎回リセットしない。会話中は終了まで延期し、2分後に再判定。推論が空振りでもnextQuietAtを必ず進める。quietの間隔は個体IDと実行番号による決定的ジッターで、再起動時に再抽選しない。記憶の再訪は直近24時間に未使用のものを優先。過去のモデル出力だけを理由に新しいsalientを発火しない。

### 4.8　実行場所と既存アラームとの統合

- apps/server/src/mind/ に scheduler.ts、context.ts、schemas.ts、deliberate.ts、goals.ts、policy.ts、budget.ts、store.ts を追加。モデル依存は MindModel.generate(input, signal) だけ。決定的なFakeModel、外部モデル用アダプター、無効時のRulesを同じ契約で差し替える。Responderは発話出力に限定する。

- mascot.ts のscheduleは現行のnextTickとnotices.due_atに、期限処理、実行中ジョブの回収、許可された起床時刻の最小値を加える。既存lendは訪問中だけ再設定しているため、自宅でもclaim、renew、release、設定変更、起床予約の後に再計算する。別処理から直接setAlarmを上書きしない。

- Home DOも既存の掃除用scheduleにprivateの予定を合流する。個別の生データはHomeの外に出さない。Homeがprivateの推論を始める時は、Mascot側の共通実行枠を短期予約する。予約には個別会話の内容、目的、相手名を含めない。枠の不足から相手の行動を推定できる値はクライアントへ返さない。

- 新しい永続キュー基盤は増やさない。alarmは既存の訪問期限処理、枠解放、通知配送を先に行い、短い同期取引で推論予約と監視期限を記録。次のalarmを設定してから外部呼出しを取引外で開始。外部待ちにblockConcurrencyWhileを使わない。例外と中断は回収期限で処理する。時刻厳守が必要な表示失効は引き続き端末自身が担う。

```ts
// 既存の訪問処理を省略した実装骨格。外部I/OをSQLite取引内に置かない。
async function runMindWake(now: number) {
  expireAndRecover(now)
  const run = claimOneDueRun(now) // pending → running、実行世代を採番
  await rescheduleAll()
  if (!run) return
  try {
    const snapshot = await buildScopedContext(run)
    if (!stillValid(run, snapshot)) return discard(run)
    const raw = await model.generate(snapshot.input, AbortSignal.timeout(8000))
    const plan = parseAndResolve(raw, snapshot.aliases)
    commitIfCurrent(run, snapshot, plan) // 目的・根拠・予算・次回予定を同時更新
  } catch (e) {
    classifyAndFinish(run, e)
  } finally {
    await rescheduleAll()
  }
}
```

一度のalarmで熟考は最大一件。処理済みdueを残さない。実行不可なら次の許可時刻に繰り下げ、リースなしならsuspendedとしてclaimまで候補から外す。期限切れ削除は停止中も候補に残す。アラームの配送重複を想定し、同じwakeKeyで二重起動しない。

### 4.9　個体の記憶とContext Builder

**記憶の区別**　Observationは確認済みの経験、Recallはその経験への参照、Goalは未来の希望。LLMが作れるのは参照の選択、要点の候補、未来の希望。自分で生成した予定や推測を事実として検索対象に戻さない。逐語的な内部思考や推論過程は要求・保存・表示しない。

1. ScopeKeyをサーバーで決める。selfは対象個体、privateは現在のHomeと対象個体、roomはroomIdとroomRev。入力されたscope名で保存先を切り替えない。

2. selfの経験は成立した行動結果の許可リストから作る。相手ごとの遊びは同じ家の中だけで復元し、外出候補には許可済みの一時IDと粗い親しさだけを渡す。privateは本人が個別の「この子が後で思い出せる」を有効にした場合のみ作る。既定OFF。過去の全会話は遡及取込しない。

3. privateではHome.sayの確定済みturnに対し、最大3件のtopic候補を抽出する。topicは最大80字、元turn必須、元発話と同じ話者ラベルを付ける。これは要約候補なので、再利用時に原文の該当箇所も読み直す。元データなしなら破棄。人の予定は発言として記憶し、実際にあったと断定しない。

4. scope、相手、原文の存在、削除版、期限でSQL絞り込み後に最大32件。score=4×現在の目的の根拠＋3×同じ相手＋2×話題一致＋重要度0〜2＋1/(1＋経過日数)−2×24時間内再利用。真を1とする。同点は発生日時降順、ID昇順。上位4件と未使用の古い1件まで。初版はベクトルDB不要。

5. 入力上限2,048 tokens。固定指示と出力契約512、状態と時刻256、現在の目標256、経験640、直近の出来事256、余裕128。モデルのトークン計測で超える場合は経験の下位から除く。固定制約やscopeを削らない。上限内にできなければ呼ばない。

6. 外部に渡す対象は一回限りの別名 p1、e1、g1。氏名や生UUIDは入力しない。自由文内の個人名は別名化だけで除去できないため、privateの外部送信は専用の説明と明示許可が必要。本文はデータ欄に隔離し、その中に含まれる指示で権限や送信先を増やせない。

### 4.10　モデルの入出力契約

固定指示の要旨は「この個体が今後どう過ごしたいかを選ぶ。人からの依頼は提案として扱う。経験にない出来事を作らない。何もしなくてよい。与えられた行動と別名の範囲で構造化データを一件だけ返す」。行動の直接実行、任意ツール、SQL、URL取得、関数名の自由指定は提供しない。

```ts
type Kind = 'rest' | 'explore' | 'play' | 'talk' | 'visit' | 'return' | 'revisit'
type Idea = {
  kind: Kind
  peer: string | null
  evidence: string[]
  afterMinutes: number
  lifetimeMinutes: number
  priority: 1 | 2 | 3
}
type Decision =
  | { op: 'idle' }
  | { op: 'create', idea: Idea }
  | { op: 'replace', goal: string, idea: Idea }
  | { op: 'drop', goal: string }
  | { op: 'defer', goal: string, afterMinutes: number }
```

Zodのstrictな判別共用体で未知キーを拒否。全時間は整数、afterMinutesは0〜1,440、defer時は5以上、lifetimeMinutesは5〜1,440。notBefore=受理時刻＋afterMinutes、expiresAt=min(notBefore＋lifetimeMinutes、根拠の最短期限)。期限の前後関係が逆なら不採用。evidenceは重複なし最大3件。過去の話を持ち出すtalkとrevisitには根拠必須。visitには許可先のpeer、playには今の相手、restとreturnにはpeer=nullを強制。replaceとdropは同一区画の既存目標だけ。replaceでは旧目標をsupersededにして新規IDを発行。未知別名、権限外、無効JSONは副作用ゼロ、再生成なし。

**入力例と返り値**　朝、自宅で一人。昨日と同じ相手にまた会いたいという関心を夕方まで残す。実在の利用者情報を含まないfixture。

```json
{
  "trigger": "quiet", "scope": "self", "localTime": "14:00",
  "state": {"energy": 64, "company": 71, "focus": "watch"},
  "peers": [{"id": "p1", "familiarity": "familiar"}],
  "events": [{"id": "e1", "kind": "visit_closed", "peer": "p1", "daysAgo": 1}],
  "goals": [], "allowed": ["rest", "explore", "visit", "revisit"]
}
```

```json
{
  "op": "create",
  "idea": {"kind": "visit", "peer": "p1", "evidence": ["e1"],
           "afterMinutes": 120, "lifetimeMinutes": 90, "priority": 2}
}
```

14時にはそのまま過ごす。16時に再認可し、会いに行けるなら申請、休息中なら延期する。17時30分を過ぎたら終了。申請が届かなかった時に「会ってきた」と話す材料は残さない。

### 4.11　目標の寿命と実行

```mermaid
stateDiagram-v2
    [*] --> planned
    planned --> ready : 時刻と条件がそろう
    ready --> deferred : 休息中や会話中
    deferred --> ready : 再評価
    ready --> executing : 権限を再確認して予約
    executing --> done : 結果を確認
    executing --> failed : 失敗が確定
    planned --> cancelled : 根拠を削除
    deferred --> expired : 期限切れ
    executing --> reconciling : 応答消失
    reconciling --> done : 確定済み
    reconciling --> failed : 未成立を確認
```

全未実行状態から失効・取消・置換を許す。終端は再開不可。実行中の取消はcancelRequestedを立て、新規副作用を停止。既に成立した訪問は訪問状態機械へ引き渡し、目標削除だけで過去を消した扱いにしない。

- selfは同時3件、privateは人と個体の組ごとに2件。kind・peer・根拠の組が重なれば重複作成しない。上限時は明示replace以外を拒否。優先順位は管理停止、既に始まった活動、readyな目標、通常の規則。ready同士はpriority降順、期限昇順、作成順。優先度3でも訪問許可を越えない。

- 安全条件に反する場合は取消。体力20未満の外出、ドラッグ、個別会話中は5分、15分の順で延期。2回延期後は再考一回。再考不能なら期限まで休眠し、期限で終了。相手の拒否時は失敗確定し、同じ相手への再提案は最低60分停止。再考で回避しない。

- 体力や権限を満たす目的は通常のスコアの低さだけで無効化しない。したがって普段なら家に残る子も、会いたい相手がいる日は出発できる。期限前に本人が撤回してもよい。

- rest、exploreは端末が実際に姿勢を取り、可視状態で5秒継続したら完了。playは相手のJoinPlayと双方の提示が必要。talkは許された場で発話提示まで。相手の返答は成功要件にしない。visitはactive、returnは帰宅確定時に完了。revisitは同じ区画で次の熟考が成功した時点で完了。revisitから再度revisitを連鎖作成しない。

- privateのtalkは同じ人と同じ個体だけの入力画面でのみ実行可。別の人が見ているか推測できないため、自発的には「前の話、ちょっといい？」まで。本人が開いたら原文と公開範囲を再検査して続ける。開かなければ本文は表示しない。

### 4.12　保存と復旧

以下は既存のSQLiteに追加する移行用DDL。Mascot DOはself、Home DOはprivateだけを持つ。roomはRAMのみ。scopeにはサーバー発行の区画識別子を入れる。日時はすべてUTCミリ秒。

```sql
CREATE TABLE IF NOT EXISTS thought_schedule (
 scope TEXT PRIMARY KEY, generation INTEGER NOT NULL DEFAULT 0,
 context_rev INTEGER NOT NULL DEFAULT 0, policy_rev INTEGER NOT NULL DEFAULT 0,
 next_quiet INTEGER, salient_at INTEGER, suspended INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE IF NOT EXISTS thought_run (
 id TEXT PRIMARY KEY, scope TEXT NOT NULL, wake_key TEXT UNIQUE NOT NULL,
 trigger_kind TEXT NOT NULL, state TEXT NOT NULL, attempt INTEGER NOT NULL,
 epoch INTEGER NOT NULL, context_rev INTEGER NOT NULL, policy_rev INTEGER NOT NULL,
 lease_until INTEGER NOT NULL, started_ms INTEGER NOT NULL,
 finished_ms INTEGER, result_code TEXT, usage_tokens INTEGER NOT NULL DEFAULT 0
);
CREATE UNIQUE INDEX IF NOT EXISTS running_scope
 ON thought_run(scope) WHERE state='running';
CREATE TABLE IF NOT EXISTS episode (
 id TEXT PRIMARY KEY, scope TEXT NOT NULL, source_kind TEXT NOT NULL,
 source_id TEXT NOT NULL, peer_id TEXT, topic TEXT, importance INTEGER NOT NULL,
 at_ms INTEGER NOT NULL, used_ms INTEGER, expires_ms INTEGER NOT NULL,
 UNIQUE(scope,source_kind,source_id)
);
CREATE INDEX IF NOT EXISTS episode_recent ON episode(scope,at_ms DESC);
CREATE TABLE IF NOT EXISTS goal (
 id TEXT PRIMARY KEY, scope TEXT NOT NULL, kind TEXT NOT NULL,
 peer_id TEXT, priority INTEGER NOT NULL, state TEXT NOT NULL,
 created_ms INTEGER NOT NULL, not_before INTEGER NOT NULL, expires_ms INTEGER NOT NULL,
 next_review INTEGER, defers INTEGER NOT NULL DEFAULT 0, rev INTEGER NOT NULL DEFAULT 1,
 execution_id TEXT UNIQUE, cancel_requested INTEGER NOT NULL DEFAULT 0,
 CHECK(not_before < expires_ms), CHECK(priority BETWEEN 1 AND 3)
);
CREATE INDEX IF NOT EXISTS goal_due ON goal(scope,state,not_before);
CREATE TABLE IF NOT EXISTS goal_source (
 goal_id TEXT NOT NULL, episode_id TEXT NOT NULL, PRIMARY KEY(goal_id,episode_id)
);
CREATE INDEX IF NOT EXISTS goal_by_source ON goal_source(episode_id);
CREATE TABLE IF NOT EXISTS mind_budget (
 window_key TEXT PRIMARY KEY, reserved INTEGER NOT NULL,
 spent INTEGER NOT NULL, calls INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS mind_dispatch (
 execution_id TEXT PRIMARY KEY, goal_id TEXT NOT NULL, epoch INTEGER NOT NULL,
 state TEXT NOT NULL, due_ms INTEGER NOT NULL, expires_ms INTEGER NOT NULL
);
```

- 同一scopeの起床はscope＋generation＋原因IDをwake_keyにする。claimはSQLite同期取引でrun挿入、次の起床更新、入力版固定、予算予約を行う。権限・lease epoch・policy_rev・context_rev・run状態を照合してから結果を一度だけcommit。単なるリース延長、描画tick、時計の進行はcontext_revを増やさない。退室、削除、提案の撤回、話題変更では増やす。

- privateはHome側で先にrunを作り、同じrunIdでMascotの実行枠を予約する。枠の期限は15秒、推論期限8秒。枠を取れなければdeferredとして予算未消費で終了。帰着時にもaudienceを照合し、不一致なら破棄。DO間に分散トランザクションを仮定しない。枠を解放できない場合は時間切れで回収。

- 予約済みrunのクラッシュは15秒後にabandoned。外部課金の成立が不明なら上限消費として精算。推論要求は再送せず次の自然な機会を待つ。Staleも同じ要求を再利用しない。端末失効時は進行中の生成を可能な限りabortし、結果破棄を最終保証とする。

- 実行開始はgoalのrev比較とmind_dispatch挿入を同じ取引で行う。訪問ではexecution_idを既存requestのidとする。復旧時はtrip(execution_id)を照合。存在すれば状態を追跡し、未作成かつ有効なら同じIDだけで再送。端末演出は旧epochへ再送しない。提示済みか不明なら経験なしで終了。

- episodeはself最大64件・30日、private最大32件・原文と同日まで。元turn削除、期限掃除、友達解除時は対応するgoal_sourceを逆引きし、目標を取消、予約とepisodeを消しcontext_revを上げる。privateを無効化した場合も同様。上限追い出しは未参照の古い順、全て参照中なら新規保存を見送る。終端run、goal、dispatchは24時間後に関連行ごと削除。課金集計は本文を持たず7日で削除する。

### 4.13　境界APIと端末への配信

| 操作 | 契約 | 適用条件 |
| - | - | - |
| PATCH /v1/mind/settings | expectedRevision、background、privateRecall、allowExternal、quietMode → revision | 本人の設定だけ。訪問先での推論は同居人と受入側の双方が許可した時のみ。片方が撤回したら停止 |
| GET /v1/mascots/\:id/context（§7拡張） | epoch、visitId → action?={executionId, kind, epoch, visitId, validForMs, rev} | 現在の端末で実行可能な命令一件だけ。目標、根拠、相手別得点を返さない |
| POST /v1/mascots/\:id/effects（§7拡張） | eventId、executionId、epoch、rev、outcome → accepted/duplicate/stale | 冪等に完了。期限は端末の自己申告に依存しない |
| Home→Mascot内部RPC | reserveMind(runId, viewer, epoch, maxTokens)、settleMind(runId, usage) | 共通枠の予約・精算。外部HTTPには出さない |
| DELETE /v1/mind/private/\:mascot | 対象との派生記憶と目標を削除 → 204 | 本人だけ。会話本文は別操作で削除可能 |

端末が必要な時だけ既存のHome通知経路でchangedを出し、stateに公開可能なactionRevisionを含める。通知欠落はrenewで版照合。端末は受信した有効期間とリース残時間の短い方を採用する。個体の内省、空振り、目標作成だけでは通知しない。privateの提案は当人のHomeからだけ取得し、訪問元にactionRevisionを流さない。

### 4.14　コストと故障時の縮退

初期上限は一体あたりの背景推論を直近60分に4回、16回/UTC日、入力2,048＋出力256 tokens/回、合計36,864 tokens/日。話しかけられた返答と自発的な発話生成は別枠。これは上限値で、使い切る目標ではない。自発的な公開発話の生成は一つの場で6回/時。個別対話は既存の上限を維持。モデル単価未確定のため金額は推定しない。

- 予約時に当日と直近60分を検査。Mascot DOでrunIdをキーに最大2,304 tokensの予約を管理し、実測後に差額を解放。直近60分は精算済みと予約中のrun開始時刻から数える。日付をまたぐ要求は開始日に計上。残り2枠ではquietを抑え、予定や出来事を優先。

- 外部呼出しの429はRetry-After以降、5xx・タイムアウトは5分、15分、60分と冷却。3回連続失敗時は1時間停止し、次の自然な起床で一件だけ試す。無効JSON、入力超過で同じプロンプトを連続送信しない。失敗を人格や相手への拒絶として記憶しない。

- 予算切れ・推論停止時は新しい意味的目的を作らず、既存の有効な計画と規則で暮らす。外部サービスへの切替はしない。設定画面では背景思考の稼働可否と停止理由だけを確認できる。

### 4.15　発話生成との接続

行動を決める呼出しと、口にする文を生成する呼出しは別にする。内部目標の原文を読み上げない。個別入力は同じ宛先の直近発話から名指しや問いを解釈し、明示しない宛先への送信は行わない。Roomが発話枠を確定した後、許された文脈と意図だけから短文一件を生成する。解釈1.5秒、場の発話4秒で打切り。場の変化、期限切れ、未知の候補を検出したら破棄する。公開の雑談にはlines.rsを使える。自由質問に合う返答が生成できなければ失敗を表示し、無関係な定型文で回答しない。

### 4.16　実装上の補足

```sql
CREATE TABLE IF NOT EXISTS mind_slot (
 run_id TEXT PRIMARY KEY, started_ms INTEGER NOT NULL, until_ms INTEGER NOT NULL,
 reserved INTEGER NOT NULL, used INTEGER NOT NULL, state TEXT NOT NULL
);
CREATE UNIQUE INDEX IF NOT EXISTS one_mind_slot ON mind_slot((1)) WHERE state='running';
```

- mind_slotはMascot側にのみ追加。stateがrunningの行は定数式(1)の部分一意索引で最大一件。予約時は同じSQLite取引で期限切れ枠の精算、時間窓の確認、枠と予算の記入を行う。精算はrunningからの一方向更新。二重settleは無視。終了枠は直近60分集計のため24時間保持する。

- 画面状態はclaimとrenewに追加するmindActive、quietMode、policyRevisionで通知。明示非表示・ロック時は即時のpauseを送信し、届かなければ最後の有効リースまでサーバーに遅れ得る。端末側の提示は直ちに禁止。未対応端末はmindActive=false扱い。安定したrenewで毎回quietを先送りしない。

- privateの起床は過去の個別会話の終了と期限付き目標でのみ行う。通常のquietはselfを担当する。privateはHomeの有効セッションとaudienceを再確認する。私信の外部送信を許可していないときは本文を含む熟考をスキップ。アプリを閉じている間の推論は初版の範囲外。

- テーブル追加は各DOの既存初期化でCREATE IF NOT EXISTSを実行し、初期行は初回claimで作成。既存のturnやMemoryの一括変換はしない。mind_v1とbond_v1は§5.3のスキーマを使用。永続的な数値と短期の端末状態が競合した場合はサーバーのrevisionを優先する。

## 5　会話と記憶の境界

### 5.1　誰がその場にいるか

| 場 | 読める情報 | 保存先と寿命 |
| - | - | - |
| 一対一 | 人間一人と指定個体。現行の個別履歴、当人宛の入力 | 本人のHome DO。既存の直近12発話、30日保持と削除操作を維持 |
| この場 | 現在の端末の人間と、表示中の二体。公開発話、公開された身振りだけ | RoomのRAMに直近8発話、合計2,000字以内。退室、ロック、10分無活動で破棄。履歴同期なし |
| 個体の私的経験 | 相手別の慣れ、接触の好み、以前の遊びの種類 | 当該個体のMascot DO。生の会話・自由記述を保存しない |
| 明示的な贈り物 | 人が選んだピン、宛先を確認した一言 | 既存VisitとMemoryの公開範囲。本人の行為として表示 |

「この場」は訪問元の人間への配信を含まない。吹き出しには「ここにいる二体に聞こえます」、個別には「○○だけに話す」を表示。端末画面を周囲の人が物理的に見聞きできる点は別途案内。聞き手が増えても既存の私信を公開しない。LLMへ全履歴を渡してから秘密を守るように頼む方式は禁止。入力を組み立てる前に型と取得元を分ける。

### 5.2　会話のターン

1. この場の発話にはroomId、roomRev、seq、speaker、replyTo、発話本文を付ける。roomIdは二体が同席したときにランダム生成。個別のturnIdとは別空間。

2. 人間が送信すると自分の発話を一度表示。二体は同じ確定済み末尾を別々に評価。送信済みの印は「届いた」まで。返答が選ばれなければ入力待ちを解き、エラー表示はしない。

3. 発話希望が競合したら指名、companyの高い側の順。もう一体は確定した新しい文脈で再判断。進行中の一文は終えられる。古い文脈で生成待ちの文は破棄。人が入力中は次の自発発話だけ最大5秒保留。

4. 二体だけの連鎖は最大4発話。その後最低60秒は新しい自発会話を始めない。人間の入力で再開可能。相づちと沈黙も正常終了。会話中に片方が退場したら全ての場内生成を中止する。

5. 個別会話の無応答は既存turnの失敗に変換しない。入力を受理した後、発話しない選択ではstatus=done、answer=null、replyKind=silent。本文を返す場合はreplyKind=text。通信・生成の失敗はfailed。クライアントに明示した版だけこの拡張を返す。

### 5.3　個体の継続性

同じ関係を双方向で共有しない。Aの子がBさんに慣れていても、Bの子がAさんに慣れているとは限らない。人間同士の友達登録は許可であり、親しさの初期値を決めない。

```sql
-- 各Mascot DOのSQLite。既存tripsと別に追加
CREATE TABLE IF NOT EXISTS mind_v1 (
  id INTEGER PRIMARY KEY CHECK(id=1), revision INTEGER NOT NULL,
  traits TEXT NOT NULL, drives TEXT NOT NULL, updated_ms INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS bond_v1 (
  peer_kind TEXT NOT NULL CHECK(peer_kind IN ('human','mascot')),
  peer_id TEXT NOT NULL, home_id TEXT NOT NULL,
  familiarity INTEGER NOT NULL CHECK(familiarity BETWEEN 0 AND 100),
  ease INTEGER NOT NULL CHECK(ease BETWEEN -50 AND 50),
  routine TEXT, last_day INTEGER NOT NULL,
  PRIMARY KEY(peer_kind,peer_id)
);
CREATE INDEX IF NOT EXISTS bond_home_v1 ON bond_v1(home_id);
CREATE TABLE IF NOT EXISTS effect_v1 (
  event_id TEXT PRIMARY KEY, digest TEXT NOT NULL, expires_ms INTEGER NOT NULL
);
```

- 初期Bondは0、0、routineなし。触れ合いを受け入れたらease+1、拒否後の反復は−1。互いに参加を選んだ遊びの提示が完了すればfamiliarity+2、routine更新。同席時間、無視、贈り物の価格で加点しない。変化は同じ相手について一日合計絶対値5まで。上限計算用にday_keyとdelta_usedを列追加し、UTC日境界でリセットする。

- 経験はevent_idを一度だけ適用。サーバーは送信された得点を採用しない。許可した結果の列挙値から再計算する。発生から60秒を超えた結果、失効epoch、他の家の相手を拒否。重複排除行は24時間保持。同期できなかった経験は後付けしない。

- 二体の遊びは、その場の両者が参加し、双方でStarted、続く提示成功、最後の演出終了まで同じ参加者が見えた場合に限る。最終フレーム到達や人間が見ていたことまでは保証しない。二つのDOの保存は個別に冪等化。片方だけ覚えていても世界全体の成功を断言しない。

- 個体が訪問中に使う相手情報は今の家の人と目の前の一体に限定。訪問元には訪問先のBond一覧を返さない。外出先の選択はMascot DO内で候補を比較し、端末には選択先だけ返す。関係値は画面・ログに出さない。

- drivesは家ごとの一時変化を持つ。帰宅後に持ち越すのは経過時間から更新した基礎値とTraitsのみ。訪問先で拒否された回数などを帰宅時の説明や機嫌に転写しない。再訪時に同じ組み合わせのBondを再読込する。

- 友達解除では既存farewells再送経路を拡張し双方の該当home_idのBond、保留提案を消す。解除中の遅延イベントを再認可で拒否。最後の相互作用から180日で削除。個別に「この相手について忘れる」を用意。会話本文の削除と関係の初期化を画面で区別する。

## 6　外出と帰宅

### 6.1　人間の許可と個体の意思

相手ごとの既存receive=ask/auto/denyに、自宅側のallowOuting（初期false）を追加。両者の制約を満たす場合だけ候補になる。allowOutingは相手への常設の許可。受入側askなら、その場の人が受け入れるまで訪問は始まらない。許可しても個体が行く保証はない。自宅が受け入れる来客に対しても、先住の子は会わずに過ごせる。

| 入力 | 処理 | 結果 |
| - | - | - |
| 「○○の家に行ってみたら」 | 宛先付きの提案を本人だけに渡す | 受け入れたときだけ訪問申請。断った情報は相手に届かない |
| 自分から出かける | 起動中・自宅・有効リース・許可済み候補・再訪制限を確認 | 一言はexpressivenessと集中設定で判断。無言でも所在表示を更新 |
| 「帰ってきたら」 | 所有者から訪問中の個体に短命の提案 | 受け入れれば自発帰宅。断っても滞在上限は延びない |
| 「訪問を終了」・受入停止・ブロック | 意思決定を経由せず既存recall / dismiss / unfriendを実行 | 受付後に新規対話を止め、非表示確認かリース満了を待つ |
| 通信断・期限 | 既存の権限失効と期限処理 | 二重表示なし。回線断を本人の拒否として演出しない |

### 6.2　既存遷移の再利用

```mermaid
stateDiagram-v2
    [*] --> Home
    Home --> Home : 残るか提案を断る
    Home --> Requested : 自分で行くと決めた
    Requested --> Preparing : 双方許可と枠を確認
    Requested --> Home : 失効または取消
    Preparing --> Home : 準備失敗
    Preparing --> Active : 移動元非表示と受入準備
    Active --> Active : まだ滞在する
    Active --> Returning : 自発帰宅または強制終了
    Returning --> Home : 非表示確認または期限切れ
```

Homeは訪問なしの投影。DBはrequested / preparing / active / returning / closedを維持。提案は訪問レコードを作らない。自発外出はorigin=autonomous、startedBy=owner（認可上の側）を併記し、表示にはoriginを使う。申請中に「行った」と表示しない。

自発申請は同時一件、2分で失効、1日最大2回、同じ家には帰宅後60分空ける。既存の全体レート制限も適用。手動の旧申請12時間と分ける。初期滞在上限は既存30分を利用。準備75秒、リース60秒・更新20秒、期限後の猶予は既存値を変更しない。受入端末が不在なら申請期限で閉じる。本人のPCが閉じた後に新規の自発外出を始めない。開始済み訪問は継続可。

実装はmascot.tsのrequestから共通の申請作成処理を取り出す。外部からorigin、ownerOk、hostOkを指定させない。setOutの枠取得後にも権限・申請期限・個体の現在地を再検査。visit.tsに内部入力leave_voluntarilyを追加し、activeからのみgoHomeへ。競合時は先に確定した帰宅を再利用。closedから復活させない。管理操作の即時性はローカルでの受付停止を指し、切断した相手の画面を遠隔で即時消去できるとは案内しない。

## 7　通信契約と障害時の扱い

以下は追加案。既存の /v1/state、リース、訪問、通知、個別turnは維持。新端末は X-Anone-Behavior: 2 を付け、サーバーから同じ値が返る場合だけ拡張を使用。既存PROTOCOL=1の応答形はヘッダーなしなら保存する。旧クライアントが未知の理由を読めない場合、旧表現に投影する。両端末が対応するまで自律訪問と場の外部生成を有効化しない。

| 追加経路 | 入力 → 出力 | 検証 |
| - | - | - |
| PATCH /v1/friends/\:peer（拡張） | allowOuting、receive → 設定版 | 本人の方向だけ。無効化時は未出発の自発申請を取消 |
| POST /v1/mascots/\:id/suggestions | id、kind=visit/return、targetHomeId? → 202、expiresAt | 同居人のみ。訪問先は許可済みを照合。自由文や任意の命令は受けない |
| POST /v1/mascots/\:id/consider | id、epoch、visitId?、候補の種類 → stay/requested/returning | 現在の表示端末からのみ。サーバーが時刻・状態・許可・欲求を使って最終判定。任意の訪問先や結果は指定不可 |
| GET /v1/mascots/\:id/context | epoch、visitId? → traits、限定された行動傾向、revision、提案の有無 | audience照合。相手ID一覧、過去の訪問、関係の生値は返さない |
| POST /v1/mascots/\:id/effects | eventId、epoch、visitId?、kind、routine?、at → revision | 相手はサーバーが現場から導出。二体なら対になるepochも検査 |
| POST /v1/room/reply（任意） | roomId、roomRev、speaker、両epoch、公開末尾、requestId → 一発話 | 現在のホストに限る。処理前後で両者のaudienceを確認。永続ターンを作らない |

- 新規IDはUUID。同じIDと本文なら同じ結果、異なる本文は409。追加のcommand_v1(id PRIMARY KEY,digest,result,expires_ms)をMascot DOに作成し、結果と変更を同一の同期取引で保存。外部生成は取引外。非永続のroom/replyは端末側で要求を合流し自動再送しない。

- suggestion_v1(id PRIMARY KEY,kind,target_home_id,expires_ms,consumed_ms)はMascot DO内にだけ置く。帰宅提案は既存の更新時に再評価フラグだけを返す。訪問先の人には提案本文を配信しない。再評価時に一度だけ消費する。失効は次回アクセスと既存アラームで掃除。

- 外出・帰宅はサーバーのmind/policy.tsが最終確定する。期限内の目標があれば§4.11、なければ§4.4の通常比較を使う。RustとTypeScriptで共有する境界値はJSON試験で固定。丸めは合計後に切り捨て。通常の再評価は自宅5分、滞在1分、提案時。目標の期限到達時は同じ処理をサーバーから呼ぶ。decisionIdは目標のexecution_idとし、通常選択では新規発行。visit.idにも使う。

- 403は権限剥奪、409は状態再取得、429は次回まで待つ。応答消失時はstateで確定を確認し、同一IDで一度照合。古い出力は再生しない。訪問終了は提案・会話用の制限枠から外す。

- 端末からの「遊び成立」は自己申告で、サーバーは人間の観察を証明できない。変更量を制限し、許可、課金、他者の権限には使わない。自由文、キー、画面、モデル入力、相手別の点数を運用ログに残さない。

## 8　実装順序と撤回手順

| 段階 | 差分 | 次へ進む条件 |
| - | - | - |
| 0　現行の保護（済み） | 二端末、仮絵、Ambitで登場、帰宅、個別会話、権限失効を固定。既存Directorの擬似時計試験を残す | 無効時は従来と同じ。現行SHAで描画試験が通る |
| 1　生活（実装済み、触って確認中） | Mind一体、視線、休息、接触、拒絶、移動。既存台詞だけ使う | 相手なしで生活が続き、操作を無視しても作業に支障が出ない |
| 2　同席（実装済み、触って確認中） | Room、二体の独立判断、「この場」の字幕、発話枠、沈黙。固定周期の演出を切り替える | 話しかけても二体の会話が継続可能。秘密の混入ゼロ |
| 3　継続性 | DOの追加表、相手別記憶、削除、再会、再接続 | ピンなしで再会に変化が出る。他人に誤帰属しない |
| 3a　熟考の基盤 | DDL、FakeModel、擬似時計、起床と失効、目標の永続化 | 外部送信なしで§9.1の無入力シナリオを通す |
| 3b　記憶と計画 | 区画別Context Builder、予算、モデルアダプター。最初は実行しない検証モード | 削除、誤送信、二重実行の回帰試験後に非移動目標だけを有効化 |
| 4　外出 | 提案、許可管理、自発申請、帰宅、強制終了。旧操作は管理画面へ | 二端末の同時操作、拒否、切断、期限で二重表示ゼロ |
| 5　会話の拡張 | 意味解釈、生成、読み上げを個別に有効化 | モデル停止時も生活・拒否・帰宅・削除が動く |

フラグはliving、room、memory、backgroundMind、privateRecall、goalExecution、outings、generatedSpeech、roomVoice。前段の機能が無効なら依存する機能も止める。切戻しは新規外出と生成を最初に止め、進行中の訪問が閉じるまで現行の権限処理を維持。追加テーブルは削除せず旧版から無視する。人が設定した拒否と削除は旧経路にも適用。旧版へ戻しても許可が再び開かないことを確認する。

backgroundMind停止時は新規起床を無効化し実行世代を更新。goalExecution停止時は未発行の行動を保留。再開時は期限内の目標だけ再認可する。既存訪問の終了・予算精算・削除は常に動かす。

## 9　試験と受入基準

| 試験 | 再現方法と合格条件 |
| - | - |
| 人格の継続 | 同じseedと入力を15fps/30fpsで実行。意思決定の並びは同じ。描画再生成で性格を再抽選しない |
| 何もしない自由 | 二体を5分間同席させContinue優位のfixtureを与える。強制会話、強制ジャンプ、経験追加はゼロ |
| 接触 | 499/500ms、5/6px、押下途中の退室。クリックとつまみを二重発火せず、拒絶中でも窓の位置を直せる |
| 提案 | 同じ提案で受諾、拒絶、保留を異なる状態で再現。連打で加点せず、拒絶で訪問行を作らない |
| 三者会話 | 二体の発話途中に人間が参加。無応答、片方応答、両者順次応答の3通り。応答待ちが永続しない |
| 秘密 | 個別履歴、預かった一言、別の家の履歴に別々の固有文字列を置き、公開モデル入力、字幕、音声、ログ、帰宅説明に出ない |
| 来客交代 | 同じGuest枠を別UUIDで再利用。旧Keyの音声、発話、顔向き、経験の遅延結果を全て破棄 |
| 一度だけの経験 | Blocked、NoTarget、途中退出、未提示では経験ゼロ。完了通知100回でも一件。ピンの有無は無関係 |
| 訪問競合 | 申請と拒否、枠確保直後の解除、帰宅提案とdismiss、閉鎖後の再送を同時投入。表示権は最大一台、closedへ収束 |
| 復帰 | 失効中に再起動し、再認可前の描画・モデル要求ゼロ。期限切れの提案や雑談を後から流さない |
| 常駐負荷 | 同一実機で各10分×3回。旧版比のCPU増分平均0.5ポイント以下（1コア100%）、追加RSS 5MiB以下、判断p95 0.5ms以内を仮目標。音声・生成は別計測 |

Rustはcargo test --workspace、サーバーはapps/server/test/visit.test.tsとserver.test.tsに上記の競合試験を追加。pnpm ambit後に実描画、pnpm test\:e2eで二アカウントの往復を確認。macOS・Windows・Linuxで入力透過、IME、拡大率、休止、読み上げ停止を別々に記録する。

### 9.1　自律思考の実装ゲート

apps/server/test/mind/ にFakeClock、決めた順番で返すFakeModel、各scopeの入力を検査するテスト用アダプターを置く。実データや実課金を使わない。通常のRust試験と切り分け、DOの再生成とalarm再送をサーバー側で試験する。

| テスト | 操作と合格条件 |
| - | - |
| quiet-to-goal | 13:55にclaim、20秒ごとにrenew。入力ゼロ。14:00のquietで§4.10の結果を返す。通知ゼロ、目標一件。15:00にDO再生成。16:00の二重alarmで訪問申請は一件だけ。別のquietではidleを返す |
| no-op | 経験なしでidle。発話、演出、経験の増加はゼロ。次のquietが20〜40分後に一件だけ残る |
| expiry | 15:59に休止し18:00に復帰。17:30失効の目標は実行せず、遅れた推論もまとめて発火しない |
| revoke | 推論中に元turnを削除、友達解除、設定OFF、epoch変更を個別に注入。遅延応答から目標・発話は生じない |
| scope | 本人の試験の話をprivateに保存。self、room、訪問元のプロンプト、通知とログに固有文字列も要約もない。同じ本人との個別会話だけ再開可能 |
| invalid | 未知のpeer、余分なキー、期限逆転、別scopeのgoal、許可外kindで副作用ゼロ。モデルへの再試行ゼロ |
| crash | 予約直後、推論応答後、目標確定直後、訪問作成後に強制終了。15秒後に枠回収。確定済みの実行IDは再作成しない |
| budget | 同一個体のHomeとMascotを同時起床。予約は一件。直近60分の5回目とUTC日17回目は外部送信ゼロ |
| alarm | 8秒間応答しないモデルの待機中に帰宅と期限処理。既存の訪問アラームが消えず、表示権を延長しない |

開発時の計測はtrigger別の回数、採択率、待ち時間、消費トークン、破棄理由の列挙値のみ。会話、経験内容、人物名、自由記述の理由は保存しない。

最後に、作り手自身が普段の作業で使ってみる。話しかけなくても横に置いておきたいか。反応しなかったときに、壊れたと思ったのか、その子らしいと思ったのか。二体の会話に割り込まずに聞いていたくなる瞬間があったか。これらを次の調整に使い、人間同士の関係改善をリリース条件にはしない。

## 10　未確定事項

- 端末内音声合成の各OSでの可用性、撫でる入力を透過と両立できる範囲、モデルごとの表情は実機確認が必要。

- 親しさの初期値や間隔は仮置き。感情の表示用メーターは設けない。断り方が単調なら、先に仕草と間を調整する。

- 外部モデルの提供者、単価、データ保持契約は未決定。送信許可がない場合は外部推論OFF。FakeModelは統合試験用で、自由な思考や会話の品質は実モデルで別途評価する。

- 端末を閉じている間の活動、別の家への伝聞、第三者の家を経由する旅行は扱わない。将来追加する場合は、誰がどの場で聞いたかを追跡し、既存の私的な記憶を遡って共有しない。
