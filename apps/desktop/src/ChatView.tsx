import { PINS, type Turn, type Visit } from '@anone/contracts'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { host, useAction, useHost } from './host.ts'
import { Button, PIN_NAMES, PinIcon, Problem, useEscape } from './ui.tsx'

const close = () => void host.close()

export function ChatView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const mascotId = useHost('chat', host.chatWith)
  useEscape(close)
  const state = snapshot?.state
  if (!snapshot || !state || !mascotId) return <Shell title="" />

  const visit = state.visits.find((v) => v.mascotId === mascotId && v.hostId === state.me.userId && v.state === 'active')
  const isOwn = mascotId === state.me.mascotId
  const worn = isOwn && state.memories.find((m) => m.ownerId === state.me.userId && m.worn)
  const turns = snapshot.turns[mascotId] ?? []
  const name = isOwn ? state.me.mascotName : visit?.mascotName
  if (!snapshot.here.includes(mascotId) || !name) return <Gone key={mascotId} mascotId={mascotId} />
  return (
    <Shell title={`${name}とあなたの会話`}>
      <Lines
        turns={turns}
        opening={
          <>
            {visit ? (
              <Opening visit={visit} />
            ) : (
              <p className="text-xs text-soft">ここでの会話は、友達には届きません。</p>
            )}
            {worn && (
              <p className="flex w-fit items-center gap-2 rounded-[18px] bg-card px-4 py-2">
                <PinIcon pin={worn.pin} />
                {worn.giverName}が選んでくれたよ
              </p>
            )}
            {turns.length > 0 && <Clear mascotId={mascotId} />}
          </>
        }
      />
      {visit && <Pins visit={visit} />}
      <Composer key={mascotId} mascotId={mascotId} name={name} waiting={!snapshot.online} />
    </Shell>
  )
}

function Shell({ title, children }: { title: string; children?: React.ReactNode }) {
  return (
    <div className="flex h-full flex-col overflow-hidden border border-line bg-paper">
      <header className="flex items-center justify-between border-b border-line pl-4" data-tauri-drag-region>
        <h1 className="pointer-events-none truncate text-sm font-medium">{title}</h1>
        <button type="button" aria-label="閉じる" onClick={close} className="size-11 shrink-0 text-soft">
          ✕
        </button>
      </header>
      {children}
    </div>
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

function Pins({ visit }: { visit: Visit }) {
  const { busy, error, run } = useAction()
  return (
    <section className="space-y-2 border-t border-line px-4 py-3">
      {visit.pin ? (
        <p className="flex items-center gap-2 text-sm">
          <PinIcon pin={visit.pin} />
          帰ったら、{visit.ownerName}に見せます
        </p>
      ) : (
        <>
          <h2 className="text-xs text-soft">ピンを1つ選んで、{visit.ownerName}に見せる</h2>
          <div className="flex gap-2">
            {PINS.map((pin) => (
              <Button
                key={pin}
                aria-label={PIN_NAMES[pin]}
                title={PIN_NAMES[pin]}
                className="px-2!"
                disabled={busy}
                onClick={() => run(() => host.givePin(visit.mascotId, visit.id, pin))}
              >
                <PinIcon pin={pin} />
              </Button>
            ))}
          </div>
        </>
      )}
      <Problem text={error} />
      <button type="button" className="text-xs text-soft underline" disabled={busy} onClick={() => run(() => host.act(visit.mascotId, visit.id, 'dismiss'))}>
        そろそろ帰してあげる
      </button>
    </section>
  )
}

function Composer({ mascotId, name, waiting }: { mascotId: string; name: string; waiting: boolean }) {
  const [text, setText] = useDraft(mascotId)
  const { busy, error, run } = useAction()
  const send = async () => {
    const said = text.trim()
    if (!said || waiting) return
    if (await run(() => host.say(mascotId, said))) setText('')
  }
  return (
    <form
      className="space-y-2 border-t border-line p-3"
      onSubmit={(e) => {
        e.preventDefault()
        void send()
      }}
    >
      <Problem text={waiting ? '居場所を確認しています。' : error} />
      <div className="flex items-end gap-2">
        <textarea
          autoFocus
          rows={1}
          maxLength={2000}
          value={text}
          aria-label={`${name}に話しかける`}
          placeholder={`${name}に話しかける`}
          className="field-sizing-content max-h-28 min-h-11 flex-1 resize-none rounded-xl border border-line bg-card px-3 py-2.5"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            // WebKit ends the composition before the Enter that did it, and marks that key with 229.
            if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing || e.keyCode === 229) return
            e.preventDefault()
            void send()
          }}
        />
        <Button primary type="submit" disabled={busy || waiting || !text.trim()}>
          送る
        </Button>
      </div>
    </form>
  )
}

/** The mascot left while the chat was open. What was not sent yet can still be taken along. */
function Gone({ mascotId }: { mascotId: string }) {
  const [text] = useDraft(mascotId)
  return (
    <Shell title="">
      <div className="space-y-3 p-4">
        <p>いまはここにいません。</p>
        {text && (
          <>
            <p className="text-sm text-soft">送っていない文があります。</p>
            <textarea readOnly value={text} className="h-32 w-full rounded-xl border border-line bg-card p-3" />
          </>
        )}
        <Button onClick={() => void host.openHome()}>家を開く</Button>
      </div>
    </Shell>
  )
}

function useDraft(mascotId: string) {
  const [text, setText] = useState('')
  useEffect(() => {
    void host.draft(mascotId).then((saved) => setText((typed) => typed || saved))
  }, [mascotId])
  const change = (next: string) => {
    setText(next)
    void host.setDraft(mascotId, next)
  }
  return [text, change] as const
}
