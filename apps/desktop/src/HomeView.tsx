import { type Friend, type Memory, type ReceiveMode, type State, VISIT_MINUTES, type Visit } from '@anone/contracts'
import { useState } from 'react'
import { type Snapshot, host, useAction, useHost } from './host.ts'
import { Button, Field, PIN_NAMES, PinIcon, Problem, useLeft } from './ui.tsx'

export function HomeView() {
  const snapshot = useHost('snapshot', host.snapshot)
  if (!snapshot) return <Page>{null}</Page>
  if (snapshot.outdated) return <Page>新しい版のアプリが必要です。更新してから開いてください。</Page>
  if (snapshot.rejected) return <Rejected />
  if (!snapshot.signedIn) return <Join />
  if (!snapshot.state) return <Page>{snapshot.online ? '家を開いています…' : 'サーバーにつながるのを待っています…'}</Page>
  return <House snapshot={snapshot} state={snapshot.state} />
}

const Page = ({ children }: { children: React.ReactNode }) => (
  <main className="h-full overflow-y-auto bg-paper">
    <div className="mx-auto max-w-xl space-y-8 p-8">{children}</div>
  </main>
)

const Section = ({ title, children }: { title: string; children: React.ReactNode }) => (
  <section className="space-y-3">
    <h2 className="font-medium">{title}</h2>
    {children}
  </section>
)

const Card = ({ children }: { children: React.ReactNode }) => (
  <div className="space-y-3 rounded-2xl border border-line bg-card p-4">{children}</div>
)

function Join() {
  const [name, setName] = useState('')
  const [mascotName, setMascotName] = useState('')
  const [code, setCode] = useState('')
  const { busy, error, run } = useAction()
  return (
    <Page>
      <header>
        <h1 className="text-2xl font-medium">はじめまして</h1>
        <p className="mt-2 text-soft">一緒に暮らす子に、名前をつけてください。</p>
      </header>
      <form
        className="space-y-5"
        onSubmit={(e) => {
          e.preventDefault()
          void run(() => host.join(name, mascotName, code))
        }}
      >
        <Field label="この子の名前" required maxLength={24} value={mascotName} onChange={(e) => setMascotName(e.target.value)} />
        <Field
          label="あなたの名前"
          hint="友達に見える名前です。"
          required
          maxLength={24}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <Field
          label="招待コード"
          hint="友達からもらったコードなら、始めたときに友達になります。"
          required
          maxLength={200}
          autoComplete="off"
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
        <Problem text={error} />
        <Button primary type="submit" disabled={busy}>
          一緒に暮らしはじめる
        </Button>
      </form>
    </Page>
  )
}

function Rejected() {
  const { busy, error, run } = useAction()
  return (
    <Page>
      <p>このPCの登録がサーバーに見つかりません。</p>
      <Problem text={error} />
      <Button disabled={busy} onClick={() => run(host.signOut)}>
        登録を消して、はじめからやり直す
      </Button>
    </Page>
  )
}

function House({ snapshot, state }: { snapshot: Snapshot; state: State }) {
  const { me } = state
  const open = state.visits.filter((v) => v.state !== 'closed')
  const mine = state.memories.filter((m) => m.ownerId === me.userId)
  return (
    <Page>
      <header className="flex items-center justify-between gap-4">
        <h1 className="truncate text-2xl font-medium">{me.name}の家</h1>
        {!snapshot.online && <span className="text-sm text-soft">再接続中</span>}
      </header>
      {!snapshot.saved && (
        <Problem text="このPCでは登録を保管できませんでした。アプリを閉じると、この子とのつながりが消えます。" />
      )}
      {open.length > 0 && (
        <Section title="おでかけと来客">
          {open.map((visit) => (
            <VisitCard key={visit.id} visit={visit} state={state} />
          ))}
        </Section>
      )}
      <Section title="友達">
        {state.friends.map((friend) => (
          <FriendCard key={friend.userId} friend={friend} state={state} />
        ))}
        {/* A code that was used is of no use any more. */}
        <Invites key={state.friends.length} first={!state.friends.length} />
      </Section>
      {mine.length > 0 && (
        <Section title={`${me.mascotName}がもらったピン`}>
          {mine.map((memory) => (
            <PinCard key={memory.visitId} memory={memory} />
          ))}
        </Section>
      )}
    </Page>
  )
}

function VisitCard({ visit, state }: { visit: Visit; state: State }) {
  const { busy, error, run } = useAction()
  const left = useLeft(visit.deadline)
  const isOwner = visit.ownerId === state.me.userId
  const who = isOwner ? visit.mascotName : `${visit.ownerName}の${visit.mascotName}`
  const undecided = isOwner ? !visit.ownerOk : !visit.hostOk
  const startedHere = (visit.startedBy === 'owner') === isOwner
  const act = (action: Parameters<typeof host.act>[2]) => run(() => host.act(visit.mascotId, visit.id, action))

  const text = {
    requested: undecided
      ? isOwner
        ? `${visit.hostName}が、${who}を${visit.minutes}分うちに招きたいそうです。`
        : `${who}が、${visit.minutes}分遊びに来たいそうです。`
      : isOwner
        ? `${who}は、${visit.hostName}の都合がつくのを家で待っています。（${left}）`
        : `${who}が来るのを待っています。（${left}）`,
    preparing: `${who}が移動しています。`,
    active: isOwner ? `${who}は${visit.hostName}のところにいます。（${left}）` : `${who}が遊びに来ています。（${left}）`,
    returning: `${who}が帰っています。`,
    closed: '',
  }[visit.state]

  return (
    <Card>
      <p>{text}</p>
      <div className="flex flex-wrap gap-2">
        {visit.state === 'requested' && undecided && (
          <>
            <Button primary disabled={busy} onClick={() => act('accept')}>
              いいよ
            </Button>
            <Button disabled={busy} onClick={() => act('decline')}>
              今回はやめておく
            </Button>
          </>
        )}
        {visit.state === 'requested' && startedHere && (
          <Button disabled={busy} onClick={() => act('cancel')}>
            とりやめる
          </Button>
        )}
        {visit.state === 'active' && (
          <Button disabled={busy} onClick={() => act(isOwner ? 'recall' : 'dismiss')}>
            {isOwner ? '呼び戻す' : 'そろそろ帰してあげる'}
          </Button>
        )}
      </div>
      <Problem text={error} />
    </Card>
  )
}

const RECEIVE: Record<ReceiveMode, string> = {
  ask: '毎回たずねる',
  auto: 'いつでもどうぞ',
  deny: '今は来てほしくない',
}

function FriendCard({ friend, state }: { friend: Friend; state: State }) {
  const [form, setForm] = useState<'send' | 'invite' | 'leave' | null>(null)
  const { busy, error, run } = useAction()
  const { me } = state
  const open = state.visits.filter((v) => v.state !== 'closed')
  const going = open.some((v) => v.mascotId === me.mascotId && v.hostId === friend.userId)
  const coming = open.some((v) => v.mascotId === friend.mascotId && v.hostId === me.userId)
  const toggle = (next: typeof form) => setForm(form === next ? null : next)
  return (
    <Card>
      <h3 className="font-medium">
        {friend.name}
        <span className="ml-2 text-sm font-normal text-soft">と{friend.mascotName}</span>
      </h3>
      <div className="flex flex-wrap gap-2">
        <Button aria-expanded={form === 'send'} disabled={going} onClick={() => toggle('send')}>
          {me.mascotName}を遊びに行かせる
        </Button>
        <Button aria-expanded={form === 'invite'} disabled={coming} onClick={() => toggle('invite')}>
          {friend.mascotName}をうちに招く
        </Button>
      </div>
      {form === 'send' && <VisitForm friend={friend} mascot={me.mascotId} hostId={friend.userId} withNote done={() => setForm(null)} />}
      {form === 'invite' && <VisitForm friend={friend} mascot={friend.mascotId} hostId={me.userId} done={() => setForm(null)} />}
      <label className="flex flex-wrap items-center gap-2 text-sm">
        {friend.mascotName}が来るとき
        <select
          value={friend.receive}
          disabled={busy}
          className="min-h-11 rounded-xl border border-line bg-card px-2"
          onChange={(e) => run(() => host.setReceive(friend.userId, e.target.value as ReceiveMode))}
        >
          {Object.entries(RECEIVE).map(([mode, label]) => (
            <option key={mode} value={mode}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {form === 'leave' ? (
        <div className="space-y-2">
          <p className="text-sm">
            二人のあいだのピンも、両方から消えます。元には戻せません。{friend.name}には通知しません。
          </p>
          <div className="flex gap-2">
            <Button disabled={busy} onClick={() => run(() => host.unfriend(friend.userId))}>
              友達をやめる
            </Button>
            <Button onClick={() => setForm(null)}>やめない</Button>
          </div>
        </div>
      ) : (
        <button type="button" className="text-xs text-soft underline" onClick={() => setForm('leave')}>
          友達をやめる…
        </button>
      )}
      <Problem text={error} />
    </Card>
  )
}

interface VisitFormProps {
  friend: Friend
  mascot: string
  hostId: string
  withNote?: boolean
  done: () => void
}

function VisitForm({ friend, mascot, hostId, withNote, done }: VisitFormProps) {
  const [minutes, setMinutes] = useState<number>(30)
  const [note, setNote] = useState('')
  const { busy, error, run } = useAction()
  return (
    <form
      className="space-y-3 rounded-xl border border-line p-3"
      onSubmit={async (e) => {
        e.preventDefault()
        if (await run(() => host.requestVisit(mascot, hostId, minutes, note.trim() || null))) done()
      }}
    >
      <fieldset className="flex items-center gap-4 text-sm">
        <legend className="sr-only">滞在の長さ</legend>
        {VISIT_MINUTES.map((m) => (
          <label key={m} className="flex min-h-11 items-center gap-1.5">
            <input type="radio" name="minutes" checked={minutes === m} onChange={() => setMinutes(m)} />
            {m}分
          </label>
        ))}
      </fieldset>
      {withNote && (
        <Field
          label="預ける一言（なくてもよい）"
          hint={`この文のまま、${friend.name}に見えます。`}
          maxLength={160}
          value={note}
          onChange={(e) => setNote(e.target.value)}
        />
      )}
      <Problem text={error} />
      <Button primary type="submit" disabled={busy}>
        {withNote ? 'たずねてみる' : '声をかける'}
      </Button>
    </form>
  )
}

function Invites({ first }: { first: boolean }) {
  const [code, setCode] = useState('')
  const [mine, setMine] = useState<string | null>(null)
  const make = useAction()
  const redeem = useAction()
  return (
    <Card>
      <h3 className="font-medium">{first ? '最初の友達を招待する' : '友達を増やす'}</h3>
      {mine ? (
        <div className="space-y-1">
          <Field label="このコードを友達に渡してください" readOnly value={mine} onFocus={(e) => e.target.select()} />
          <p className="text-xs text-soft">1人だけ、24時間使えます。</p>
        </div>
      ) : (
        <Button disabled={make.busy} onClick={() => make.run(async () => setMine((await host.createInvite()).code))}>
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
        <Problem text={redeem.error} />
        <Button type="submit" disabled={redeem.busy}>
          友達になる
        </Button>
      </form>
    </Card>
  )
}

function PinCard({ memory }: { memory: Memory }) {
  const { busy, error, run } = useAction()
  return (
    <Card>
      <div className="flex items-center gap-3">
        <PinIcon pin={memory.pin} size={36} />
        <div className="flex-1">
          <p>
            {memory.giverName}が選んだ{PIN_NAMES[memory.pin]}
          </p>
          <p className="text-xs text-soft">
            {new Date(memory.at).toLocaleDateString('ja-JP', { month: 'long', day: 'numeric' })}、{memory.mascotName}が持って帰りました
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
