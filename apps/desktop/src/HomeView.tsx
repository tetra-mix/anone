import type { Friend, Look, ReceiveMode, State, Visit } from '@anone/contracts'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useRef, useState } from 'react'
import { Dressing, trying } from './Dressing.tsx'
import { News } from './GiftView.tsx'
import { Hills } from './home/Hills.tsx'
import { type Cast, type Place, Room } from './home/room.ts'
import { type Gift, type Inside, type Offer, type Snapshot, type Wardrobe, FAILED, host, mb, useAction, useHost } from './host.ts'
import { Manners } from './Manners.tsx'
import { Theater } from './setup/Theater.tsx'
import './setup/setup.css'
import { SizeView, sideOf } from './SizeView.tsx'
import { Button, Card, Dot, Field, Guests, Link, Name, Page, Problem, Row, Rows, Tabs, Toggle, whoAnswers } from './ui.tsx'
import { WatchView } from './WatchView.tsx'

export function HomeView() {
  const snapshot = useHost('snapshot', host.snapshot)
  // Whoever has just been registered with the code of a friend goes on where they were.
  const tab = useRef<Tab>('home')
  if (!snapshot) return <Page>{null}</Page>
  if (snapshot.outdated) return <Page title="アプリを更新してください">{null}</Page>
  if (snapshot.rejected) return <Rejected />
  // Nobody lives here any more. Another window is for that.
  if (!snapshot.signedIn) return <Page>{null}</Page>
  if (!snapshot.state) return <Page title={snapshot.online ? '開いています…' : 'つながるのを待っています…'}>{null}</Page>
  return <House snapshot={snapshot} state={snapshot.state} start={tab.current} went={(to) => (tab.current = to)} />
}

const Section = ({ title, children }: { title: string; children: React.ReactNode }) => (
  <section className="space-y-3">
    <h2 className="px-1 font-semibold">{title}</h2>
    {children}
  </section>
)

export function Rejected() {
  const { busy, error, run } = useAction()
  return (
    <Page title="登録が見つかりません">
      <Problem text={error} />
      <div className="text-center">
        <Button big primary disabled={busy} onClick={() => run(host.signOut)}>
          はじめからやり直す
        </Button>
      </div>
    </Page>
  )
}

type Tab = 'home' | 'friends' | 'settings'

/** Where they are in the window. The one on the desktop comes from there, see FEET in windows.rs. */
const ALONE: Place = [222, 452, 385]
const TOGETHER: [own: Place, guest: Place] = [
  [122, 446, 232],
  [312, 446, 232],
]
const MIDDLE: Place = [450, 338, 385]
/** In front of the hills, where the two of the introduction are too. */
const ON_HILLS: [own: Place, friend: Place] = [
  [332, 306, 211],
  [557, 306, 211],
]
const STILL = '(prefers-reduced-motion: reduce)'
const seconds = () => performance.now() / 1000

/** While this window is open, the mascots are in it. */
export function House({ snapshot, state, start = 'home', went }: { snapshot: Snapshot; state: State; start?: Tab; went?: (to: Tab) => void }) {
  const { me } = state
  const [tab, setTab] = useState<Tab>(start)
  const [wardrobe, setWardrobe] = useState<Wardrobe | null>(null)
  const [dressing, setDressing] = useState<'parts' | 'last' | null>(null)
  const [look, setLook] = useState<Look | null>(null)
  /** None: a friend is being added. */
  const [chosen, setChosen] = useState<string | null>(state.friends[0]?.userId ?? null)
  /** What is being written for a friend, and not given to the mascot yet. */
  const [draft, setDraft] = useState<string | null>(null)
  const [still] = useState(() => matchMedia(STILL).matches)
  const [room] = useState(() => new Room(still))
  const offers = useHost<Offer[]>('offers', host.offers)
  const inside = useInside()
  const [isExplained, setExplained] = useState(true)
  const gift = useHost<Gift | null>('gift', host.gift)
  const [size, setSize] = useState<number | null>(null)
  useEffect(() => void host.mascotSize().then(setSize, () => {}), [])
  const [tries, setTries] = useState<string | null>(null)
  // It may have got something since this window was opened.
  useEffect(() => {
    if (!dressing) void host.wardrobe().then(setWardrobe)
  }, [gift?.id, dressing])
  useEffect(() => void host.isSharingExplained().then(setExplained, () => {}), [])

  const dress = async (thing: string | null) => {
    const now = (await host.wardrobe().catch(() => null)) ?? wardrobe
    if (!now) return
    setWardrobe(now)
    setTries(thing)
    setLook(trying(now, me.look, thing))
    setDressing('parts')
  }
  // The person has said so beside the mascot, before or while this window is open. It may still be on its way in here.
  const isHere = snapshot.here.includes(me.mascotId)
  const latest = useRef(dress)
  latest.current = dress
  useEffect(() => {
    if (!isHere) return
    const take = () => void host.takeTry().then((thing) => (thing ? latest.current(thing) : undefined))
    const listening = listen('tries', take)
    void listening.then(take)
    return () => void listening.then((stop) => stop())
  }, [isHere])

  const own = inside.find((one) => one.place === 'own')
  const guest = inside.find((one) => one.place === 'guest')
  const friend = state.friends.find((one) => one.userId === chosen)
  const friends = state.friends.length
  // A new one is the one to look at, and after the last one there is nobody.
  const known = useRef(state.friends)
  useEffect(() => {
    const added = state.friends.find((one) => !known.current.some((before) => before.userId === one.userId))
    known.current = state.friends
    if (added) setChosen(added.userId)
    else setChosen((id) => (id && !state.friends.some((one) => one.userId === id) ? (state.friends[0]?.userId ?? null) : id))
  }, [state.friends])

  const cast = castOf()
  const places = JSON.stringify(cast)
  useEffect(() => {
    room.set(JSON.parse(places) as Cast[], seconds())
    room.setTalk(tab === 'friends' && friends === 0, seconds())
  }, [room, places, tab, friends])
  useEffect(() => {
    for (const { mascotId, says } of inside) room.say(mascotId, says, seconds())
  }, [room, inside])
  const note = tab === 'friends' && friend && own ? (draft ?? friend.note ?? '').trim() : ''
  useEffect(() => {
    // What it is to take along is there to be seen for as long as the friend is.
    room.keep(me.mascotId, note && shortened(note))
  }, [room, me.mascotId, note])

  function castOf(): Cast[] {
    if (tab === 'friends' && !dressing) {
      const [left, right] = ON_HILLS
      const look = friend && (friend.look !== undefined ? friend.look : state.visits.find((v) => v.mascotId === friend.mascotId)?.look)
      return [
        ...(own ? [{ id: own.mascotId, look: own.look, at: left, yaw: friend || !friends ? 26 : 0, falls: true }] : []),
        ...(friend && look !== undefined ? [{ id: friend.mascotId, look, at: right, yaw: -28 }] : []),
      ]
    }
    if (dressing) {
      return own ? [{ id: own.mascotId, look: look ?? own.look, at: dressing === 'last' ? MIDDLE : ALONE, yaw: dressing === 'last' ? 0 : 20, falls: true }] : []
    }
    // There they are as large as on the desktop.
    const isLifeSize = tab === 'settings' && size !== null
    const [left, right] = (own && guest ? TOGETHER : [ALONE, ALONE]).map(([x, y, side]): Place => [x, y, isLifeSize ? sideOf(size) : side]) as [Place, Place]
    return [
      ...(own ? [{ id: own.mascotId, look: own.look, at: left, yaw: guest ? 26 : 0, falls: true, attends: !guest, isLifeSize }] : []),
      ...(guest ? [{ id: guest.mascotId, look: guest.look, at: right, yaw: own ? -28 : 0, attends: !own, isLifeSize }] : []),
    ]
  }

  const hasTalks = me.remembers !== undefined && !snapshot.ownHead
  const hasOffers = snapshot.ownHead && offers !== null && offers.some((offer) => offer.job === 'words')
  const isGetting = Boolean(offers?.some((offer) => offer.getting !== null))
  const tabs: { id: Tab; name: string }[] = [
    { id: 'home', name: 'ホーム' },
    { id: 'friends', name: '友達' },
    { id: 'settings', name: '設定' },
  ]
  const go = (next: Tab) => {
    setTab(next)
    went?.(next)
    setDraft(null)
  }
  const canDress = wardrobe !== null && snapshot.here.includes(me.mascotId)
  const isDressing = dressing !== null && canDress

  return (
    <main
      className="relative h-full overflow-hidden bg-paper select-none"
      onPointerMove={(e) => {
        const { left, top } = e.currentTarget.getBoundingClientRect()
        room.look([e.clientX - left, e.clientY - top])
      }}
      onPointerLeave={() => room.look(null)}
    >
      {tab === 'friends' && !isDressing && <Hills />}
      <Theater director={room} still={still} />
      <div data-tauri-drag-region className="absolute inset-x-0 top-0 z-3 h-11" />
      {isDressing ? (
        <div className="absolute inset-0 z-4">
          <Dressing
            wardrobe={wardrobe}
            me={me}
            room={room}
            tries={tries}
            wear={setLook}
            isLast={dressing === 'last'}
            setLast={(isLast) => setDressing(isLast ? 'last' : 'parts')}
            done={() => {
              setDressing(null)
              setLook(null)
            }}
          />
        </div>
      ) : (
        <>
          <div className="absolute inset-x-0 top-11.5 z-4">
            <Tabs name="家" all={tabs} now={tab} choose={go} />
          </div>
          {tab !== 'friends' && (
            <>
              <Inhabitants cast={cast} inside={inside} />
              {!snapshot.here.includes(me.mascotId) && !guest && <p className="absolute top-90 left-10 w-91 text-center text-sub">いまは留守です</p>}
              <div key={tab} className="setup-up absolute top-25 right-0 bottom-0 left-104 z-4 flex flex-col gap-8 overflow-y-auto pt-3 pr-11 pb-10">
                {!snapshot.saved && <Problem text="登録を保存できませんでした。アプリを閉じると、この子に会えなくなります。" />}
                {snapshot.drawnSimply && <Problem text="3Dの絵を描けないので、仮の絵で出しています。" />}
                {tab === 'home' && (
                  <div className="flex grow flex-col justify-center gap-7 pb-14">
                    <header className="space-y-1">
                      <h1 className="text-[44px] leading-tight font-bold tracking-[-0.01em] break-words">{me.mascotName}</h1>
                      <p className="text-sub">{snapshot.online ? whereIs(snapshot, state) : 'つなぎ直しています'}</p>
                    </header>
                    <div className="flex flex-wrap gap-2.5">
                      <Button primary big onClick={() => void host.openDiary()}>
                        日記を読む
                      </Button>
                      {canDress && (
                        <Button big onClick={() => dress(null)}>
                          着せ替える
                          {wardrobe.wear.slots.some(({ assets }) => assets.some((asset) => asset.isNew)) && <Dot />}
                        </Button>
                      )}
                    </div>
                    {gift && canDress && (
                      <Card>
                        <News key={gift.id} gift={gift} />
                      </Card>
                    )}
                    {/* There is nobody to tell before. */}
                    {!isExplained && friends > 0 && <Tells name={me.mascotName} done={() => setExplained(true)} />}
                    {friends > 0 && <Comings state={state} />}
                  </div>
                )}
                {tab === 'settings' && (
                  <>
                    {size !== null && (
                      <Section title="大きさ">
                        <SizeView size={size} isSeen={cast.length > 0} change={setSize} />
                      </Section>
                    )}
                    {hasTalks && (
                      <Section title="会話">
                        <Remembers on={me.remembers!} />
                        {me.answersBy && <p className="px-1 text-[13px] text-sub">{whoAnswers(me.answersBy)}</p>}
                      </Section>
                    )}
                    {snapshot.ownHead && (
                      <Section title="話し方">
                        <Manners name={me.mascotName} />
                      </Section>
                    )}
                    {hasOffers && (
                      <Section title="言語モデル">
                        <Offers offers={offers.filter((offer) => offer.job === 'words')} isBusy={isGetting} />
                      </Section>
                    )}
                    {hasOffers && (
                      <Section title="記憶の検索">
                        <Readers offers={offers.filter((offer) => offer.job === 'meanings')} isBusy={isGetting} />
                      </Section>
                    )}
                    {snapshot.ownHead && (
                      <Section title="画面の読み取り">
                        <WatchView name={me.mascotName} />
                      </Section>
                    )}
                  </>
                )}
              </div>
            </>
          )}
          {tab === 'friends' && (
            <>
              {friends > 0 && <Faces friends={state.friends} chosen={friend?.userId ?? null} choose={(id) => (setChosen(id), setDraft(null))} />}
              <div className="setup-up absolute inset-x-0 top-[392px] bottom-0 z-4 overflow-y-auto px-15 pt-5 pb-8">
                <h1 className="text-center text-[26px] leading-snug font-bold text-balance">
                  {friend ? about(friend, state) : '友達のanoneと、ときどきおしゃべり。'}
                </h1>
                <div className="mt-5 space-y-5">
                  {friend ? (
                    <FriendCard key={friend.userId} friend={friend} state={state} typed={setDraft} />
                  ) : (
                    // A code that was used is of no use any more.
                    <Invites key={friends} alone={snapshot.alone} />
                  )}
                  {/* Also before the first friend, so that one knows of it before connecting. */}
                  {snapshot.ownHead && !friend && <RelayOnly on={snapshot.relayOnly} />}
                </div>
              </div>
            </>
          )}
        </>
      )}
    </main>
  )
}

/** Who is in this window. They come in as soon as it is there to be seen, and go out while it is put away. */
function useInside(): Inside[] {
  const inside = useHost<Inside[]>('indoors', host.indoors)
  useEffect(() => {
    const tell = () => void host.comeIn(!document.hidden)
    tell()
    document.addEventListener('visibilitychange', tell)
    return () => document.removeEventListener('visibilitychange', tell)
  }, [])
  return inside ?? NOBODY
}
const NOBODY: Inside[] = []

/** A bubble is no place for a long letter. */
const shortened = (note: string) => ([...note].length > 30 ? `${[...note].slice(0, 29).join('')}…` : note)

function about(friend: Friend, { me, visits }: State) {
  const isHere = visits.some((v) => v.mascotId === friend.mascotId && v.hostId === me.userId && v.state === 'active')
  return isHere ? `${friend.mascotName}が遊びに来ています。` : `${friend.name}と暮らす、${friend.mascotName}です。`
}

/** What one presses to talk to them, over the picture of each. */
const Inhabitants = ({ cast, inside }: { cast: Cast[]; inside: Inside[] }) =>
  inside.map(({ mascotId, name, place }) => {
    const [x, y, side] = cast.find((one) => one.id === mascotId)?.at ?? ALONE
    return (
      <div key={mascotId}>
        <button
          type="button"
          aria-label={`${name}に話しかける`}
          title={`${name}に話しかける`}
          className="absolute z-3 cursor-pointer rounded-[40%]"
          style={{ left: x - side * 0.3, top: y - side * 0.62, width: side * 0.6, height: side * 0.64 }}
          onClick={() => void host.talkIndoors(mascotId, [x, y])}
        />
        {inside.length > 1 && (
          <p className="absolute z-3 w-44 text-center text-sm font-semibold" style={{ left: x - 88, top: y + 14 }}>
            <Name guest={place === 'guest'}>{name}</Name>
          </p>
        )}
      </div>
    )
  })

/** Which friend to look at, or to add one. */
const Faces = ({ friends, chosen, choose }: { friends: Friend[]; chosen: string | null; choose: (id: string | null) => void }) => (
  <div role="group" aria-label="友達" className="absolute inset-x-15 top-83 z-4 flex justify-center-safe gap-2 overflow-x-auto p-1">
    {[...friends, null].map((friend) => (
      <button
        key={friend?.userId ?? 'new'}
        type="button"
        aria-pressed={(friend?.userId ?? null) === chosen}
        className="min-h-9 shrink-0 rounded-full bg-paper/75 px-4 text-sm font-semibold transition-colors hover:bg-paper aria-pressed:bg-ink aria-pressed:text-paper motion-reduce:transition-none"
        onClick={() => choose(friend?.userId ?? null)}
      >
        {friend ? <Name guest>{friend.mascotName}</Name> : '＋ 友達を増やす'}
      </button>
    ))}
  </div>
)

/** Who is out, who is here, and whether anyone may come. */
function Comings({ state }: { state: State }) {
  const untold = state.friends.filter((f) => f.receive === 'ask')
  return (
    <div className="space-y-3">
      {untold.length > 0 && <Told friends={untold} />}
      {state.visits
        .filter((v) => v.state !== 'closed')
        .map((visit) => (
          <VisitCard key={visit.id} visit={visit} state={state} />
        ))}
      <Rest until={state.me.restUntil} />
    </div>
  )
}

/** Where it has gone is for the card below, and only when asked. */
function whereIs(snapshot: Snapshot, { me, visits }: State) {
  if (snapshot.here.includes(me.mascotId)) return 'おうちにいます'
  return visits.some((v) => v.mascotId === me.mascotId && v.state !== 'closed') ? 'おでかけ中です' : null
}

/** What finds the words. Without one of them, they are taken from a list. `isBusy`: one of all the models is coming already. */
export function Offers({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  const used = offers.find((offer) => offer.inUse)
  return (
    <>
      <p className="px-1 text-sm text-sub">
        {used
          ? `${used.name}が、このPCの中で返事を作ります。`
          : 'インストールすると、会話に合わせて返事ができるようになります。返事は、このPCの中で作ります。'}
        話したことは、モデルの開発元には届きません。
      </p>
      <OfferRows offers={offers} isBusy={isBusy} />
    </>
  )
}

/** What finds a memory by what it means. Without it, only the same letters count. */
export function Readers({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  return (
    <>
      <p className="px-1 text-sm text-sub">
        {offers.some((offer) => offer.inUse)
          ? '言い方が違っても、前のことを思い出せます。'
          : 'インストールすると、言い方が違っても、前のことを思い出せるようになります。'}
        このPCの中だけで動き、画面の文字を読むときにも使います。
      </p>
      <OfferRows offers={offers} isBusy={isBusy} />
    </>
  )
}

function OfferRows({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  const { busy, error, run } = useAction()
  const used = offers.find((offer) => offer.inUse)
  return (
    <>
      <Rows>
        {offers.map((offer) => (
          <OfferRow key={offer.id} offer={offer} get={used ? '切り替える' : 'インストール'} primary={!used} waits={isBusy} />
        ))}
      </Rows>
    </>
  )
}

/** One model, with all that the person should know before they get it. */
export function OfferRow({ offer, get, primary, waits }: { offer: Offer; get: string; primary: boolean; waits: boolean }) {
  const { busy, error, run } = useAction()
  return (
    <div className="space-y-3">
      <Row title={offer.name} hint={`${offer.madeBy}・${mb(offer.bytes)}・使用メモリ 約${offer.needsMb}MB`}>
        {offer.getting !== null ? (
          <Button onClick={() => run(host.stopOffer)}>中止</Button>
        ) : offer.inUse ? (
          <Button disabled={busy} onClick={() => run(() => host.removeOffer(offer.id))}>
            削除
          </Button>
        ) : (
          <Button primary={primary} disabled={busy || waits} onClick={() => run(() => host.getOffer(offer.id))}>
            {get}
          </Button>
        )}
      </Row>
      {offer.getting !== null && (
        <div
          role="progressbar"
          aria-label={`${offer.name}をインストールしています`}
          aria-valuenow={Math.floor((offer.getting / offer.bytes) * 100)}
          className="h-2.5 overflow-hidden rounded-full bg-line"
        >
          <div className="h-full rounded-full bg-ink transition-[width]" style={{ width: `${(offer.getting / offer.bytes) * 100}%` }} />
        </div>
      )}
      <p className="text-xs break-words text-sub select-text">
        使うときの条件: {offer.terms} {offer.termsPage}
      </p>
      <Problem text={offer.failed && FAILED[offer.failed]} />
      <Problem text={error} />
    </div>
  )
}

/** Said once, as soon as there is a friend. */
export function Tells({ name, done }: { name: string; done: () => void }) {
  const { busy, error, run } = useAction()
  return (
    <Card>
      <p className="text-lg font-bold">日記のことを、友達に話します</p>
      <p className="text-sm text-sub">
        {name}は、日記に書いたことを、10分たってから、友達とその子に話します。話してほしくないことは、日記の文を押して「友達に話さない」を選んでください。
      </p>
      <Button primary disabled={busy} onClick={async () => (await run(host.hasExplainedSharing)) && done()}>
        わかった
      </Button>
      <Problem text={error} />
    </Card>
  )
}

export function VisitCard({ visit, state }: { visit: Visit; state: State }) {
  const { busy, error, run } = useAction()
  const [asked, setAsked] = useState(false)
  const isOwner = visit.ownerId === state.me.userId
  const who = isOwner ? visit.mascotName : `${visit.ownerName}の${visit.mascotName}`
  const act = (action: Parameters<typeof host.act>[2]) => run(() => host.act(visit.mascotId, visit.id, action))

  const text = {
    preparing: isOwner ? 'はでかけるところです' : 'がこちらに向かっています',
    connecting: isOwner ? 'はでかけるところです' : 'がこちらに向かっています',
    active: isOwner ? (asked ? `は${visit.hostName}のところ` : 'はおでかけ中') : 'が来ています',
    returning: 'が帰り道です',
    closed: '',
  }[visit.state]

  return (
    <Card>
      <p className="font-semibold">
        <Name guest={!isOwner}>{who}</Name>
        {text}
        {visit.called && <span className="ml-3 inline-block text-sm text-sub">{visit.called === 'coming' ? '帰るって' : 'まだ遊ぶって'}</span>}
      </p>
      {visit.state === 'active' && (
        <div className="flex flex-wrap gap-2">
          {isOwner && !asked && <Button onClick={() => setAsked(true)}>どこ？</Button>}
          {visit.called !== 'coming' && (
            <Button disabled={busy} onClick={() => act(isOwner ? 'call' : 'dismiss')}>
              {isOwner ? 'そろそろ帰っておいで' : '帰してあげる'}
            </Button>
          )}
        </div>
      )}
      <Problem text={error} />
      {!isOwner && visit.state === 'active' && (
        <Words
          label={`${visit.ownerName}に伝えること`}
          hint={`${visit.mascotName}が帰ったとき、そのまま伝わります`}
          saved={visit.reply}
          save={(note) => host.setReply(visit.mascotId, visit.id, note!)}
        />
      )}
    </Card>
  )
}

/** Whether mascots may come at all today. Their owners are not told. */
export const Rest = ({ until }: { until: number | null }) => (
  <Switch label="今日はおやすみ" hint="明日まで誰も来ません。友達には伝わりません。" on={until !== null && Date.now() < until} change={host.rest} />
)

/** Shown before the first friend, too, because that one may learn the address. */
export const RelayOnly = ({ on }: { on: boolean }) => (
  <Switch
    label="友達にIPアドレスを見せない"
    hint="ふだんは友達のPCと直接つながるので、IPアドレスが伝わることがあります。オンにすると、次からサーバーを通してつながります。"
    on={on}
    change={host.setRelayOnly}
  />
)

/** Whether mascots recall what this person has said to them before. */
export const Remembers = ({ on }: { on: boolean }) => (
  <Switch label="会話を記憶する" hint="オフにしても、「前の話」は30日残ります。いつでも消せます。" on={on} change={host.remember} />
)

interface SwitchProps {
  label: string
  hint?: string
  on: boolean
  change: (on: boolean) => Promise<void>
}

export const Switch = (props: SwitchProps) => (
  <Rows>
    <SwitchRow {...props} />
  </Rows>
)

export function SwitchRow({ label, hint, on, change }: SwitchProps) {
  const { busy, error, run } = useAction()
  return (
    <div className="space-y-3">
      <Row title={label} hint={hint}>
        <Toggle on={on} aria-label={label} disabled={busy} onClick={() => run(() => change(!on))} />
      </Row>
      <Problem text={error} />
    </div>
  )
}

/** For friends from before mascots came by themselves. None of theirs comes until this is answered. */
export function Told({ friends }: { friends: Friend[] }) {
  const { busy, error, run } = useAction()
  const answer = (receive: ReceiveMode) =>
    run(async () => {
      for (const friend of friends) await host.setReceive(friend.userId, receive)
    })
  return (
    <Card>
      <h3 className="text-lg font-bold">友達の子が、自分で遊びに来るようになります</h3>
      <Guests />
      <div className="flex flex-wrap gap-2">
        <Button primary disabled={busy} onClick={() => answer('auto')}>
          わかった
        </Button>
        <Button disabled={busy} onClick={() => answer('deny')}>
          来ないでほしい
        </Button>
      </div>
      <Problem text={error} />
    </Card>
  )
}

export function FriendCard({ friend, state, typed }: { friend: Friend; state: State; typed?: (note: string | null) => void }) {
  const [leaves, setLeaves] = useState(false)
  const { busy, error, run } = useAction()
  return (
    <section className="space-y-3">
      <Rows>
        <Words
          label={`${friend.name}に伝えること`}
          hint={`${state.me.mascotName}が次に行ったとき、そのまま伝わります`}
          saved={friend.note}
          save={(note) => host.setNote(friend.userId, note)}
          typed={typed}
          canTakeBack
        />
        <SwitchRow label={`${friend.mascotName}が遊びに来てもいい`} on={friend.receive === 'auto'} change={(on) => host.setReceive(friend.userId, on ? 'auto' : 'deny')} />
        {leaves && (
          <div className="space-y-3">
            <Row title={`${friend.name}と友達をやめますか？`} hint="友達についての日記も消えます。元に戻せません。相手に通知は行きません。" />
            <div className="flex gap-2">
              <Button disabled={busy} onClick={() => run(() => host.unfriend(friend.userId))}>
                友達をやめる
              </Button>
              <Button onClick={() => setLeaves(false)}>やめない</Button>
            </div>
            <Problem text={error} />
          </div>
        )}
      </Rows>
      {!leaves && (
        <Link className="px-1" onClick={() => setLeaves(true)}>
          友達をやめる…
        </Link>
      )}
    </section>
  )
}

interface WordsProps {
  label: string
  hint: string
  saved: string | null
  save: (note: string | null) => Promise<void>
  canTakeBack?: boolean
  /** Hears of each letter. */
  typed?: (note: string | null) => void
}

/** Something that a mascot takes along. When it goes, is up to the mascot. */
function Words({ label, hint, saved, save, canTakeBack, typed }: WordsProps) {
  const [text, setText] = useState(saved ?? '')
  const { busy, error, run } = useAction()
  // It has been told, or was changed elsewhere.
  useEffect(() => setText(saved ?? ''), [saved])
  const note = text.trim() || null
  return (
    <form
      className="space-y-3"
      onSubmit={(e) => {
        e.preventDefault()
        void run(() => save(note))
      }}
    >
      <Field
        label={label}
        hint={hint}
        maxLength={160}
        value={text}
        onChange={(e) => {
          setText(e.target.value)
          typed?.(e.target.value)
        }}
      />
      <Problem text={error} />
      <Button type="submit" disabled={busy || note === saved || (!note && !canTakeBack)}>
        {saved && !note && canTakeBack ? 'やめておく' : 'あずける'}
      </Button>
    </form>
  )
}

export function Invites({ alone }: { alone?: boolean }) {
  const [code, setCode] = useState<string | null>(null)
  const [mine, setMine] = useState<{ code: string; expiresAt: number } | null>(null)
  const make = useAction()
  const redeem = useAction()
  const given = mine && Date.now() < mine.expiresAt ? mine.code : null
  return (
    <section className="space-y-5">
      {given ? (
        <Card>
          <Field label="友達に渡すコード" hint="1人だけ、24時間使えます" readOnly value={given} onFocus={(e) => e.target.select()} />
        </Card>
      ) : null}
      <div className="flex flex-wrap justify-center gap-2.5">
        {/* Only those whom the server knows can invite someone, and it is a friend who lets them in. */}
        {!given && !alone && (
          <Button primary big disabled={make.busy} onClick={() => make.run(async () => setMine(await host.createInvite()))}>
            友達を招待する
          </Button>
        )}
        {code === null && (
          <Button primary={alone} big onClick={() => setCode('')}>
            招待コードを入力
          </Button>
        )}
      </div>
      <Problem text={make.error} />
      {code !== null && (
        <form
          onSubmit={async (e) => {
            e.preventDefault()
            if (await redeem.run(() => (alone ? host.join(code) : host.redeemInvite(code.trim())))) setCode(null)
          }}
        >
          <Card>
            <Field label="もらった招待コード" autoFocus required maxLength={200} autoComplete="off" value={code} onChange={(e) => setCode(e.target.value)} />
            <Guests />
            <Problem text={redeem.error} />
            <div className="flex gap-2">
              <Button primary type="submit" disabled={redeem.busy}>
                友達になる
              </Button>
              <Button onClick={() => setCode(null)}>やめる</Button>
            </div>
          </Card>
        </form>
      )}
    </section>
  )
}
