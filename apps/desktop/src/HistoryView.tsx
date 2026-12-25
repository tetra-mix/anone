import type { Turn, Visit } from '@anone/contracts'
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
  if (!snapshot.here.includes(mascotId) || !name) return <p className="h-full bg-paper p-4">いまはここにいません。</p>
  return (
    <main className="flex h-full flex-col bg-paper">
      <h1 className="border-b border-line px-4 py-3 text-sm font-medium">{name}とあなたの話</h1>
      <Lines
        turns={turns}
        opening={
          <>
            {visit ? <Opening visit={visit} /> : <p className="text-xs text-soft">ここでの会話は、友達には届きません。</p>}
            {worn && (
              <p className="flex w-fit items-center gap-2 rounded-[18px] bg-card px-4 py-2">
                <PinIcon pin={worn.pin} />
                {worn.giverName}が選んでくれたよ
              </p>
            )}
            {turns.length > 0 ? <Clear mascotId={mascotId} /> : <p className="text-sm text-soft">まだ何も話していません。</p>}
          </>
        }
      />
    </main>
  )
}

function Opening({ visit }: { visit: Visit }) {
  return (
    <>
      <p className="rounded-xl border border-line px-3 py-2 text-xs text-soft">
        この会話はあなたと{visit.mascotName}だけのものです。{visit.ownerName}に届くのは、あなたが選んだピンだけです。
      </p>
      {visit.note && (
        <div>
          <p className="text-xs text-soft">{visit.ownerName}から預かった一言</p>
          <p className="mt-1 w-fit rounded-[18px] bg-card px-4 py-2">「{visit.note}」</p>
        </div>
      )}
    </>
  )
}

function Clear({ mascotId }: { mascotId: string }) {
  const { busy, error, run } = useAction()
  return (
    <>
      <button type="button" className="text-xs text-soft underline" disabled={busy} onClick={() => run(() => host.clearTurns(mascotId))}>
        ここまでの会話を消す
      </button>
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
      className="flex-1 space-y-3 overflow-y-auto p-4"
      onScroll={({ currentTarget: e }) => {
        atEnd.current = e.scrollHeight - e.scrollTop - e.clientHeight < 24
      }}
    >
      {opening}
      {turns.map((turn) => (
        <div key={turn.id} className="space-y-2">
          <p className="ml-auto w-fit max-w-[85%] rounded-[18px] bg-leaf px-4 py-2 break-words whitespace-pre-wrap text-on-leaf">
            {turn.prompt}
          </p>
          <p
            aria-live={turn.status === 'pending' ? 'off' : 'polite'}
            className="w-fit max-w-[85%] rounded-[18px] bg-card px-4 py-2 break-words whitespace-pre-wrap"
          >
            {turn.status === 'failed' ? <span className="text-soft">返事ができませんでした。</span> : turn.answer || '…'}
          </p>
        </div>
      ))}
    </div>
  )
}
