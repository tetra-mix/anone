import { PINS, type Visit } from '@anone/contracts'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { type Snapshot, host, useAction, useHost } from './host.ts'
import { PIN_NAMES, PinIcon, useEscape } from './ui.tsx'

/** Where the mascot is from here. */
export interface Tail {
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
  useEscape(close)
  return <Bubble snapshot={snapshot} mascotId={mascotId} tail={tail} />
}

export function Bubble({ snapshot, mascotId, tail }: { snapshot: Snapshot | null; mascotId: string | null; tail: Tail | null }) {
  const box = useFittingWindow()
  const state = snapshot?.state
  const visit = state?.visits.find((v) => v.mascotId === mascotId && v.hostId === state.me.userId && v.state === 'active')
  const name = mascotId === state?.me.mascotId ? state?.me.mascotName : visit?.mascotName
  const here = Boolean(mascotId && name && snapshot?.here.includes(mascotId))
  return (
    <div ref={box} className={`bubble bubble-${tail?.side ?? 'right'}`} style={{ '--at': `${tail?.at ?? 0}px` } as React.CSSProperties}>
      {snapshot && mascotId && (
        <>
          <Writing key={mascotId} mascotId={mascotId} name={name ?? ''} here={here} online={snapshot.online} />
          {here && visit && !visit.pin && <Pins key={visit.id} visit={visit} />}
          {here && <Once id={mascotId}>{visit ? `${visit.ownerName}に届くのはピンだけ` : '友達には届きません'}</Once>}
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

/** Said the first time only. The history says it always. */
function Once({ id, children }: { id: string; children: React.ReactNode }) {
  const key = `explained:${id}`
  const [isNew] = useState(() => !localStorage.getItem(key))
  useEffect(() => localStorage.setItem(key, '1'), [key])
  return isNew && <p className="mt-1.5 text-xs">{children}</p>
}

function Pins({ visit }: { visit: Visit }) {
  const { busy, error, run } = useAction()
  return (
    <>
      <div role="group" aria-label={`${visit.ownerName}へのおみやげ`} className="mt-2 flex items-center gap-1.5">
        <span className="mr-0.5 text-xs">おみやげ</span>
        {PINS.map((pin) => (
          <button
            key={pin}
            type="button"
            disabled={busy}
            title={PIN_NAMES[pin]}
            className="rounded-full transition-transform hover:scale-115 disabled:opacity-50"
            onClick={() => run(() => host.givePin(visit.mascotId, visit.id, pin))}
          >
            <PinIcon pin={pin} />
          </button>
        ))}
      </div>
      <Alert text={error} />
    </>
  )
}

const Alert = ({ text }: { text: string | null }) =>
  text && (
    <p role="alert" className="mt-1.5 text-xs">
      {text}
    </p>
  )

function Writing({ mascotId, name, here, online }: { mascotId: string; name: string; here: boolean; online: boolean }) {
  const [text, setText] = useDraft(mascotId)
  const { busy, error, run } = useAction()
  const waits = !here ? 'いまは留守です' : !online ? 'つなぎ直しています' : null
  const send = async () => {
    const said = text.trim()
    if (!said || waits) return
    if (await run(() => host.say(mascotId, said))) setText('')
  }
  return (
    <>
      <div className="flex items-start gap-2">
      <textarea
        autoFocus
        rows={1}
        maxLength={2000}
        value={text}
        readOnly={busy}
        aria-label={`${name}に話しかける。Enterで送る`}
        placeholder={`${name}に話しかける`}
        className="field-sizing-content block max-h-28 min-w-0 flex-1 resize-none bg-transparent outline-0! placeholder:text-on-write/70"
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          // WebKit ends the composition before the Enter that did it, and marks that key with 229.
          if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing || e.keyCode === 229) return
          e.preventDefault()
          void send()
        }}
      />
        <button type="button" title="前の話" aria-label="前の話" className="shrink-0" onClick={() => void host.openHistory()}>
          <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
            <path d="M12 7.5V12l3 2M4 5v4h4M4.5 9a8.5 8.5 0 1 1-1 4" />
          </svg>
        </button>
      </div>
      <Alert text={waits ?? error} />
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
