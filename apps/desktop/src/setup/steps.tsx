// The pages of the first day that ask for something. What comes when, is in SetupView.tsx.
import { useEffect, useRef, useState } from 'react'
import { type Chattiness, type Manner, type Offer, type Watching, FAILED, host, mb, useAction } from '../host.ts'
import { NAMES } from '../Manners.tsx'
import { Terms } from '../offers.tsx'
import { Problem, Row, Rows, Toggle } from '../ui.tsx'
import type { Director } from './director.ts'
import { Big, Foot, Heading, Middle, Soft, Strong, Text, Up } from './pieces.tsx'

interface AskProps {
  title: string
  label: string
  above?: React.ReactNode
  value: string
  change: (value: string) => void
  back: () => void
  save: () => Promise<void>
  done: () => void
}

export function Ask({ title, label, above, value, change, back, save, done }: AskProps) {
  const { busy, error, run } = useAction()
  return (
    <form
      onSubmit={async (e) => {
        e.preventDefault()
        if (await run(save)) done()
      }}
    >
      {above && <div className="absolute inset-x-0 top-71.5 flex justify-center">{above}</div>}
      <Middle top={345}>
        <Heading size={38}>{title}</Heading>
        <input
          autoFocus
          aria-label={label}
          required
          maxLength={24}
          autoComplete="off"
          value={value}
          onChange={(e) => change(e.target.value)}
          className="mt-6.5 h-15 w-90 rounded-[18px] bg-field px-5 text-center text-2xl font-semibold select-text"
        />
        <div className="mt-3">
          <Problem text={error} />
        </div>
      </Middle>
      <Foot>
        <Soft onClick={back}>戻る</Soft>
        <Strong type="submit" disabled={busy || !value.trim()}>
          つづける
        </Strong>
      </Foot>
    </form>
  )
}

/** A model to get. It may still be coming in when the person goes on. */
export function Model({ title, offer, director, back, done, children }: { title: string; offer: Offer; director: Director; back: (() => void) | null; done: () => void; children: React.ReactNode }) {
  const { busy, error, run } = useAction()
  const installs = offer.getting !== null
  const wasInUse = useRef(offer.inUse)
  useEffect(() => director.attend({ installs }), [director, installs])
  useEffect(() => {
    if (offer.inUse && !wasInUse.current) director.cheer(performance.now() / 1000)
    wasInUse.current = offer.inUse
  }, [director, offer.inUse])
  return (
    <>
      <Middle top={212}>
        <Heading size={36}>{title}</Heading>
        <Text size={16}>{children}</Text>
        <div className="mt-5 w-160 rounded-[20px] bg-panel px-6 py-4.5 text-left text-sm text-sub">
          <p className="flex items-baseline justify-between gap-4 text-[15px]">
            <span className="text-lg font-semibold text-ink">{offer.name}</span>
            {offer.madeBy}・約{mb(offer.bytes)}
          </p>
          <div className="mt-2">
            <Terms offer={offer} />
          </div>
        </div>
        <div className="mt-3">
          <Problem text={error ?? (offer.failed && FAILED[offer.failed])} />
          {installs && <p className="text-sm text-sub">先に進んでも、インストールは続きます。</p>}
          {offer.waits && <p className="text-sm text-sub">いまのインストールが終わったら、続けて始めます。</p>}
          {offer.inUse && <p className="text-sm text-sub">インストールしました。</p>}
        </div>
      </Middle>
      <Foot>
        <Back go={back} />
        <div className="flex items-center gap-2.5">
          {installs && (
            <>
              <progress className="setup-progress" aria-label="インストール中" max={offer.bytes} value={offer.getting!} />
              <span className="w-11 text-right text-sm">{Math.floor((offer.getting! / offer.bytes) * 100)}%</span>
            </>
          )}
          {installs || offer.waits || offer.inUse ? (
            <Strong onClick={done}>つづける</Strong>
          ) : (
            <>
              <Soft onClick={done}>あとで</Soft>
              <Strong disabled={busy} onClick={() => run(() => host.getOffer(offer.id))}>
                インストール
              </Strong>
            </>
          )}
        </div>
      </Foot>
    </>
  )
}

/** There is no way back before some of the pages. What is at the right stays there. */
export const Back = ({ go }: { go: (() => void) | null }) => (go ? <Soft onClick={go}>戻る</Soft> : <span />)

/** One sentence below the other. */
const inLines = (text: string) => text.replace(/([。！])(?=.)/g, '$1\n')

const WORDS = 'flex w-full items-center rounded-[18px] bg-field px-5.5 font-semibold transition-colors not-aria-checked:hover:bg-line aria-checked:bg-own motion-reduce:transition-none'

/** How it talks. It says something in each way as soon as that is chosen. */
export function HowItTalks({ director, back, done }: { director: Director; back: () => void; done: () => void }) {
  const [manners, setManners] = useState<Manner[]>([])
  const { error, run } = useAction()
  useEffect(() => {
    void host.manners().then(
      (all) => {
        setManners(all)
        const now = all.find((one) => one.chosen)
        if (now) director.say(inLines(now.sample), performance.now() / 1000 + 0.6)
      },
      () => {},
    )
  }, [director])
  const choose = ({ id, sample }: Manner) => {
    director.say(inLines(sample), performance.now() / 1000)
    director.cheer(performance.now() / 1000)
    void run(async () => {
      await host.setManner(id)
      setManners((all) => all.map((one) => ({ ...one, chosen: one.id === id })))
    })
  }
  return (
    <>
      <div className="absolute top-20 left-107.5 w-105">
        <Up>
          <h1 id="how" className="text-4xl leading-[1.3] font-bold tracking-[-0.01em]">
            どんなふうに話す？
          </h1>
        </Up>
        <div role="radiogroup" aria-labelledby="how" className="setup-tiles mt-5 space-y-2.5">
          {manners.map((manner) => (
            <button key={manner.id} type="button" role="radio" aria-checked={manner.chosen} className={`h-14.5 text-lg ${WORDS}`} onClick={() => choose(manner)}>
              {NAMES[manner.id]}
            </button>
          ))}
        </div>
        <div className="mt-2">
          <Problem text={error} />
        </div>
      </div>
      <Foot>
        <Soft onClick={back}>戻る</Soft>
        <Strong onClick={done}>これでいい</Strong>
      </Foot>
    </>
  )
}

const AMOUNTS: { id: Chattiness; name: string; means: string; says: string }[] = [
  { id: 'chatty', name: 'おしゃべり', means: 'よく話しかけます。', says: 'ねえねえ、\nきいて、きいて' },
  { id: 'usual', name: 'ふつう', means: 'ときどき話しかけます。', says: 'ねえ、きいて' },
  { id: 'quiet', name: 'もの静か', means: 'たまに話しかけます。', says: '……' },
]

/** It is born like that, and the settings do not have it. */
export function HowMuchItTalks({ director, chosen, choose, back, done }: { director: Director; chosen: Chattiness; choose: (to: Chattiness) => void; back: () => void; done: () => void }) {
  const { busy, error, run } = useAction()
  useEffect(() => director.say(AMOUNTS.find(({ id }) => id === chosen)!.says, performance.now() / 1000 + 0.6), [director])
  return (
    <>
      <div className="absolute top-32 left-107.5 w-105">
        <Up>
          <h1 id="how-much" className="text-4xl leading-[1.3] font-bold tracking-[-0.01em]">
            どれくらい話す？
          </h1>
        </Up>
        <div role="radiogroup" aria-labelledby="how-much" className="setup-tiles mt-5 space-y-2.5">
          {AMOUNTS.map(({ id, name, means, says }) => (
            <button
              key={id}
              type="button"
              role="radio"
              aria-checked={id === chosen}
              className={`h-20 justify-between ${WORDS}`}
              onClick={() => {
                choose(id)
                director.say(says, performance.now() / 1000)
                if (id !== 'quiet') director.cheer(performance.now() / 1000)
              }}
            >
              <span className="text-lg">{name}</span>
              <span className={`text-sm font-medium ${id === chosen ? '' : 'text-sub'}`}>{means}</span>
            </button>
          ))}
        </div>
        <p className="mt-4 text-sub">この子の性格なので、あとからは変えられません。</p>
        <div className="mt-2">
          <Problem text={error} />
        </div>
      </div>
      <Foot>
        <Soft onClick={back}>戻る</Soft>
        <Strong
          disabled={busy}
          onClick={async () => {
            if (await run(() => host.setChattiness(chosen))) done()
          }}
        >
          これでいい
        </Strong>
      </Foot>
    </>
  )
}

/** What it may look at, read again and again while the person may be opening apps or is in the settings of the system. */
export function useWatching(often: boolean) {
  const [watching, setWatching] = useState<Watching | null>(null)
  const readAgain = () => host.watching().then(setWatching, () => {})
  useEffect(() => {
    void readAgain()
    const timer = often ? setInterval(readAgain, 1500) : undefined
    return () => clearInterval(timer)
  }, [often])
  return { watching, readAgain }
}

export function WhatToWatch({ watching, changed, director, back, done }: { watching: Watching; changed: () => Promise<void>; director: Director; back: () => void; done: () => void }) {
  const { busy, error, run } = useAction()
  const allow = (app: Watching['apps'][number]) =>
    run(async () => {
      await host.allowApp(app.id, app.name, !app.allowed)
      await changed()
      if (!app.allowed) director.cheer(performance.now() / 1000)
    })
  const some = watching.apps.some((app) => app.allowed)
  return (
    <>
      <Middle top={188}>
        <Heading size={36}>見てもいいアプリを選ぶ</Heading>
        <Text size={16}>
          アプリの画面をたまに見て、日記に書いたり、話題にしたりします。
          <br />
          クリックすると、「見ないで」と伝えられます。
        </Text>
        <div className="mt-4 max-h-48 w-140 overflow-y-auto rounded-[20px] text-left">
          <Rows>
            {watching.apps.length === 0 && <p className="text-center text-sub">アプリを開くと、ここに表示されます。</p>}
            {watching.apps.map((app) => (
              <div key={app.id} className="py-2!">
                <Row title={app.name}>
                  <Toggle on={app.allowed} aria-label={app.name} disabled={busy} onClick={() => allow(app)} />
                </Row>
              </div>
            ))}
          </Rows>
        </div>
        <Text size={15}>読み取った文字や画像は、このPCの中だけで使い、すぐに消します。</Text>
        <div className="mt-2">
          <Problem text={error} />
        </div>
      </Middle>
      <Foot>
        <Soft onClick={back}>戻る</Soft>
        <div className="flex gap-2.5">
          {!some && (
            <Soft
              disabled={busy}
              onClick={async () => {
                if (await run(() => host.setWatching(false))) done()
              }}
            >
              どれも見せない
            </Soft>
          )}
          <Strong
            disabled={busy || !some}
            onClick={async () => {
              if (await run(() => host.setWatching(true))) done()
            }}
          >
            これでいい
          </Strong>
        </div>
      </Foot>
    </>
  )
}

/** Only macOS needs it. It goes on by itself once the person has allowed it. */
export function Permit({ isGiven, director, back, done }: { isGiven: boolean; director: Director; back: () => void; done: () => void }) {
  const { busy, error, run } = useAction()
  useEffect(() => {
    if (!isGiven) return
    director.cheer(performance.now() / 1000)
    const timer = setTimeout(done, 1400)
    return () => clearTimeout(timer)
  }, [isGiven])
  return (
    <>
      <Middle top={212}>
        <Heading size={36}>Macの設定で、許可する</Heading>
        <Text size={16}>アプリの画面を見るには、Macの「アクセシビリティ」の許可が要ります。</Text>
        <ol className="mt-4 w-140 rounded-[20px] bg-panel px-6 py-3 text-left">
          {['「システム設定を開く」を押す', '一覧の「anone」をオンにする', 'この画面に戻ってくる'].map((step, i) => (
            <li key={step} className="flex min-h-11.5 items-center gap-3.5 text-[17px] font-semibold">
              <span className="size-7.5 shrink-0 rounded-full bg-ink text-center text-[15px] leading-7.5 text-paper">{i + 1}</span>
              {step}
            </li>
          ))}
        </ol>
        <div className="mt-4">
          {isGiven ? (
            <p role="status" className="text-lg font-semibold">
              許可されました
            </p>
          ) : (
            <Big disabled={busy} onClick={() => run(host.askToRead)}>
              システム設定を開く
            </Big>
          )}
          <Problem text={error} />
        </div>
      </Middle>
      <Foot>
        <Soft onClick={back}>戻る</Soft>
        <Soft onClick={done}>あとで</Soft>
      </Foot>
    </>
  )
}

export function Yours({ director, back }: { director: Director; back: () => void }) {
  const { busy, error, run } = useAction()
  // This window goes once the one on the desktop is there, and keeps its last picture until then.
  const leave = async () => {
    director.waits = true
    director.waits = await run(host.moveIn)
  }
  return (
    <>
      <Middle top={376}>
        <Heading size={46}>あなたのanoneです</Heading>
        <Text size={18}>これから、デスクトップで暮らします。</Text>
        <Big className="mt-6" disabled={busy} onClick={leave}>
          デスクトップへ
        </Big>
        <div className="mt-3">
          <Problem text={error} />
        </div>
      </Middle>
      <Foot>
        <Soft disabled={busy} onClick={back}>
          戻る
        </Soft>
      </Foot>
    </>
  )
}

/** Whoever starts anew here while the sign-in only could not be read would lose their mascot. */
export function Unreadable() {
  const { busy, run } = useAction()
  return (
    <div className="mt-6 w-110 space-y-4">
      <Problem text="前の登録があるか、確かめられませんでした。もう子がいるなら、読み直してください。" />
      <Strong disabled={busy} onClick={() => run(host.readAgain)}>
        読み直す
      </Strong>
    </div>
  )
}
