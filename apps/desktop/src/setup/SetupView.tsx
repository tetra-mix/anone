import type { Look } from '@anone/contracts'
import { useEffect, useRef, useState } from 'react'
import { Choice } from '../Dressing.tsx'
import { Terms } from '../HomeView.tsx'
import { AddFriend, EnterCode, Houses, InviteCode, TellsFriends, useFaces, useInvite } from '../friends.tsx'
import { type Chattiness, type Manner, type Offer, type Snapshot, type Wardrobe, type Watching, FAILED, host, mb, useAction, useHost } from '../host.ts'
import { NAMES } from '../Manners.tsx'
import { Problem, Row, Rows, Tabs, Toggle } from '../ui.tsx'
import { Director, type Scene } from './director.ts'
import { FIRST, partsOf, surprise } from './looks.ts'
import { Big, Foot, Heading, Middle, Note, Soft, Strong, Tag, Text, Up } from './pieces.tsx'
import { PARTS as SCENES } from './play.ts'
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
  snapshot: Pick<Snapshot, 'newborn' | 'unreadable' | 'relayOnly' | 'goesByItself'>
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
  const [director] = useState(() => new Director(scene, newborn?.look ?? (scene === 'greet' ? null : FIRST), performance.now() / 1000, still, start?.part))
  const offers = useHost<Offer[]>('offers', host.offers)
  const offerFor = (job: Offer['job']) => {
    const all = offers?.filter((offer) => offer.job === job)
    return all?.find((offer) => offer.getting !== null || offer.waits) ?? all?.find((offer) => offer.inUse) ?? all?.[0]
  }
  const offer = offerFor('words')
  const reader = offerFor('meanings')
  const { watching, readAgain } = useWatching(scene === 'watch' || scene === 'permit')
  const invites = useInvite()
  const [chattiness, setChattiness] = useState<Chattiness>('usual')
  /** What the person wanted when they came to read what friends are told. */
  const [wants, setWants] = useState<'invite' | 'enter'>('invite')
  const friends = newborn?.friends ?? []
  const pane = useRef<HTMLDivElement>(null)
  const parts = wardrobe ? partsOf(wardrobe) : []

  const go = (next: Scene, toPart = 0) => {
    if (goes) return
    director.go(next, performance.now() / 1000, next === 'about' ? toPart : 0)
    setGoes(true)
    setTimeout(() => {
      setScene(next)
      setPart(toPart)
      setGoes(false)
    }, LEAVES)
  }
  // What there is to do after the names. Not every PC has all of it.
  const path: Scene[] = [
    ...(offer ? ['model' as const] : []),
    ...(reader ? ['reader' as const] : []),
    'friends',
    ...(watching?.possible ? ['watch' as const] : []),
    // Only macOS asks, and only for a reason.
    ...(watching?.possible && !watching.mayRead && watching.apps.some((app) => app.allowed) ? ['permit' as const] : []),
    'yours',
  ]
  const after = (from: Scene) => path[path.indexOf(from) + 1]!
  /** None: the name is known to the server by now, and it stays. */
  const before = (from: Scene): Scene | null => path[path.indexOf(from) - 1] ?? (newborn?.registered ? null : 'person')
  const back = (from: Scene) => {
    const to = before(from)
    return to && (() => go(to))
  }
  // Whoever goes on where they were may find that there is no model.
  useEffect(() => {
    if (scene === 'model' && offers && !offer) go(path[0]!)
  })
  const befriend = (to: 'invite' | 'enter') => {
    setWants(to)
    go(newborn?.explained ? to : 'tells')
  }
  // They are together for a moment, and then the friend's home is the first in the list.
  const [met, setMet] = useState(false)
  const newest = friends.at(-1)
  useEffect(() => {
    if (!met || !newest) return
    director.meet(newest.look ?? null, performance.now() / 1000)
    const timer = setTimeout(() => {
      setMet(false)
      go('houses')
    }, 2600)
    return () => clearTimeout(timer)
  }, [met, newest?.userId])
  const list = useRef<HTMLDivElement>(null)
  const faces = useFaces(list, `${scene} ${friends.length}`)
  useEffect(() => {
    if (scene !== 'houses') return
    director.list(
      faces.map(({ id, at }) => ({ id, at, look: friends.find((friend) => friend.userId === id)?.look ?? null })),
      performance.now() / 1000,
    )
  }, [scene, faces])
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
  // One part of the introduction after the other, each when the person asks for it.
  const tell = (next: number) => {
    director.go('about', performance.now() / 1000, next)
    setPart(next)
  }

  return (
    <main className="relative h-full overflow-hidden bg-paper select-none">
      <Theater director={director} still={still} />
      <div data-tauri-drag-region className="absolute inset-x-0 top-0 z-3 h-11" />
      <div key={scene} ref={pane} tabIndex={-1} data-goes={goes || undefined} className="setup-pane absolute inset-0 z-1 outline-none">
        {scene === 'greet' && (
          <Middle top={338}>
            <Heading size={46}>どんな子と暮らしますか？</Heading>
            <Text size={18}>あなただけのAIアシスタントを作りましょう</Text>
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
                {parts[part].note && <Note>{parts[part].note(look)}</Note>}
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
              <Big onClick={() => go('manner')}>これでいい</Big>
            </div>
          </Middle>
        )}
        {scene === 'manner' && <HowItTalks director={director} back={() => go('ok')} done={() => go('chatter')} />}
        {scene === 'chatter' && (
          <HowMuchItTalks director={director} chosen={chattiness} choose={setChattiness} back={() => go('manner')} done={() => go('hello')} />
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
            <div className="absolute inset-x-10 top-[478px] text-center" aria-live="polite">
              <Up key={part}>
                <Heading size={30}>
                  {SCENES[part]!.text.split(/(?<=、)/).map((words) => (
                    <span key={words} className="inline-block">
                      {words}
                    </span>
                  ))}
                </Heading>
              </Up>
            </div>
            <Foot>
              <Soft onClick={() => (part ? tell(part - 1) : go('hello'))}>戻る</Soft>
              <div className="flex gap-2.5" role="img" aria-label={`${SCENES.length}つのうちの${part + 1}つめ`}>
                {SCENES.map(({ text }, i) => (
                  <span key={text} className={`size-2 rounded-full transition-colors ${i === part ? 'bg-ink' : 'bg-line'}`} />
                ))}
              </div>
              <Strong onClick={() => (part + 1 < SCENES.length ? tell(part + 1) : go('name'))}>つぎへ</Strong>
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
            back={() => go('about', SCENES.length - 1)}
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
              go(path[0]!)
            }}
          />
        )}
        {scene === 'model' && offer && (
          <Model
            title="言語モデルをインストール"
            offer={offer}
            director={director}
            back={back('model')}
            done={() => go(after('model'))}
          >
            返事は、このPCの中で作ります。
            <br />
            インストールしなくても、決まった言い方で返事をします。
          </Model>
        )}
        {scene === 'reader' && reader && (
          <Model
            title="埋め込みモデルをインストール"
            offer={reader}
            director={director}
            back={back('reader')}
            done={() => go(after('reader'))}
          >
            言い方が違っても、前のことを思い出せるようになります。
            <br />
            このPCの中だけで動き、画面の文字を読むときにも使います。
          </Model>
        )}
        {scene === 'friends' && (
          <>
            <AddFriend invite={() => befriend('invite')} enter={() => befriend('enter')} />
            <Foot>
              <Back go={back('friends')} />
              <Soft onClick={() => go(after('friends'))}>{invites.invite || friends.length ? 'つぎへ' : 'あとで'}</Soft>
            </Foot>
          </>
        )}
        {scene === 'tells' && (
          <>
            <TellsFriends />
            <Foot>
              <Soft onClick={() => go('friends')}>戻る</Soft>
              <Strong
                onClick={async () => {
                  await host.hasExplainedSharing()
                  go(wants)
                }}
              >
                つぎへ
              </Strong>
            </Foot>
          </>
        )}
        {scene === 'invite' && (
          <>
            <InviteCode invites={invites} hides={snapshot.relayOnly} copied={() => director.run(performance.now() / 1000)} />
            <Foot>
              <Soft onClick={() => go('friends')}>戻る</Soft>
              {invites.error && !invites.invite ? (
                <div className="flex gap-2.5">
                  <Soft onClick={() => go(after('friends'))}>あとで</Soft>
                  <Strong disabled={invites.busy} onClick={() => void invites.make()}>
                    もう一度
                  </Strong>
                </div>
              ) : (
                <Strong disabled={!invites.invite} onClick={() => go(friends.length ? 'houses' : after('friends'))}>
                  つぎへ
                </Strong>
              )}
            </Foot>
          </>
        )}
        {scene === 'enter' && (
          <>
            <EnterCode
              hides={snapshot.relayOnly}
              redeem={host.join}
              befriended={() => {
                setMet(true)
              }}
            />
            <Foot>
              <Soft onClick={() => go('friends')}>戻る</Soft>
              <Soft onClick={() => go(friends.length ? 'houses' : after('friends'))}>{friends.length ? 'つぎへ' : 'あとで'}</Soft>
            </Foot>
          </>
        )}
        {scene === 'houses' && (
          <>
            <Houses
              homes={friends.map((friend) => ({ id: friend.userId, person: friend.name, mascot: friend.mascotName, now: `${friend.mascotName}と暮らしています` }))}
              byItself={snapshot.goesByItself}
              canGo={(id) => (id === newborn?.sentTo ? 'このあと行きます' : '遊びに行く')}
              go={async (id) => {
                await host.visit(id)
                director.cheer(performance.now() / 1000)
              }}
              scroller={list}
            />
            <Foot>
              <Soft onClick={() => go('friends')}>戻る</Soft>
              <Strong onClick={() => go(after('friends'))}>つぎへ</Strong>
            </Foot>
          </>
        )}
        {scene === 'watch' && watching && (
          <WhatToWatch
            watching={watching}
            changed={readAgain}
            director={director}
            back={() => go(friends.length ? 'houses' : 'friends')}
            done={() => go(after('watch'))}
          />
        )}
        {scene === 'permit' && watching && (
          <Permit
            isGiven={watching.mayRead}
            director={director}
            back={() => go('watch')}
            done={() => go('yours')}
          />
        )}
        {scene === 'yours' && <Yours director={director} back={() => go(path.includes('permit') ? 'permit' : path.at(-2)!)} />}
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

/** A model to get. It may still be coming in when the person goes on. */
function Model({ title, offer, director, back, done, children }: { title: string; offer: Offer; director: Director; back: (() => void) | null; done: () => void; children: React.ReactNode }) {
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
const Back = ({ go }: { go: (() => void) | null }) => (go ? <Soft onClick={go}>戻る</Soft> : <span />)

/** One sentence below the other. */
const inLines = (text: string) => text.replace(/([。！])(?=.)/g, '$1\n')

const WORDS = 'flex w-full items-center rounded-[18px] bg-field px-5.5 font-semibold transition-colors not-aria-checked:hover:bg-line aria-checked:bg-own motion-reduce:transition-none'

/** How it talks. It says something in each way as soon as that is chosen. */
function HowItTalks({ director, back, done }: { director: Director; back: () => void; done: () => void }) {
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
function HowMuchItTalks({ director, chosen, choose, back, done }: { director: Director; chosen: Chattiness; choose: (to: Chattiness) => void; back: () => void; done: () => void }) {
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
function useWatching(often: boolean) {
  const [watching, setWatching] = useState<Watching | null>(null)
  const readAgain = () => host.watching().then(setWatching, () => {})
  useEffect(() => {
    void readAgain()
    const timer = often ? setInterval(readAgain, 1500) : undefined
    return () => clearInterval(timer)
  }, [often])
  return { watching, readAgain }
}

function WhatToWatch({ watching, changed, director, back, done }: { watching: Watching; changed: () => Promise<void>; director: Director; back: () => void; done: () => void }) {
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
function Permit({ isGiven, director, back, done }: { isGiven: boolean; director: Director; back: () => void; done: () => void }) {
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
