import { type Friend, type Memory, type ReceiveMode, type State, VISIT_MINUTES, type Visit } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { Dressing } from './Dressing.tsx'
import { type Snapshot, type Wardrobe, host, useAction, useHost } from './host.ts'
import { Button, Field, Name, PIN_NAMES, PinIcon, Problem, useLeft } from './ui.tsx'

export function HomeView() {
  const snapshot = useHost('snapshot', host.snapshot)
  if (!snapshot) return <Page>{null}</Page>
  if (snapshot.outdated) return <Page>アプリを更新してください</Page>
  if (snapshot.rejected) return <Rejected />
  if (!snapshot.signedIn) return <Join />
  if (!snapshot.state) return <Page>{snapshot.online ? '開いています…' : 'つながるのを待っています…'}</Page>
  return <House snapshot={snapshot} state={snapshot.state} />
}

export const Page = ({ title, aside, children }: { title?: string; aside?: string | false; children: React.ReactNode }) => (
  <main className="h-full overflow-y-auto bg-paper">
    {title && (
      <header className="flex items-baseline justify-between gap-4 border-b-2 border-head-edge bg-head px-8 py-5 text-on-head">
        <h1 className="truncate text-3xl font-bold">{title}</h1>
        {aside && <span className="shrink-0 text-sm font-bold">{aside}</span>}
      </header>
    )}
    <div className="mx-auto max-w-xl space-y-8 p-8">{children}</div>
  </main>
)

const Section = ({ title, children }: { title: string; children: React.ReactNode }) => (
  <section className="space-y-3">
    <h2 className="text-lg font-bold">{title}</h2>
    {children}
  </section>
)

export const Card = ({ children }: { children: React.ReactNode }) => (
  <div className="space-y-3 rounded-2xl border-2 border-ink p-4">{children}</div>
)

export function Join() {
  const [name, setName] = useState('')
  const [mascotName, setMascotName] = useState('')
  const [code, setCode] = useState('')
  const { busy, error, run } = useAction()
  return (
    <Page title="はじめまして">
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
          hint="友達に見えます"
          required
          maxLength={24}
          value={name}
          onChange={(e) => setName(e.target.value)}
        />
        <Field
          label="招待コード"
          hint="くれた人と友達になります"
          required
          maxLength={200}
          autoComplete="off"
          value={code}
          onChange={(e) => setCode(e.target.value)}
        />
        <Problem text={error} />
        <Button primary type="submit" disabled={busy}>
          はじめる
        </Button>
      </form>
    </Page>
  )
}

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
  useEffect(() => void host.wardrobe().then(setWardrobe), [])
  if (dressing && wardrobe)
    return (
      <Page title={`${me.mascotName}の着せ替え`}>
        <Dressing wardrobe={wardrobe} me={me} done={() => setDressing(false)} />
      </Page>
    )
  const open = state.visits.filter((v) => v.state !== 'closed')
  const mine = state.memories.filter((m) => m.ownerId === me.userId)
  return (
    <Page title={`${me.name}の家`} aside={!snapshot.online && 'つなぎ直しています'}>
      {!snapshot.saved && (
        <Problem text="登録を保存できませんでした。アプリを閉じると、この子に会えなくなります。" />
      )}
      {wardrobe && <Button onClick={() => setDressing(true)}>{me.mascotName}を着せ替える</Button>}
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
        <Section title={`${me.mascotName}のピン`}>
          {mine.map((memory) => (
            <PinCard key={memory.visitId} memory={memory} />
          ))}
        </Section>
      )}
    </Page>
  )
}

export function VisitCard({ visit, state }: { visit: Visit; state: State }) {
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
        ? `を${visit.hostName}が呼んでいます（${visit.minutes}分）`
        : `が来たがっています（${visit.minutes}分）`
      : isOwner
        ? `は${visit.hostName}の返事を待っています`
        : 'を待っています',
    preparing: 'が移動中です',
    active: isOwner ? `は${visit.hostName}のところ` : 'が来ています',
    returning: 'が帰り道です',
    closed: '',
  }[visit.state]

  return (
    <Card>
      <p className="font-bold">
        <Name guest={!isOwner}>{who}</Name>
        {text}
        {(visit.state === 'active' || (visit.state === 'requested' && !undecided)) && <span className="ml-3 inline-block text-sm">{left}</span>}
      </p>
      <div className="flex flex-wrap gap-2">
        {visit.state === 'requested' && undecided && (
          <>
            <Button primary disabled={busy} onClick={() => act('accept')}>
              いいよ
            </Button>
            <Button disabled={busy} onClick={() => act('decline')}>
              今回はなし
            </Button>
          </>
        )}
        {visit.state === 'requested' && startedHere && (
          <Button disabled={busy} onClick={() => act('cancel')}>
            やめる
          </Button>
        )}
        {visit.state === 'active' && (
          <Button disabled={busy} onClick={() => act(isOwner ? 'recall' : 'dismiss')}>
            {isOwner ? '呼び戻す' : '帰す'}
          </Button>
        )}
      </div>
      <Problem text={error} />
    </Card>
  )
}

const RECEIVE: Record<ReceiveMode, string> = {
  ask: '毎回きく',
  auto: 'いつでも',
  deny: 'いまはだめ',
}

export function FriendCard({ friend, state }: { friend: Friend; state: State }) {
  const [form, setForm] = useState<'send' | 'invite' | 'leave' | null>(null)
  const { busy, error, run } = useAction()
  const { me } = state
  const open = state.visits.filter((v) => v.state !== 'closed')
  const going = open.some((v) => v.mascotId === me.mascotId && v.hostId === friend.userId)
  const coming = open.some((v) => v.mascotId === friend.mascotId && v.hostId === me.userId)
  const toggle = (next: typeof form) => setForm(form === next ? null : next)
  return (
    <Card>
      <h3 className="font-bold">
        {friend.name}と <Name guest>{friend.mascotName}</Name>
      </h3>
      <div className="flex flex-wrap gap-2">
        <Button aria-expanded={form === 'send'} disabled={going} onClick={() => toggle('send')}>
          {me.mascotName}が行く
        </Button>
        <Button aria-expanded={form === 'invite'} disabled={coming} onClick={() => toggle('invite')}>
          {friend.mascotName}を呼ぶ
        </Button>
      </div>
      {form === 'send' && <VisitForm friend={friend} mascot={me.mascotId} hostId={friend.userId} withNote done={() => setForm(null)} />}
      {form === 'invite' && <VisitForm friend={friend} mascot={friend.mascotId} hostId={me.userId} done={() => setForm(null)} />}
      <label className="flex flex-wrap items-center gap-2 text-sm">
        {friend.mascotName}が来るとき
        <select
          value={friend.receive}
          disabled={busy}
          className="min-h-11 rounded-xl border-2 border-ink bg-paper px-2"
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
            もらったピンも、あげたピンも消えます。元に戻せません。相手に通知は行きません。
          </p>
          <div className="flex gap-2">
            <Button disabled={busy} onClick={() => run(() => host.unfriend(friend.userId))}>
              友達をやめる
            </Button>
            <Button onClick={() => setForm(null)}>やめない</Button>
          </div>
        </div>
      ) : (
        <button type="button" className="text-xs font-bold underline" onClick={() => setForm('leave')}>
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
      className="space-y-3"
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
          label="ひとこと（なくてもOK）"
          hint={`${friend.name}にそのまま伝わります`}
          maxLength={160}
          value={note}
          onChange={(e) => setNote(e.target.value)}
        />
      )}
      <Problem text={error} />
      <Button primary type="submit" disabled={busy}>
        {withNote ? '行っていい？' : 'おいでよ'}
      </Button>
    </form>
  )
}

export function Invites({ first }: { first: boolean }) {
  const [code, setCode] = useState('')
  const [mine, setMine] = useState<string | null>(null)
  const make = useAction()
  const redeem = useAction()
  return (
    <Card>
      <h3 className="font-bold">{first ? '友達を呼ぼう' : '友達を増やす'}</h3>
      {mine ? (
        <div className="space-y-1">
          <Field label="友達に渡すコード" readOnly value={mine} onFocus={(e) => e.target.select()} />
          <p className="text-xs">1人だけ、24時間</p>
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

export function PinCard({ memory }: { memory: Memory }) {
  const { busy, error, run } = useAction()
  return (
    <Card>
      <div className="flex items-center gap-3">
        <PinIcon pin={memory.pin} size={36} />
        <div className="flex-1">
          <p className="font-bold">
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
