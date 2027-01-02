import type { Look } from '@anone/contracts'
import { useEffect, useRef, useState } from 'react'
import { Choice } from '../Dressing.tsx'
import { AddFriend, EnterCode, Houses, InviteCode, TellsFriends, useFaces, useInvite } from '../friends.tsx'
import { type Chattiness, type Offer, type Snapshot, type Wardrobe, host, useHost } from '../host.ts'
import { Tabs } from '../ui.tsx'
import { Director, type Scene } from './director.ts'
import { FIRST, partsOf, surprise } from './looks.ts'
import { Big, Foot, Heading, Middle, Note, Soft, Strong, Tag, Text, Up } from './pieces.tsx'
import { PARTS as SCENES } from './play.ts'
import { Ask, Back, HowItTalks, HowMuchItTalks, Model, Permit, Unreadable, WhatToWatch, Yours, useWatching } from './steps.tsx'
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
  snapshot: Pick<Snapshot, 'newborn' | 'unreadable' | 'goesByItself'>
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
  const faces = useFaces(list, [scene, ...friends.map((friend) => friend.userId)].join(' '))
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
                  // If that is not kept, it is only explained once more.
                  await host.hasExplainedSharing().catch(() => {})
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
            <InviteCode invites={invites} copied={() => director.run(performance.now() / 1000)} />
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
              canGo={(id) => (id === newborn?.sentTo ? 'このあと行きます' : true)}
              go={async (id) => {
                await host.visit(id)
                director.cheer(performance.now() / 1000)
              }}
              scroller={list}
              // The last line goes between the two buttons.
              bottom={36}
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
