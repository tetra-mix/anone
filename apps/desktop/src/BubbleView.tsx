import { PINS, type Visit } from '@anone/contracts'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { host, useAction, useHost } from './host.ts'
import { PIN_NAMES, PinIcon, useEscape } from './ui.tsx'

/** Where the mascot is from here. */
interface Tail {
  side: 'above' | 'left' | 'right'
  /** From the left in pixels, for the one above. */
  at: number
}

const close = () => void host.close()
const never = () => new Promise<never>(() => {})

/** What the person writes in. The mascot answers in a bubble of its own, which the window of the mascots draws. */
export function BubbleView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const mascotId = useHost('chat', host.chatWith)
  const tail = useHost<Tail>('tail', never)
  const box = useFittingWindow()
  useEscape(close)
  const state = snapshot?.state
  const visit = state?.visits.find((v) => v.mascotId === mascotId && v.hostId === state.me.userId && v.state === 'active')
  const name = mascotId === state?.me.mascotId ? state?.me.mascotName : visit?.mascotName
  const here = Boolean(mascotId && name && snapshot?.here.includes(mascotId))
  return (
    <div ref={box} className={`bubble bubble-${tail?.side ?? 'right'}`} style={{ '--at': `${tail?.at ?? 0}px` } as React.CSSProperties}>
      {snapshot && mascotId && (
        <>
          {visit && here && <Visiting key={visit.id} visit={visit} />}
          {here && !visit && <Once id="own">ここでの話は、友達には届きません。</Once>}
          <Writing key={mascotId} mascotId={mascotId} name={name ?? ''} here={here} online={snapshot.online} />
          <p className="sr-only" aria-live="polite">
            {snapshot.turns[mascotId]?.findLast((turn) => turn.status !== 'pending')?.answer}
          </p>
        </>
      )}
    </div>
  )
}

/** The window is as high as what is in it, because what is transparent takes clicks too. */
function useFittingWindow() {
  const box = useRef<HTMLDivElement>(null)
  const fitted = useRef(0)
  const fit = () => {
    const element = box.current
    // The window is not shown before there is something in it.
    if (!element?.childElementCount) return
    const height = Math.ceil(element.offsetTop + element.offsetHeight)
    if (height !== fitted.current) void host.fitBubble((fitted.current = height))
  }
  // An observer hears nothing in a window that is still hidden.
  useLayoutEffect(fit)
  useEffect(() => {
    const observer = new ResizeObserver(fit)
    observer.observe(box.current!)
    return () => observer.disconnect()
  }, [])
  return box
}

/** Said the first time only. It can be read again in the history. */
function Once({ id, children }: { id: string; children: React.ReactNode }) {
  const key = `explained:${id}`
  const [isNew] = useState(() => !localStorage.getItem(key))
  useEffect(() => localStorage.setItem(key, '1'), [key])
  return isNew && <p className="mb-1.5 text-xs text-soft">{children}</p>
}

function Visiting({ visit }: { visit: Visit }) {
  const { busy, error, run } = useAction()
  return (
    <>
      <Once id={visit.mascotId}>
        この話は、あなたと{visit.mascotName}だけのものです。{visit.ownerName}に届くのは、あなたが選んだピンだけです。
      </Once>
      {visit.note && (
        <Once id={visit.id}>
          {visit.ownerName}から預かった一言「{visit.note}」
        </Once>
      )}
      {!visit.pin && (
        <div role="group" aria-label={`ピンを1つ選んで、${visit.ownerName}に見せる`} className="mb-1 flex items-center gap-1">
          {PINS.map((pin) => (
            <button
              key={pin}
              type="button"
              disabled={busy}
              title={`${PIN_NAMES[pin]}を持たせて、${visit.ownerName}に見せる`}
              aria-label={PIN_NAMES[pin]}
              className="rounded-full p-1 hover:bg-line disabled:opacity-50"
              onClick={() => run(() => host.givePin(visit.mascotId, visit.id, pin))}
            >
              <PinIcon pin={pin} size={22} />
            </button>
          ))}
          <span className="ml-1 text-xs text-soft">おみやげに1つ</span>
        </div>
      )}
      {error && (
        <p role="alert" className="mb-1 text-xs">
          {error}
        </p>
      )}
    </>
  )
}

function Writing({ mascotId, name, here, online }: { mascotId: string; name: string; here: boolean; online: boolean }) {
  const [text, setText] = useDraft(mascotId)
  const { busy, error, run } = useAction()
  const waits = !here ? 'いまはここにいません。' : !online ? '居場所を確認しています。' : null
  const send = async () => {
    const said = text.trim()
    if (!said || waits) return
    if (await run(() => host.say(mascotId, said))) setText('')
  }
  return (
    <>
      {(waits ?? error) && (
        <p role="alert" className="mb-1 text-xs">
          {waits ?? error}
        </p>
      )}
      <textarea
        autoFocus
        rows={1}
        maxLength={2000}
        value={text}
        readOnly={busy}
        aria-label={`${name}に話しかける。Enterで送る`}
        placeholder={`${name}に話しかける`}
        className="field-sizing-content block max-h-28 w-full resize-none bg-transparent outline-0!"
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          // WebKit ends the composition before the Enter that did it, and marks that key with 229.
          if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing || e.keyCode === 229) return
          e.preventDefault()
          void send()
        }}
      />
      <button type="button" className="mt-1 ml-auto block text-xs text-soft underline" onClick={() => void host.openHistory()}>
        前の話
      </button>
    </>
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
