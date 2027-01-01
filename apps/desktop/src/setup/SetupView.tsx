import type { Look } from '@anone/contracts'
import { type ComponentProps, useEffect, useRef, useState } from 'react'
import { Choice } from '../Dressing.tsx'
import { type Offer, type Snapshot, type Wardrobe, FAILED, host, mb, useAction, useHost } from '../host.ts'
import { Name, Problem, Tabs } from '../ui.tsx'
import { Director, type Scene } from './director.ts'
import { FIRST, partsOf, surprise } from './looks.ts'
import { CAPTIONS } from './play.ts'
import { Theater } from './Theater.tsx'
import './setup.css'

/** From the first start of the app until the mascot goes to live on the desktop. */
export function SetupView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const [wardrobe, setWardrobe] = useState<Wardrobe | null>()
  useEffect(() => void host.wardrobe().then(setWardrobe, () => setWardrobe(null)), [])
  if (!snapshot || wardrobe === undefined) return null
  return <Setup snapshot={snapshot} wardrobe={wardrobe} />
}

/** Where the person stopped the last time. */
export function startOf({ newborn }: Pick<Snapshot, 'newborn'>, canDress: boolean): Scene {
  if (newborn?.person) return 'model'
  if (newborn?.name) return 'person'
  if (!canDress) return 'hello'
  return newborn?.look ? 'ok' : 'greet'
}

interface SetupProps {
  snapshot: Pick<Snapshot, 'newborn' | 'unreadable'>
  /** None: this app draws its mascots simply, and there is nothing to choose. */
  wardrobe: Wardrobe | null
  start?: { scene: Scene; part?: number }
}

const STILL = '(prefers-reduced-motion: reduce)'
const LEAVES = 120

export function Setup({ snapshot, wardrobe, start }: SetupProps) {
  const { newborn, unreadable } = snapshot
  const [scene, setScene] = useState<Scene>(() => start?.scene ?? startOf(snapshot, wardrobe !== null))
  const [part, setPart] = useState(start?.part ?? 0)
  const [look, setLook] = useState<Look>(newborn?.look ?? FIRST)
  const [name, setName] = useState(newborn?.name ?? '')
  const [person, setPerson] = useState(newborn?.person ?? '')
  const [goes, setGoes] = useState(false)
  const [still] = useState(() => matchMedia(STILL).matches)
  const [director] = useState(() => new Director(scene, newborn?.look ?? (scene === 'greet' ? null : FIRST), performance.now() / 1000, still))
  // The one that finds memories is offered in the settings, not here.
  const offers = useHost<Offer[]>('offers', host.offers)?.filter((offer) => offer.job === 'words')
  const offer = offers?.find((offer) => offer.getting !== null) ?? offers?.find((offer) => offer.inUse) ?? offers?.[0]
  const pane = useRef<HTMLDivElement>(null)
  const parts = wardrobe ? partsOf(wardrobe) : []

  const go = (next: Scene, toPart = 0) => {
    if (goes) return
    director.go(next, performance.now() / 1000)
    setGoes(true)
    setTimeout(() => {
      setScene(next)
      setPart(toPart)
      setGoes(false)
    }, LEAVES)
  }
  // Whoever comes back to the model may find that there is none.
  useEffect(() => {
    if (scene === 'model' && offers && !offer) go('yours')
  })
  // Whoever goes on with the keyboard is at the beginning of what has come.
  useEffect(() => {
    if (!pane.current?.contains(document.activeElement)) pane.current?.focus({ preventScroll: true })
  }, [scene])

  const wear = (next: Look, isNew = true) => {
    const now = performance.now() / 1000
    director.wear(next, now, isNew)
    setLook(next)
    void host.dressNewborn(next)
  }
  const afterNames: Scene = offer ? 'model' : 'yours'

  return (
    <main className="relative h-full overflow-hidden bg-paper select-none">
      <Theater director={director} still={still} />
      <div data-tauri-drag-region className="absolute inset-x-0 top-0 z-3 h-11" />
      <div key={scene} ref={pane} tabIndex={-1} data-goes={goes || undefined} className="setup-pane absolute inset-0 z-1 outline-none">
        {scene === 'greet' && (
          <Middle top={338}>
            <Heading size={36}>
              あなたと暮らす
              <br />
              AIアシスタントの見た目を作りましょう
            </Heading>
            {unreadable ? (
              <Unreadable />
            ) : (
              <Big
                className="mt-7.5"
                onClick={() => {
                  wear(FIRST)
                  go('part')
                }}
              >
                はじめる
              </Big>
            )}
          </Middle>
        )}
        {scene === 'part' && parts[part] && (
          <>
            <div className="absolute inset-x-0 top-11.5 z-4">
              <Tabs name="どこを選ぶか" all={parts} now={parts[part].id} choose={(id) => setPart(parts.findIndex((part) => part.id === id))} />
            </div>
            <div key={part} className="absolute top-31 left-106 w-108">
              <Up>
                <Heading size={36}>{parts[part].ask}</Heading>
              </Up>
              <div className="setup-tiles mt-5 grid grid-cols-4 gap-2.5">
                {parts[part].choices.map((choice) => (
                  <Choice
                    key={choice.id}
                    name={choice.name}
                    color={choice.color}
                    picture={choice.picture && `${import.meta.env.BASE_URL}parts/${choice.picture}.png`}
                    chosen={choice.has(look)}
                    choose={() => {
                      wear(choice.put(look))
                      if (parts[part]!.id === 'hair') director.startle(performance.now() / 1000)
                    }}
                  />
                ))}
              </div>
            </div>
            <Foot>
              <Soft onClick={() => (part ? setPart(part - 1) : go('greet'))}>戻る</Soft>
              <div className="flex gap-2.5">
                <Soft
                  onClick={() => {
                    wear(surprise(parts, look))
                    director.startle(performance.now() / 1000)
                  }}
                >
                  おまかせ
                </Soft>
                <Strong onClick={() => (part + 1 < parts.length ? setPart(part + 1) : go('ok'))}>つぎへ</Strong>
              </div>
            </Foot>
          </>
        )}
        {scene === 'ok' && (
          <Middle top={392}>
            <Heading size={48}>これでいい？</Heading>
            <div className="mt-7.5 flex gap-3">
              <Big soft onClick={() => go('part')}>
                もう少し直す
              </Big>
              <Big onClick={() => go('hello')}>これでいい</Big>
            </div>
          </Middle>
        )}
        {scene === 'hello' && (
          <Middle top={358}>
            <Heading size={56}>はじめまして</Heading>
            <Text size={20}>
              あなたのパソコンに暮らす、
              <br />
              ちょっとポンコツなAIアシスタントです。
            </Text>
            <Big className="mt-6" onClick={() => go('about')}>
              つづける
            </Big>
          </Middle>
        )}
        {scene === 'about' && (
          <>
            {/* The captions come and go in time with the play. Here they are to be read at once. */}
            <p className="sr-only">{CAPTIONS.map(([, , text]) => text).join('')}</p>
            <Foot>
              <Soft onClick={() => go('hello')}>戻る</Soft>
              <Strong onClick={() => go('name')}>つづける</Strong>
            </Foot>
          </>
        )}
        {scene === 'name' && (
          <Ask
            title="名前をつけましょう"
            label="anoneの名前"
            value={name}
            change={(value) => {
              setName(value)
              director.attend({ typed: value !== '' })
            }}
            back={() => go('about')}
            save={() => host.callNewborn(name)}
            done={() => {
              director.cheer(performance.now() / 1000)
              director.attend({ typed: person !== '' })
              go('person')
            }}
          />
        )}
        {scene === 'person' && (
          <Ask
            title="あなたの名前は？"
            label="あなたの名前"
            above={<Tag>{newborn?.name ?? name}</Tag>}
            value={person}
            change={(value) => {
              setPerson(value)
              director.attend({ typed: value !== '' })
            }}
            back={() => go('name')}
            save={() => host.introduce(person)}
            done={() => {
              director.cheer(performance.now() / 1000)
              go(afterNames)
            }}
          />
        )}
        {scene === 'model' && offer && <Model offer={offer} director={director} back={() => go('person')} done={() => go('yours')} />}
        {scene === 'yours' && <Yours director={director} back={() => go(afterNames === 'model' ? 'model' : 'person')} />}
      </div>
    </main>
  )
}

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

function Ask({ title, label, above, value, change, back, save, done }: AskProps) {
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

/** What finds the words. It may still be coming in when the person goes on. */
function Model({ offer, director, back, done }: { offer: Offer; director: Director; back: () => void; done: () => void }) {
  const { busy, error, run } = useAction()
  const installs = offer.getting !== null
  useEffect(() => director.attend({ installs }), [director, installs])
  return (
    <>
      <Middle top={212}>
        <Heading size={36}>言語モデルをインストール</Heading>
        <Text size={16}>
          返事は、このPCの中で作ります。
          <br />
          インストールしなくても、決まった言い方で返事をします。
        </Text>
        <div className="mt-5 w-160 rounded-[20px] bg-panel px-6 py-4.5 text-left text-sm text-sub">
          <p className="flex items-baseline justify-between gap-4 text-[15px]">
            <span className="text-lg font-semibold text-ink">{offer.name}</span>
            {offer.madeBy}・約{mb(offer.bytes)}
          </p>
          <p className="mt-2">{offer.terms}</p>
          <p className="mt-1.5 break-all select-text">{offer.termsPage}</p>
        </div>
        <div className="mt-3">
          <Problem text={error ?? (offer.failed && FAILED[offer.failed])} />
          {installs && <p className="text-sm text-sub">先に進んでも、インストールは続きます。</p>}
          {offer.inUse && <p className="text-sm text-sub">インストールしました。</p>}
        </div>
      </Middle>
      <Foot>
        <Soft onClick={back}>戻る</Soft>
        <div className="flex items-center gap-2.5">
          {installs && (
            <>
              <progress className="setup-progress" aria-label="インストール中" max={offer.bytes} value={offer.getting!} />
              <span className="w-11 text-right text-sm">{Math.floor((offer.getting! / offer.bytes) * 100)}%</span>
            </>
          )}
          {installs || offer.inUse ? (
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

function Yours({ director, back }: { director: Director; back: () => void }) {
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
function Unreadable() {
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

const Middle = ({ top, children }: { top: number; children: React.ReactNode[] }) => (
  <div className="absolute inset-x-15 flex flex-col items-center text-center" style={{ top }}>
    {children.map((child, i) => (
      <Up key={i} i={i}>
        {child}
      </Up>
    ))}
  </div>
)

/** Comes up into its place, one after the other. */
const Up = ({ i = 0, children }: { i?: number; children: React.ReactNode }) => (
  <div className="setup-up" style={{ '--i': i } as React.CSSProperties}>
    {children}
  </div>
)

const Foot = ({ children }: { children: React.ReactNode }) => (
  <div className="absolute inset-x-7 bottom-7 flex items-center justify-between">{children}</div>
)

const Heading = ({ size, children }: { size: number; children: React.ReactNode }) => (
  <h1 className="leading-[1.3] font-bold tracking-[-0.01em]" style={{ fontSize: size }}>
    {children}
  </h1>
)

const Text = ({ size, children }: { size: number; children: React.ReactNode }) => (
  <p className="mt-3 leading-[1.75] text-sub" style={{ fontSize: size }}>
    {children}
  </p>
)

const Tag = ({ children }: { children: React.ReactNode }) => (
  <span className="rounded-xl bg-paper px-3 py-0.5 text-sm font-semibold ring ring-line">
    <Name>{children}</Name>
  </span>
)

const Round = ({ className, ...props }: ComponentProps<'button'>) => (
  <button
    type="button"
    className={`rounded-full px-6.5 font-semibold whitespace-nowrap transition-[background-color,transform,opacity] active:scale-96 disabled:opacity-35 ${className}`}
    {...props}
  />
)
const STRONG = 'bg-ink text-paper hover:bg-ink/85'
const SOFT = 'bg-quiet hover:bg-line'
const Strong = (props: ComponentProps<'button'>) => <Round className={`h-12 min-w-31 ${STRONG}`} {...props} />
const Soft = (props: ComponentProps<'button'>) => <Round className={`h-12 min-w-31 ${SOFT}`} {...props} />
const Big = ({ soft, className = '', ...props }: ComponentProps<'button'> & { soft?: boolean }) => (
  <Round className={`h-13.5 min-w-45 text-lg ${soft ? SOFT : STRONG} ${className}`} {...props} />
)
