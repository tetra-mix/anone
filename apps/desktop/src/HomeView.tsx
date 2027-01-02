import type { Friend, Look, State } from '@anone/contracts'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useRef, useState } from 'react'
import { About, LeaveServer, Licenses, Newer, Outdated, useUpdate } from './AboutView.tsx'
import { Dressing, trying } from './Dressing.tsx'
import { ExtensionView, useExtension } from './ExtensionView.tsx'
import { ADDS, CODES, HOUSES, Presence, TELLS, useInvite, useOnline } from './friends.tsx'
import { Comings, FriendCard, Tells } from './home/cards.tsx'
import { Friends, type FriendsPage, LOWER } from './home/Friends.tsx'
import { News } from './GiftView.tsx'
import { Hills } from './home/Hills.tsx'
import { Later, useOnce } from './home/Later.tsx'
import { type Cast, type Place, Room } from './home/room.ts'
import { type Gift, type Inside, type Offer, type Snapshot, type Update, type Wardrobe, host, useAction, useHost } from './host.ts'
import { Chattinesses } from './Chattinesses.tsx'
import { Manners } from './Manners.tsx'
import { Offers, Readers } from './offers.tsx'
import { Theater } from './setup/Theater.tsx'
import './setup/setup.css'
import { SizeView, sideOf } from './SizeView.tsx'
import { Switch } from './Switch.tsx'
import { Button, Card, Dot, Name, Page, Problem, Tabs, whoAnswers } from './ui.tsx'
import { WatchView } from './WatchView.tsx'

export function HomeView() {
  const snapshot = useHost('snapshot', host.snapshot)
  // Whoever has just been registered with the code of a friend goes on where they were.
  const tab = useRef<Tab>('home')
  const [page, setPage] = useState<FriendsPage | null>(null)
  const invites = useInvite()
  const later = useOnce(snapshot?.state?.me.mascotId)
  const update = useUpdate()
  if (!snapshot) return <Page>{null}</Page>
  if (snapshot.outdated) return (
    <Page title="アプリを更新してください">
      <Outdated update={update} />
    </Page>
  )
  if (snapshot.rejected) return <Rejected />
  // Nobody lives here any more. Another window is for that.
  if (!snapshot.signedIn) return <Page>{null}</Page>
  if (!snapshot.state) return <Page title={snapshot.online ? '開いています…' : 'つながるのを待っています…'}>{null}</Page>
  return (
    <House
      snapshot={snapshot}
      state={snapshot.state}
      start={tab.current}
      went={(to) => (tab.current = to)}
      page={page}
      setPage={setPage}
      invites={invites}
      later={later}
      update={update}
    />
  )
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

interface HouseProps {
  snapshot: Snapshot
  state: State
  start?: Tab
  went?: (to: Tab) => void
  /** None: the one that comes first. */
  page: FriendsPage | null
  setPage: (to: FriendsPage | null) => void
  invites: ReturnType<typeof useInvite>
  later: ReturnType<typeof useOnce>
  update: Update | null
}

/** While this window is open, the mascots are in it. */
export function House({ snapshot, state, start = 'home', went, page, setPage, invites, later, update }: HouseProps) {
  const { me } = state
  const [tab, setTab] = useState<Tab>(start)
  const [wardrobe, setWardrobe] = useState<Wardrobe | null>(null)
  const [dressing, setDressing] = useState<'parts' | 'last' | null>(null)
  const [look, setLook] = useState<Look | null>(null)
  /** None: all of the friends. */
  const [chosen, setChosen] = useState<string | null>(null)
  /** What is being written for a friend, and not given to the mascot yet. */
  const [draft, setDraft] = useState<string | null>(null)
  const [hasLicenses, setLicenses] = useState(false)
  const [still] = useState(() => matchMedia(STILL).matches)
  const [room] = useState(() => new Room(still))
  const offers = useHost<Offer[]>('offers', host.offers)
  const { extension, install } = useExtension()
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
  const shown: FriendsPage = page && !(page === 'houses' && !friends) ? page : friends ? 'houses' : 'adds'
  const online = useOnline(tab === 'friends' && friends > 0 && snapshot.online)
  // Whoever gave a code is not waited for any more once a friend has come of it.
  const known = useRef(friends)
  useEffect(() => {
    if (friends > known.current && page === 'invite') {
      invites.renew()
      setPage('houses')
    }
    known.current = friends
  }, [friends])

  const cast = castOf()
  const places = JSON.stringify(cast)
  useEffect(() => {
    room.set(JSON.parse(places) as Cast[], seconds())
  }, [room, places])
  useEffect(() => {
    for (const { mascotId, says } of inside) room.say(mascotId, says, seconds())
  }, [room, inside])
  const note = tab === 'friends' && friend && own ? (draft ?? friend.note ?? '').trim() : ''
  useEffect(() => {
    // What it is to take along is there to be seen for as long as the friend is.
    room.keep(me.mascotId, note && shortened(note))
  }, [room, me.mascotId, note])

  function lookOf(friend: Friend) {
    return friend.look !== undefined ? friend.look : state.visits.find((v) => v.mascotId === friend.mascotId)?.look
  }

  function castOf(): Cast[] {
    if (tab === 'friends' && !dressing) {
      const [left, right] = ON_HILLS
      if (!friend) {
        const [x, y, side] = { houses: HOUSES, adds: ADDS, 'tells-invite': TELLS, 'tells-enter': TELLS, invite: CODES, enter: CODES }[shown]
        const isBeside = shown === 'adds' || shown === 'invite' || shown === 'enter'
        return own ? [{ id: own.mascotId, look: own.look, at: [x, y + LOWER, side], yaw: isBeside ? 26 : 0, falls: true, attends: !isBeside }] : []
      }
      const look = lookOf(friend)
      return [
        ...(own ? [{ id: own.mascotId, look: own.look, at: left, yaw: 26, falls: true }] : []),
        ...(look !== undefined ? [{ id: friend.mascotId, look, at: right, yaw: -28 }] : []),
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
    { id: 'home', name: '家' },
    { id: 'friends', name: '友達' },
    { id: 'settings', name: '設定' },
  ]
  const go = (next: Tab) => {
    setTab(next)
    went?.(next)
    // Pressed again, it leads back to all of them.
    setChosen(null)
    setPage(null)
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
      {tab === 'friends' && friend && !isDressing && <Hills />}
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
                    <Newer update={update} />
                    {gift && canDress && (
                      <Card>
                        <News key={gift.id} gift={gift} />
                      </Card>
                    )}
                    {later.isFirst && <Later state={state} offers={offers} lacksExtension={extension === 'missing'} close={later.close} settings={() => go('settings')} friends={() => go('friends')} />}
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
                    {extension && (
                      <Section title="デスクトップ">
                        <ExtensionView name={me.mascotName} extension={extension} install={install} />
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
                    {snapshot.ownHead && (
                      <Section title="話しかける頻度">
                        <Chattinesses name={me.mascotName} />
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
                    {!snapshot.alone && (
                      <Section title="友達用の登録">
                        <LeaveServer name={me.mascotName} />
                      </Section>
                    )}
                    <Section title="このアプリ">
                      <About update={update} licenses={() => setLicenses(true)} />
                    </Section>
                  </>
                )}
              </div>
            </>
          )}
          {tab === 'friends' && !friend && (
            <Friends
              page={shown}
              go={setPage}
              open={setChosen}
              snapshot={snapshot}
              state={state}
              room={room}
              invites={invites}
              isExplained={isExplained}
              explained={() => setExplained(true)}
              lookOf={(one) => lookOf(one) ?? null}
              online={online}
            />
          )}
          {tab === 'friends' && friend && (
            <>
              <Faces friends={state.friends} chosen={friend.userId} choose={(id) => (setChosen(id), setDraft(null))} />
              <div className="setup-up absolute inset-x-0 top-[392px] bottom-0 z-4 overflow-y-auto px-15 pt-5 pb-8">
                <h1 className="text-center text-[26px] leading-snug font-bold text-balance">{about(friend, state)}</h1>
                {online && (
                  <p className="mt-1 text-center text-sm text-sub">
                    <Presence isOnline={online.includes(friend.userId)} />
                  </p>
                )}
                <div className="mt-5">
                  <FriendCard key={friend.userId} friend={friend} state={state} typed={setDraft} />
                </div>
              </div>
            </>
          )}
        </>
      )}
      {hasLicenses && <Licenses close={() => setLicenses(false)} />}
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

/** Which friend to look at, or all of them. */
function Faces({ friends, chosen, choose }: { friends: Friend[]; chosen: string | null; choose: (id: string | null) => void }) {
  const row = useRef<HTMLDivElement>(null)
  useEffect(() => row.current?.querySelector('[aria-pressed=true]')?.scrollIntoView({ block: 'nearest', inline: 'nearest' }), [chosen])
  return (
    <div
      ref={row}
      role="group"
      aria-label="友達"
      // Most mice have only the one wheel.
      onWheel={(e) => {
        if (!e.deltaX) e.currentTarget.scrollLeft += e.deltaY
      }}
      className="absolute inset-x-15 top-83 z-4 flex justify-center-safe gap-2 overflow-x-auto p-1"
    >
      {[null, ...friends].map((friend) => (
        <button
          key={friend?.userId ?? 'all'}
          type="button"
          aria-pressed={(friend?.userId ?? null) === chosen}
          className="min-h-9 shrink-0 rounded-full bg-paper/75 px-4 text-sm font-semibold transition-colors hover:bg-paper aria-pressed:bg-ink aria-pressed:text-paper motion-reduce:transition-none"
          onClick={() => choose(friend?.userId ?? null)}
        >
          {friend ? <Name guest>{friend.mascotName}</Name> : 'みんな'}
        </button>
      ))}
    </div>
  )
}

/** Where it has gone is for the card below, and only when asked. */
function whereIs(snapshot: Snapshot, { me, visits }: State) {
  if (snapshot.here.includes(me.mascotId)) return 'おうちにいます'
  return visits.some((v) => v.mascotId === me.mascotId && v.state !== 'closed') ? 'おでかけ中です' : null
}

/** Whether mascots recall what this person has said to them before. */
export const Remembers = ({ on }: { on: boolean }) => (
  <Switch label="会話を記憶する" hint="オフにしても、「前の話」は30日残ります。いつでも消せます。" on={on} change={host.remember} />
)
