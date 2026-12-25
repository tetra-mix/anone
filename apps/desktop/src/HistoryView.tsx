import type { Turn } from '@anone/contracts'
import { useLayoutEffect, useRef } from 'react'
import { host, useAction, useHost } from './host.ts'
import { PinIcon, Problem, useEscape } from './ui.tsx'

const close = () => void host.close()

/** What the person and the mascot of the bubble have said, to read again. */
export function HistoryView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const mascotId = useHost('chat', host.chatWith)
  useEscape(close)
  const state = snapshot?.state
  if (!snapshot || !state || !mascotId) return null

  const visit = state.visits.find((v) => v.mascotId === mascotId && v.hostId === state.me.userId && v.state === 'active')
  const isOwn = mascotId === state.me.mascotId
  const worn = isOwn && state.memories.find((m) => m.ownerId === state.me.userId && m.worn)
  const turns = snapshot.turns[mascotId] ?? []
  const name = isOwn ? state.me.mascotName : visit?.mascotName
  if (!snapshot.here.includes(mascotId) || !name) return <p className="h-full bg-paper p-4">いまは留守です</p>
  const tone = isOwn ? 'bg-own text-on-own' : 'bg-guest text-on-guest'
  return (
    <main className="flex h-full flex-col bg-paper">
      <h1 className={`px-4 py-3 font-bold ${tone}`}>{name}との話</h1>
      <Lines
        turns={turns}
        tone={tone}
        opening={
          <>
            <p className="text-xs">{visit ? `${visit.ownerName}に届くのはピンだけ` : '友達には届きません'}</p>
            {visit?.note && (
              <p className={`w-fit max-w-[85%] rounded-2xl px-4 py-2 font-bold ${tone}`}>
                {visit.ownerName}から「{visit.note}」
              </p>
            )}
            {worn && (
              <p className="flex items-center gap-2 text-sm font-bold">
                <PinIcon pin={worn.pin} />
                {worn.giverName}にもらった
              </p>
            )}
            {turns.length > 0 ? <Clear mascotId={mascotId} /> : <p className="text-sm">まだ話していません</p>}
          </>
        }
      />
    </main>
  )
}

function Clear({ mascotId }: { mascotId: string }) {
  const { busy, error, run } = useAction()
  return (
    <>
      <button type="button" className="text-xs font-bold underline" disabled={busy} onClick={() => run(() => host.clearTurns(mascotId))}>
        全部消す
      </button>
      <Problem text={error} />
    </>
  )
}

function Lines({ turns, tone, opening }: { turns: Turn[]; tone: string; opening: React.ReactNode }) {
  const box = useRef<HTMLDivElement>(null)
  const atEnd = useRef(true)
  // Someone who scrolled up is reading. The new line waits below.
  useLayoutEffect(() => {
    if (atEnd.current && box.current) box.current.scrollTop = box.current.scrollHeight
  }, [turns])
  return (
    <div
      ref={box}
      className="flex-1 space-y-3 overflow-y-auto p-4"
      onScroll={({ currentTarget: e }) => {
        atEnd.current = e.scrollHeight - e.scrollTop - e.clientHeight < 24
      }}
    >
      {opening}
      {turns.map((turn) => (
        <div key={turn.id} className="space-y-2">
          <p className="ml-auto w-fit max-w-[85%] rounded-2xl bg-me px-4 py-2 font-bold break-words whitespace-pre-wrap text-on-me">
            {turn.prompt}
          </p>
          <p
            aria-live={turn.status === 'pending' ? 'off' : 'polite'}
            className={`w-fit max-w-[85%] rounded-2xl px-4 py-2 font-bold break-words whitespace-pre-wrap ${tone}`}
          >
            {turn.status === 'failed' ? '返事できなかった…' : turn.answer || '…'}
          </p>
        </div>
      ))}
    </div>
  )
}
