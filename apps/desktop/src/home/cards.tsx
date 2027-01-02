// What the home says about friends and visits.
import type { Friend, ReceiveMode, State, Visit } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { host, useAction } from '../host.ts'
import { Switch, SwitchRow } from '../Switch.tsx'
import { Button, Card, Field, Guests, Link, Name, Problem, Row, Rows } from '../ui.tsx'

/** Who is out, who is here, and whether anyone may come. */
export function Comings({ state }: { state: State }) {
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
  <Switch label="友達が来ないようにする" hint="朝4時まで、誰も遊びに来ません。友達には伝わりません。" on={until !== null && Date.now() < until} change={host.rest} />
)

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
