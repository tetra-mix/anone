import { Footer, Wide } from './App.tsx'
import { links } from './release.ts'

/** What apps/server keeps, and for how long, is in home.ts and mascot.ts there. Whoever changes that changes this too. */
const PARTS: { title: string; lines: string[] }[] = [
  {
    title: 'パソコンの中に残るもの',
    lines: [
      '記憶、日記、会話、その子の見た目や設定は、あなたのパソコンに保存します。',
      '許可したアプリの画面を見るときは、ウィンドウの題名と文字を読みます。読んだ文字は保存せず、分かったことだけを日記に書きます。画面の画像は撮りません。',
      '言葉を作るモデルも、パソコンの中で動きます。話したことは、モデルの開発元に届きません。',
    ],
  },
  {
    title: 'サーバーに残るもの',
    lines: [
      '一人で暮らす間は、サーバーに何も送りません。友達を招待するか、招待コードを使うと、登録ができます。',
      '登録すると、あなたとその子の名前、見た目、性格、友達、遊びに行った記録、友達に預けた一言、その子の様子（気分や、遊んだ回数など）を保存します。',
      'メールアドレスや電話番号は、お聞きしません。',
      '友達の子と話した内容は、二台のパソコンの間だけを流れ、サーバーには残りません。',
      'サーバーは、Cloudflareのサービスで動いています。',
    ],
  },
  {
    title: '友達に伝わるもの',
    lines: [
      '日記に書いたことを、その子が友達と、友達の子に話します。日記で「友達に話さない」を選んだ文は話しません。',
      'アプリを開いているかどうか（オンライン、オフライン）が、友達に見えます。',
      'IPアドレスは、友達に見せません。ただし0.1.0では、「友達」で直接つながるように変えると、伝わることがあります。',
    ],
  },
  {
    title: 'ほかのサービスとの通信',
    lines: [
      'モデルは、あなたがインストールを選んだときに、Hugging Faceから受け取ります。',
      '新しい版があるかを、GitHubで確かめます。',
      '遊びに行くときは、n0という会社の中継サーバー（iroh）を通して、二台のパソコンをつなぎます。話した内容は暗号化しているので、中継サーバーでは読めません。',
      'それぞれのサービスには、通信に必要なIPアドレスなどが伝わります。',
      '利用状況を調べるためのしくみや、広告は入っていません。',
    ],
  },
  {
    title: '消し方',
    lines: [
      'アプリの「設定」の「友達用の登録」から、登録を消せます。サーバーにあるあなたのデータと、友達とのつながりを消します。',
      '友達の子がいたサーバー側の記録に、遊びに行った記録が最長30日残ることがあります。友達のパソコンの日記や記憶は、消せません。',
      '日記の文は、アプリの日記で一つずつ消せます。',
    ],
  },
]

export const PrivacyPage = () => (
  <>
    <header>
      <Wide className="pt-5">
        <a href={import.meta.env.BASE_URL} className="inline-flex min-h-11 items-center text-[22px] font-bold">
          anone
        </a>
      </Wide>
    </header>
    <main className="mx-auto max-w-2xl px-5 pt-10 pb-20 sm:px-8">
      <h1 className="text-[clamp(28px,4vw,38px)] leading-snug font-bold">プライバシー</h1>
      {PARTS.map(({ title, lines }) => (
        <section key={title} className="mt-10">
          <h2 className="text-[21px] font-bold">{title}</h2>
          <ul className="mt-3 list-disc space-y-2 pl-5 text-[16px]">
            {lines.map((line) => (
              <li key={line}>{line}</li>
            ))}
          </ul>
        </section>
      ))}
      <section className="mt-10">
        <h2 className="text-[21px] font-bold">問い合わせ</h2>
        <p className="mt-3 text-[16px]">
          <a href={links.issues} className="underline underline-offset-4">
            GitHubのIssues
          </a>
          に書いてください。誰でも読める場所なので、個人的なことは書かないでください。
        </p>
      </section>
      <p className="mt-12 text-[14px] text-sub">2027年1月2日</p>
    </main>
    <Footer />
  </>
)
