import { type Friend, type Memory, type ReceiveMode, type State, type Visit } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { Birth } from './Birth.tsx'
import { Dressing } from './Dressing.tsx'
import { type Offer, type Snapshot, type Wardrobe, host, useAction, useHost } from './host.ts'
import { WatchView } from './WatchView.tsx'
import { Button, Field, Guests, Name, PIN_NAMES, Page, PinIcon, Problem, whoAnswers } from './ui.tsx'

export function HomeView() {
  const snapshot = useHost('snapshot', host.snapshot)
  if (!snapshot) return <Page>{null}</Page>
  if (snapshot.outdated) return <Page>アプリを更新してください</Page>
  if (snapshot.rejected) return <Rejected />
  if (!snapshot.signedIn) return <Birth newborn={snapshot.newborn} unreadable={snapshot.unreadable} />
  if (!snapshot.state) return <Page>{snapshot.online ? '開いています…' : 'つながるのを待っています…'}</Page>
  return <House snapshot={snapshot} state={snapshot.state} />
}

const Section = ({ title, children }: { title: string; children: React.ReactNode }) => (
  <section className="space-y-3">
    <h2 className="text-sm font-semibold">{title}</h2>
    {children}
  </section>
)

export const Card = ({ children }: { children: React.ReactNode }) => (
  <div className="space-y-3 rounded-xl bg-panel p-4">{children}</div>
)

export function Rejected() {
  const { busy, error, run } = useAction()
  return (
    <Page>
      <p>登録が見つかりません</p>
      <Problem text={error} />
      <Button disabled={busy} onClick={() => run(host.signOut)}>
        はじめからやり直す
      </Button>
    </Page>
  )
}

export function House({ snapshot, state }: { snapshot: Snapshot; state: State }) {
  const { me } = state
  const [wardrobe, setWardrobe] = useState<Wardrobe | null>(null)
  const [dressing, setDressing] = useState(false)
  const offers = useHost<Offer[]>('offers', host.offers)
  const [asks, setAsks] = useState(false)
  useEffect(() => void host.wardrobe().then(setWardrobe), [])
  useEffect(() => void host.asksToShare().then(setAsks, () => {}), [])
  if (dressing && wardrobe)
    return (
      <Page title={`${me.mascotName}の着せ替え`}>
        <Dressing wardrobe={wardrobe} me={me} done={() => setDressing(false)} />
      </Page>
    )
  const open = state.visits.filter((v) => v.state !== 'closed')
  const untold = state.friends.filter((f) => f.receive === 'ask')
  const mine = state.memories.filter((m) => m.ownerId === me.userId)
  return (
    <Page title={`${me.name}の家`} aside={!snapshot.online && 'つなぎ直しています'}>
      {!snapshot.saved && (
        <Problem text="登録を保存できませんでした。アプリを閉じると、この子に会えなくなります。" />
      )}
      {asks && <MayShare name={me.mascotName} done={() => setAsks(false)} />}
      {snapshot.drawnSimply && <Problem text="3Dの絵を描けないので、仮の絵で出しています。" />}
      <div className="flex flex-wrap gap-2">
        {wardrobe && <Button onClick={() => setDressing(true)}>{me.mascotName}を着せ替える</Button>}
        <Button onClick={() => void host.openDiary()}>日記を読む</Button>
      </div>
      {state.friends.length > 0 && (
        <Section title="おでかけと来客">
          {untold.length > 0 && <Told friends={untold} />}
          {open.map((visit) => (
            <VisitCard key={visit.id} visit={visit} state={state} />
          ))}
          <Rest until={me.restUntil} />
          {snapshot.ownHead && <RelayOnly on={snapshot.relayOnly} />}
        </Section>
      )}
      <Section title="友達">
        {state.friends.map((friend) => (
          <FriendCard key={friend.userId} friend={friend} state={state} />
        ))}
        {/* A code that was used is of no use any more. */}
        <Invites key={state.friends.length} first={!state.friends.length} />
        {snapshot.ownHead && !state.friends.length && <RelayOnly on={snapshot.relayOnly} />}
      </Section>
      {me.remembers !== undefined && !snapshot.ownHead && (
        <Section title="会話">
          <Remembers on={me.remembers} />
          {me.answersBy && <p className="text-sm">{whoAnswers(me.answersBy)}</p>}
        </Section>
      )}
      {snapshot.ownHead && offers && offers.length > 0 && (
        <Section title="ことば">
          <Offers offers={offers} />
        </Section>
      )}
      {snapshot.ownHead && (
        <Section title="窓を見る">
          <WatchView name={me.mascotName} />
        </Section>
      )}
      {mine.length > 0 && (
        <Section title={`${me.mascotName}のピン`}>
          {mine.map((memory) => (
            <PinCard key={memory.visitId} memory={memory} />
          ))}
        </Section>
      )}
    </Page>
  )
}

const FAILED = {
  DISK: 'PCに保存できませんでした。空きを確かめてください',
  OFFLINE: '途中で切れました。続きから受け取れます',
  GONE: 'いまは受け取れません',
}

const mb = (bytes: number) => `${Math.round(bytes / 1e6)}MB`

/** What finds the words. Without one of them, they are taken from a list. */
export function Offers({ offers }: { offers: Offer[] }) {
  const used = offers.find((offer) => offer.inUse)
  const coming = offers.find((offer) => offer.getting !== null)
  return (
    <Card>
      <p className="text-sm">
        {used ? `${used.name}が、このPCの中でことばを考えています。` : 'いまは、決まった言い方で話します。ことばを考えるモデルを入れると、自分の言い方で話します。'}
        話したことは、モデルを作った会社にも届きません。
      </p>
      {offers.map((offer) => (
        <OfferCard
          key={offer.id}
          offer={offer}
          get={used ? 'こちらに替える' : '受け取る'}
          remove="消して、決まった言い方に戻す"
          waits={Boolean(coming)}
        />
      ))}
    </Card>
  )
}

/** One model, with all that the person should know before they get it. */
export function OfferCard({ offer, get, remove, waits = false }: { offer: Offer; get: string; remove: string; waits?: boolean }) {
  const { busy, error, run } = useAction()
  return (
    <div className="space-y-1 border-t border-ink/12 pt-3">
      <p className="font-medium">{offer.name}</p>
      <p className="text-xs">
        {mb(offer.bytes)}を受け取ります。使う間はメモリを約{offer.needsMb}MB使います。
      </p>
      <p className="text-xs">作った人: {offer.madeBy}</p>
      <p className="text-xs">きまり: {offer.terms}</p>
      <p className="text-xs break-all select-text">{offer.termsPage}</p>
      {offer.getting !== null ? (
        <div className="flex items-center gap-3">
          <progress className="h-2 flex-1 accent-ink" aria-label={`${offer.name}を受け取っています`} max={offer.bytes} value={offer.getting} />
          <span className="text-xs">{Math.floor((offer.getting / offer.bytes) * 100)}%</span>
          <Button onClick={() => run(host.stopOffer)}>やめる</Button>
        </div>
      ) : offer.inUse ? (
        <Button disabled={busy} onClick={() => run(() => host.removeOffer(offer.id))}>
          {remove}
        </Button>
      ) : (
        <Button disabled={busy || waits} onClick={() => run(() => host.getOffer(offer.id))}>
          {get}
        </Button>
      )}
      <Problem text={offer.failed && FAILED[offer.failed]} />
      <Problem text={error} />
    </div>
  )
}

/** Asked once, before anything is told to anyone. */
export function MayShare({ name, done }: { name: string; done: () => void }) {
  const { busy, error, run } = useAction()
  const answer = async (on: boolean) => {
    if (await run(() => host.setShares(on))) done()
  }
  return (
    <Card>
      <p className="font-medium">「日記のこと、友達に話してもいい？」</p>
      <p className="text-sm">
        {name}は、見たことや話したことを日記につけます。「いいよ」にすると、友達と、その子に話します。「ないしょ」と言ったことは話しません。日記でいつでも変えられます。
      </p>
      <div className="flex gap-2">
        <Button disabled={busy} onClick={() => answer(true)}>
          いいよ
        </Button>
        <Button disabled={busy} onClick={() => answer(false)}>
          だめ
        </Button>
      </div>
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
      <p className="font-medium">
        <Name guest={!isOwner}>{who}</Name>
        {text}
        {visit.called && <span className="ml-3 inline-block text-sm">{visit.called === 'coming' ? '帰るって' : 'まだ遊ぶって'}</span>}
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
    hint="遊びに行くときは、友達のPCと直接つなぐので、IPアドレスが伝わることがあります。オンにすると、いつも中継を通します。次につなぐときから変わります。"
    on={on}
    change={host.setRelayOnly}
  />
)

/** Whether mascots recall what this person has said to them before. */
export const Remembers = ({ on }: { on: boolean }) => (
  <Switch label="前に話したことを覚えていてもらう" hint="やめても、「前の話」は30日残り、いつでも消せます。" on={on} change={host.remember} />
)

export function Switch({ label, hint, on, change }: { label: string; hint: string; on: boolean; change: (on: boolean) => Promise<void> }) {
  const { busy, error, run } = useAction()
  return (
    <Card>
      <label className="flex min-h-10 items-center gap-2 font-medium">
        <input type="checkbox" className="size-4 accent-ink" checked={on} disabled={busy} onChange={(e) => run(() => change(e.target.checked))} />
        {label}
      </label>
      <p className="text-sm">{hint}</p>
      <Problem text={error} />
    </Card>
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
      <h3 className="font-medium">友達の子が、自分で遊びに来るようになります</h3>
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

const RECEIVE: Partial<Record<ReceiveMode, string>> = {
  auto: '来ていい',
  deny: '来ないで',
}

export function FriendCard({ friend, state }: { friend: Friend; state: State }) {
  const [leaves, setLeaves] = useState(false)
  const { busy, error, run } = useAction()
  return (
    <Card>
      <h3 className="font-medium">
        <Name guest>{friend.mascotName}</Name>と{friend.name}
      </h3>
      <Words
        label={`${friend.name}に伝えること`}
        hint={`${state.me.mascotName}が次に行ったとき、そのまま伝わります`}
        saved={friend.note}
        save={(note) => host.setNote(friend.userId, note)}
        canTakeBack
      />
      <label className="flex flex-wrap items-center gap-2 text-sm">
        {friend.mascotName}は
        <select
          value={friend.receive}
          disabled={busy}
          className="min-h-10 rounded-lg bg-ink/8 px-2"
          onChange={(e) => run(() => host.setReceive(friend.userId, e.target.value as ReceiveMode))}
        >
          {friend.receive === 'ask' && <option value="ask">まだ来ない</option>}
          {Object.entries(RECEIVE).map(([mode, label]) => (
            <option key={mode} value={mode}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {leaves ? (
        <div className="space-y-2">
          <p className="text-sm">
            もらったピンも、あげたピンも、友達についての日記も消えます。元に戻せません。相手に通知は行きません。
          </p>
          <div className="flex gap-2">
            <Button disabled={busy} onClick={() => run(() => host.unfriend(friend.userId))}>
              友達をやめる
            </Button>
            <Button onClick={() => setLeaves(false)}>やめない</Button>
          </div>
        </div>
      ) : (
        <button type="button" className="text-xs underline" onClick={() => setLeaves(true)}>
          友達をやめる…
        </button>
      )}
      <Problem text={error} />
    </Card>
  )
}

interface WordsProps {
  label: string
  hint: string
  saved: string | null
  save: (note: string | null) => Promise<void>
  canTakeBack?: boolean
}

/** Something that a mascot takes along. When it goes, is up to the mascot. */
function Words({ label, hint, saved, save, canTakeBack }: WordsProps) {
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
        onChange={(e) => setText(e.target.value)}
      />
      <Problem text={error} />
      <Button type="submit" disabled={busy || note === saved || (!note && !canTakeBack)}>
        {saved && !note && canTakeBack ? 'やめておく' : 'あずける'}
      </Button>
    </form>
  )
}

export function Invites({ first }: { first: boolean }) {
  const [code, setCode] = useState('')
  const [mine, setMine] = useState<{ code: string; expiresAt: number } | null>(null)
  const make = useAction()
  const redeem = useAction()
  return (
    <Card>
      <h3 className="font-medium">{first ? '友達を呼ぼう' : '友達を増やす'}</h3>
      {mine && Date.now() < mine.expiresAt ? (
        <div className="space-y-1">
          <Field label="友達に渡すコード" readOnly value={mine.code} onFocus={(e) => e.target.select()} />
          <p className="text-xs">1人だけ、24時間</p>
        </div>
      ) : (
        <Button disabled={make.busy} onClick={() => make.run(async () => setMine(await host.createInvite()))}>
          招待コードを作る
        </Button>
      )}
      <Problem text={make.error} />
      <form
        className="space-y-3"
        onSubmit={async (e) => {
          e.preventDefault()
          if (await redeem.run(() => host.redeemInvite(code.trim()))) setCode('')
        }}
      >
        <Field label="もらったコード" required maxLength={200} autoComplete="off" value={code} onChange={(e) => setCode(e.target.value)} />
        <Guests />
        <Problem text={redeem.error} />
        <Button type="submit" disabled={redeem.busy}>
          友達になる
        </Button>
      </form>
    </Card>
  )
}

export function PinCard({ memory }: { memory: Memory }) {
  const { busy, error, run } = useAction()
  return (
    <Card>
      <div className="flex items-center gap-3">
        <PinIcon pin={memory.pin} size={36} />
        <div className="flex-1">
          <p className="font-medium">
            {memory.giverName}の{PIN_NAMES[memory.pin]}
          </p>
          <p className="text-xs">
            {new Date(memory.at).toLocaleDateString('ja-JP', { month: 'long', day: 'numeric' })}
          </p>
        </div>
        <Button disabled={busy} onClick={() => run(() => host.setWorn(memory.visitId, !memory.worn))}>
          {memory.worn ? 'しまう' : 'つける'}
        </Button>
      </div>
      <Problem text={error} />
    </Card>
  )
}
