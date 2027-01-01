import { CONVERSATION_MS, type Turn } from '@anone/contracts'
import { useLayoutEffect, useRef } from 'react'
import { type Snapshot, host, useAction, useHost } from './host.ts'
import { Link, Name, Problem, useEscape, whoHears } from './ui.tsx'

const SAID = 'w-fit max-w-[85%] rounded-[20px] px-4 py-2.5 font-medium break-words whitespace-pre-wrap'

const close = () => void host.close()

/** What the person and the mascot of the bubble have said, to read again. */
export function HistoryView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const mascotId = useHost('chat', host.chatWith)
  useEscape(close)
  return snapshot && mascotId && <History snapshot={snapshot} mascotId={mascotId} />
}

export function History({ snapshot, mascotId }: { snapshot: Snapshot; mascotId: string }) {
  const { state } = snapshot
  if (!state) return null
  const visit = state.visits.find((v) => v.mascotId === mascotId && v.hostId === state.me.userId && v.state === 'active')
  const isOwn = mascotId === state.me.mascotId
  const turns = snapshot.turns[mascotId] ?? []
  const name = isOwn ? state.me.mascotName : visit?.mascotName
  if (!snapshot.here.includes(mascotId) || !name) return <p className="h-full bg-paper p-10 text-center text-xl font-bold">いまは留守です</p>
  return (
    <main className="flex h-full flex-col bg-paper">
      <h1 className="px-5 pt-5 pb-3 text-center text-xl font-bold">
        <Name guest={!isOwn}>{name}</Name>
      </h1>
      <Lines
        turns={turns}
        opening={
          <>
            <p className="text-center text-[13px] text-sub">{whoHears(visit ?? state.me)}</p>
            {visit?.note && (
              <p className={`${SAID} bg-panel`}>
                {visit.ownerName}から「{visit.note}」
              </p>
            )}
            {turns.length > 0 ? <Clear mascotId={mascotId} /> : <p className="text-center text-sub">まだ話していません</p>}
          </>
        }
      />
    </main>
  )
}

/** Whether the conversation ends here, as far as anyone knows by now. */
const isLast = (turns: Turn[], i: number) => i + 1 === turns.length || turns[i + 1]!.at - turns[i]!.at >= CONVERSATION_MS

/** For the whole conversation above it. It cannot be taken back. */
function Secret({ turn }: { turn: Turn }) {
  const { busy, error, run } = useAction()
  if (turn.secret) return <p className="text-right text-[13px] text-sub">ないしょ</p>
  return (
    <>
      <Link className="ml-auto block" disabled={busy} onClick={() => run(() => host.keepSecret(turn.id))}>
        ないしょにする
      </Link>
      <Problem text={error} />
    </>
  )
}

function Clear({ mascotId }: { mascotId: string }) {
  const { busy, error, run } = useAction()
  return (
    <>
      <Link className="mx-auto block" disabled={busy} onClick={() => run(() => host.clearTurns(mascotId))}>
        全部消す
      </Link>
      <Problem text={error} />
    </>
  )
}

function Lines({ turns, opening }: { turns: Turn[]; opening: React.ReactNode }) {
  const box = useRef<HTMLDivElement>(null)
  const atEnd = useRef(true)
  // Someone who scrolled up is reading. The new line waits below.
  useLayoutEffect(() => {
    if (atEnd.current && box.current) box.current.scrollTop = box.current.scrollHeight
  }, [turns])
  return (
    <div
      ref={box}
      className="flex-1 space-y-4 overflow-y-auto px-5 pb-6"
      onScroll={({ currentTarget: e }) => {
        atEnd.current = e.scrollHeight - e.scrollTop - e.clientHeight < 24
      }}
    >
      {opening}
      {turns.map((turn, i) => (
        <div key={turn.id} className="space-y-2">
          <p className={`${SAID} ml-auto bg-ink text-paper`}>
            {turn.prompt}
          </p>
          <p
            aria-live={turn.status === 'pending' ? 'off' : 'polite'}
            className={`${SAID} bg-panel`}
          >
            {turn.status === 'failed' ? '返事できなかった…' : turn.answer || '…'}
          </p>
          {isLast(turns, i) && <Secret turn={turn} />}
        </div>
      ))}
    </div>
  )
}
