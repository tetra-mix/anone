import { useEffect, useState } from 'react'
import { Hills } from '../../desktop/src/home/Hills.tsx'
import { type System, downloads, isOut, linuxFiles, links, systemOf } from './release.ts'

const file = (name: string) => `${import.meta.env.BASE_URL}${name}`

export const App = () => (
  <>
    <Hero />
    <main>
      <Film />
      <Making />
      <Watching />
      <Friends />
      <Diary />
      <Privacy />
      <Download />
    </main>
    <Footer />
  </>
)

export const Wide = ({ children, className = '' }: { children: React.ReactNode; className?: string }) => (
  <div className={`mx-auto w-full max-w-5xl px-5 sm:px-8 ${className}`}>{children}</div>
)

const Title = ({ children }: { children: React.ReactNode }) => (
  <h2 className="text-[clamp(26px,3.4vw,34px)] leading-snug font-bold tracking-[-0.01em] text-balance [word-break:auto-phrase]">{children}</h2>
)

/** One thing that it does: words on one side, and what that looks like on the other. */
const Scene = ({ title, text, flip, children }: { title: string; text: React.ReactNode; flip?: boolean; children: React.ReactNode }) => (
  <section className="py-14 sm:py-20">
    <Wide className="grid items-center gap-8 md:grid-cols-2 md:gap-14">
      <div className={`min-w-0 space-y-4 ${flip ? 'md:order-2' : ''}`}>
        <Title>{title}</Title>
        <div className="max-w-md space-y-3 text-sub">{text}</div>
      </div>
      <div className="min-w-0">{children}</div>
    </Wide>
  </section>
)

/** It stands on its shadow, which stays behind when it hops. */
const Mascot = ({ name, className = '', delay = 0, lazy }: { name: string; className?: string; delay?: number; lazy?: boolean }) => (
  <span className={`relative block ${className}`}>
    <span className="absolute inset-x-[18%] top-[82%] h-[10%] rounded-[50%] bg-[radial-gradient(closest-side,rgb(40_60_80/0.4),transparent)]" />
    <img src={file(`mascots/${name}.webp`)} alt="" width={480} height={480} loading={lazy ? 'lazy' : undefined} className="hops relative h-auto w-full" style={{ animationDelay: `${delay}s` }} />
  </span>
)

// ---- The first screen ----

/** From the left. Those in the middle are the last to go when there is little room. */
const CREW = [
  { name: 'wolf', shows: 'max-md:hidden w-[13%]' },
  { name: 'bob', shows: 'max-sm:hidden w-[14%] max-md:w-[18%]' },
  { name: 'spiky', shows: 'w-[13%] max-md:w-[18%] max-sm:w-[25%]' },
  { name: 'boy', shows: 'w-[19%] max-md:w-[26%] max-sm:w-[38%]' },
  { name: 'buns', shows: 'w-[14%] max-md:w-[19%] max-sm:w-[26%]' },
  { name: 'braids', shows: 'max-sm:hidden w-[13%] max-md:w-[18%]' },
  { name: 'curly', shows: 'max-md:hidden w-[14%]' },
]

const Hero = () => (
  <header className="relative isolate overflow-hidden">
    <Hills className="-z-10 h-full" />
    <Wide className="flex items-center justify-between pt-5">
      <span className="text-[22px] font-bold">anone</span>
      <a href={links.repository} className="inline-flex min-h-11 items-center text-[15px] font-semibold underline-offset-4 hover:underline">
        GitHub
      </a>
    </Wide>
    <Wide className="pt-12 text-center sm:pt-16">
      <h1 className="text-[clamp(32px,5.6vw,56px)] leading-[1.3] font-bold tracking-[-0.02em] text-balance [word-break:auto-phrase]">
        あなたと暮らす、
        <br className="max-md:hidden" />
        ちょっとポンコツなAIアシスタント
      </h1>
      <p className="mt-5">仕事は、あまり得意ではありません。</p>
      <Buttons className="mt-8" />
    </Wide>
    <div aria-hidden className="mx-auto mt-8 flex max-w-6xl items-end justify-center gap-[1%] px-4 pb-8 sm:mt-12 sm:pb-12">
      {CREW.map(({ name, shows }, i) => (
        <Mascot key={name} name={name} className={shows} delay={i * 0.9} />
      ))}
    </div>
  </header>
)

/** The one for the system of who looks at it comes first, as soon as that is known. */
function Buttons({ className = '' }: { className?: string }) {
  const [mine, setMine] = useState<System | null>(null)
  useEffect(() => setMine(systemOf(navigator.userAgent)), [])
  if (!isOut) {
    return <p className={`mx-auto w-fit rounded-full bg-ink px-7 py-3 font-semibold text-paper ${className}`}>もうすぐ公開します</p>
  }
  const all: System[] = mine === 'windows' ? ['windows', 'mac'] : mine === 'linux' ? ['linux', 'mac', 'windows'] : ['mac', 'windows']
  return (
    <div className={className}>
      <div className="flex flex-wrap justify-center gap-3">
        {all.map((system) => (
          <a
            key={system}
            href={downloads[system].href}
            className={`inline-flex min-h-[54px] items-center rounded-full px-7 font-semibold transition duration-200 active:scale-96 motion-reduce:transition-none ${
              system === all[0] ? 'bg-ink text-paper hover:bg-ink/85' : 'bg-paper hover:bg-field'
            }`}
          >
            {downloads[system].name}版をダウンロード
          </a>
        ))}
      </div>
      {mine !== 'linux' && (
        <a href={downloads.linux.href} className="mt-3 inline-flex min-h-11 items-center text-[15px] font-semibold underline underline-offset-4">
          Linux版（ベータ）
        </a>
      )}
    </div>
  )
}

// ---- What it is like ----

function Film() {
  const [hasBegun, setBegun] = useState(false)
  return (
    <section className="pt-16 pb-8 sm:pt-24">
      <Wide className="relative">
        {hasBegun ? (
          <video src={file('intro.mp4')} controls autoPlay muted playsInline aria-label="anoneの紹介動画" className="aspect-video w-full rounded-[20px] bg-panel" />
        ) : (
          <button type="button" onClick={() => setBegun(true)} className="group relative block w-full cursor-pointer">
            <img src={file('intro.webp')} alt="" width={1280} height={720} className="h-auto w-full rounded-[20px]" />
            <span className="absolute inset-x-0 top-[22%] grid place-items-center">
              <span className="flex min-h-11 items-center gap-3 rounded-full bg-ink px-5 text-[15px] font-semibold sm:min-h-[54px] sm:px-7 sm:text-[17px] text-paper transition group-hover:scale-104 motion-reduce:transition-none">
                <svg aria-hidden viewBox="0 0 12 14" className="h-3.5 fill-current">
                  <path d="M0 0 12 7 0 14z" />
                </svg>
                紹介動画を見る（30秒）
              </span>
            </span>
          </button>
        )}
      </Wide>
    </section>
  )
}

const KINDS = [
  'beret', 'afro', 'cat', 'cap', 'twin', 'sunny', 'scarf', 'flower',
  'star', 'beanie', 'phones', 'sprout', 'ponytail', 'straw', 'curls', 'crown',
]

const Making = () => (
  <section className="py-14 sm:py-20">
    <Wide>
      <div className="mx-auto max-w-2xl space-y-4 text-center">
        <Title>どんな子と暮らしますか？</Title>
        <p className="text-sub text-balance">髪型や目、ほお、めがねを選んで、あなただけの子を作ります。名前をつけたら、デスクトップで暮らしはじめます。帽子や小物は、暮らすうちに増えていきます。</p>
      </div>
    </Wide>
    <ul aria-hidden className="mx-auto mt-10 grid max-w-6xl grid-cols-4 gap-x-2 gap-y-5 px-4 sm:gap-x-5 sm:gap-y-8 sm:px-8 lg:grid-cols-8">
      {KINDS.map((kind, i) => (
        <li key={kind}>
          <Mascot lazy name={`kind-${kind}`} delay={(i * 1.7) % 6} />
        </li>
      ))}
    </ul>
  </section>
)

const Watching = () => (
  <Scene
    flip
    title="気になったものを、覚えます"
    text={
      <>
        <p>アプリの画面をたまに見て、日記に書いたり、話題にしたりします。</p>
        <p>見るのは、あなたが許可したアプリだけです。見る前にはウィンドウのふちが光り、その子をクリックすればやめます。</p>
      </>
    }
  >
    <img src={file('watching.webp')} alt="ギターの動画が流れるウィンドウを、虫眼鏡でのぞくマスコット" width={1000} height={720} loading="lazy" className="h-auto w-full rounded-[20px]" />
  </Scene>
)

const Bubble = ({ children, className }: { children: string; className: string }) => (
  <p className={`w-fit rounded-[22px] bg-paper px-5 py-2 text-balance [word-break:auto-phrase] text-[clamp(14px,2vw,18px)] leading-normal font-semibold shadow-[0_4px_16px_rgb(29_28_31/0.12)] ${className}`}>{children}</p>
)

const Friends = () => (
  <section className="my-10 bg-[#bcdcef] py-16 sm:py-20">
    <Wide className="text-center">
      <Title>友達のanoneと、ときどきおしゃべり</Title>
      <p className="mx-auto mt-4 max-w-xl text-balance">
        気が向くと、友達のデスクトップへ遊びに行きます。その小さな会話から、あなたも誰かのことを、少し知るかもしれません。
      </p>
      <div className="mx-auto mt-10 grid max-w-2xl grid-cols-2 items-end gap-4">
        <div>
          <Bubble className="mx-auto mb-2">ギターの動画、みてた</Bubble>
          <Mascot name="boy-right" className="mx-auto w-4/5" delay={1} />
        </div>
        <div>
          <Bubble className="mx-auto mb-2">うちの人も、すきだよ</Bubble>
          <Mascot name="buns-left" className="mx-auto w-4/5" delay={3} />
        </div>
      </div>
    </Wide>
  </section>
)

const Diary = () => (
  <section className="py-14 sm:py-20">
    <Wide>
      <div className="mx-auto max-w-2xl space-y-4 text-center">
        <Title>日記をつけています</Title>
        <p className="text-sub">その日にあったことを、その子の言葉で書きます。友達に話してほしくない文は、マーカーを引けば話しません。</p>
      </div>
      <img src={file('diary.webp')} alt="見開きの日記。話さない文に赤いマーカーが引いてある" width={1640} height={1080} loading="lazy" className="mx-auto mt-10 h-auto w-full max-w-4xl" />
    </Wide>
  </section>
)

// ---- What one should know ----

const PROMISES = [
  { title: '考えるのは、あなたのパソコンの中', text: '記憶も日記も会話も、あなたのパソコンに残ります。言葉を作る言語モデルも、パソコンの中で動きます。' },
  { title: '友達との会話は、暗号化', text: '二台のパソコンの間だけを流れ、サーバーには残りません。友達にIPアドレスも見せません。' },
  { title: 'サーバーに残るもの', text: '友達ができると、名前、見た目、友達、遊びに行った記録、友達に預けた一言などをサーバーに保存します。一人で暮らす間は、何も送りません。' },
]

const Privacy = () => (
  <section className="bg-panel py-16 sm:py-20">
    <Wide>
      <Title>プライバシー</Title>
      <dl className="mt-8 grid gap-8 md:grid-cols-3">
        {PROMISES.map(({ title, text }) => (
          <div key={title}>
            <dt className="text-[19px] leading-snug font-bold text-balance">{title}</dt>
            <dd className="mt-3 text-[15px] text-sub">{text}</dd>
          </div>
        ))}
      </dl>
      <a href={links.privacy} className="mt-6 inline-flex min-h-11 items-center text-[15px] font-semibold underline underline-offset-4">
        サーバーに残るものと、消し方
      </a>
    </Wide>
  </section>
)

/** Neither Apple nor Microsoft knows who has made it, so both systems stop it once. */
const OPENING = [
  {
    name: 'Mac',
    steps: [
      'anoneを「アプリケーション」フォルダに入れて、開きます',
      '「Appleは、“anone”に…検証できませんでした」と出たら、「完了」を押します。「ゴミ箱に入れる」は押しません',
      '「システム設定」の「プライバシーとセキュリティ」を開き、下のほうにある「このまま開く」を押します',
      'パスワードを入れて、もう一度「このまま開く」を押します',
    ],
    note: '「このまま開く」は、anoneを開こうとしてから約1時間だけ出ます。無いときは、もう一度anoneを開いてください。',
  },
  {
    name: 'Windows',
    steps: ['ダウンロードしたファイルを開きます', '「WindowsによってPCが保護されました」と出たら、「詳細情報」を押します', '「実行」を押します'],
    note: null,
  },
]

const Opening = () => (
  <div className="mx-auto mt-14 max-w-3xl text-left">
    <h3 className="text-center text-[22px] font-bold">はじめて開くとき</h3>
    <p className="mx-auto mt-2 max-w-xl text-center text-[15px] text-sub text-balance [word-break:auto-phrase]">AppleとMicrosoftの確認を受けていないアプリなので、最初の一度だけ警告が出ます。</p>
    <div className="mt-6 grid gap-5 md:grid-cols-2">
      {OPENING.map(({ name, steps, note }) => (
        <section key={name} className="rounded-[20px] bg-panel p-6">
          <h4 className="font-bold">{name}</h4>
          <ol className="mt-2 list-decimal space-y-1.5 pl-5 text-[15px] leading-relaxed">
            {steps.map((step) => (
              <li key={step}>{step}</li>
            ))}
          </ol>
          {note && <p className="mt-3 text-[13px] leading-relaxed text-sub">{note}</p>}
        </section>
      ))}
    </div>
  </div>
)

const LINUX = [
  {
    name: 'Ubuntu、Debian',
    file: 'deb',
    href: linuxFiles.deb,
    text: 'Ubuntu 24.04以降、Debian 13以降で使えます。ダウンロードしたフォルダで、次を実行します。',
    command: 'sudo apt install ./anone-linux.deb',
  },
  {
    name: 'そのほか',
    file: 'AppImage',
    href: linuxFiles.appImage,
    text: 'インストールせずに動きます。2024年より前のLinuxでは動きません。ダウンロードしたフォルダで、次を実行します。',
    command: 'chmod +x anone-linux.AppImage && ./anone-linux.AppImage',
  },
]

const Linux = () => (
  <div id="linux" className="mx-auto mt-14 max-w-3xl scroll-mt-6 text-left">
    <h3 className="text-center text-[22px] font-bold">Linux版（ベータ）</h3>
    <p className="mx-auto mt-2 max-w-xl text-center text-[15px] text-sub text-balance [word-break:auto-phrase]">まだ試している途中の版です。うまく動かないことがあります。</p>
    <div className="mt-6 grid gap-5 md:grid-cols-2">
      {LINUX.map(({ name, file, href, text, command }) => (
        <section key={name} className="min-w-0 rounded-[20px] bg-panel p-6">
          <h4 className="font-bold">{name}</h4>
          <p className="mt-2 text-[15px] leading-relaxed">{text}</p>
          <code className="mt-3 block rounded-xl bg-paper px-4 py-3 text-[13px] leading-relaxed [overflow-wrap:anywhere]">{command}</code>
          <a href={href} className="mt-3 inline-flex min-h-11 items-center text-[15px] font-semibold underline underline-offset-4">
            {file}をダウンロード
          </a>
        </section>
      ))}
    </div>
    <ul className="mx-auto mt-6 max-w-2xl list-disc space-y-1.5 pl-5 text-[15px] leading-relaxed">
      <li>アプリの画面を見て覚えることは、Linuxではまだできません。</li>
      <li>GNOMEでウィンドウに乗るには、拡張機能が要ります。anoneの「設定」のボタンで入れて、ログインし直してください。</li>
      <li>うまく動かないときは、デスクトップの名前（GNOME、KDEなど）を添えて、<a href={links.issues} className="font-semibold underline underline-offset-4">GitHubのIssues</a>で教えてください。</li>
    </ul>
  </div>
)

const Download = () => (
  <section id="download" className="py-16 text-center sm:py-24">
    <Wide>
      <img src={file('icon.png')} alt="" width={128} height={128} loading="lazy" className="mx-auto size-28" />
      <h2 className="mt-4 text-[clamp(26px,4.4vw,40px)] leading-snug font-bold">一緒に暮らしてみる</h2>
      <Buttons className="mt-7" />
      <p className="mt-6 text-[15px] text-sub">
        {downloads.mac.needs}、{downloads.windows.needs}、{downloads.linux.needs}。言語モデル（約0.9GB）は、あとから入れられます。
      </p>
      {isOut && <Opening />}
      {isOut && <Linux />}
    </Wide>
  </section>
)

export const Footer = () => (
  <footer className="border-t border-line py-8 text-[14px] text-sub">
    <Wide className="flex flex-wrap items-center justify-between gap-x-6 gap-y-2">
      <span>anone</span>
      <nav className="flex flex-wrap gap-x-6">
        {[
          ['これまでの版', links.releases],
          ['プライバシー', links.privacy],
          ['モデルのライセンス', links.models],
          ['GitHub', links.repository],
        ].map(([name, href]) => (
          <a key={name} href={href} className="inline-flex min-h-11 items-center underline-offset-4 hover:text-ink hover:underline">
            {name}
          </a>
        ))}
      </nav>
    </Wide>
  </footer>
)
