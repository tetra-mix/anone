import { PINS, type Visit } from '@anone/contracts'
import { useEffect, useLayoutEffect, useRef, useState } from 'react'
import { type Snapshot, host, useAction, useHost } from './host.ts'
import { PIN_NAMES, PinIcon, useEscape, whoAnswers, whoHears } from './ui.tsx'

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
  const [toAll, setToAll] = useState(false)
  const state = snapshot?.state
  const visit = state?.visits.find((v) => v.mascotId === mascotId && v.hostId === state.me.userId && v.state === 'active')
  const name = mascotId === state?.me.mascotId ? state?.me.mascotName : visit?.mascotName
  const here = Boolean(state && mascotId && name && snapshot?.here.includes(mascotId))
  // Who else is here. When that one leaves, what was meant for both does not go to one alone.
  const guest = state?.visits.find((v) => v.hostId === state.me.userId && v.state === 'active' && snapshot?.here.includes(v.mascotId))
  // The server has nothing to do with what is said then.
  const direct = visit ? Boolean(visit.link) : Boolean(snapshot?.ownHead)
  const both = here && state && guest && snapshot?.here.includes(state.me.mascotId) ? guest : null
  return (
    <div ref={box} className={`bubble bubble-${tail?.side ?? 'right'}`} style={{ '--at': `${tail?.at ?? 0}px` } as React.CSSProperties}>
      {snapshot && mascotId && (
        <>
          {both && <To name={name ?? ''} toAll={toAll} change={setToAll} />}
          {both && toAll ? (
            <WritingToAll key={both.id} visitId={both.id} />
          ) : (
            <WritingToOne key={mascotId} mascotId={mascotId} name={name ?? ''} here={here} online={snapshot.online || (direct && !visit)} sentTo={direct ? undefined : state?.me.answersBy} direct={direct} />
          )}
          {here && !(both && toAll) && visit && !visit.pin && <Pins key={visit.id} visit={visit} />}
          {here && state && !direct && !(both && toAll) && <Once id={mascotId + (visit ?? state.me).loose}>{whoHears(visit ?? state.me)}</Once>}
          {here && state?.me.answersBy && !direct && !(both && toAll) && <Once id={`answers:${state.me.answersBy}`}>{whoAnswers(state.me.answersBy)}</Once>}
          {here && state?.me.remembers && !direct && !(both && toAll) && <Once id="remembers">会話は覚えます。「家」でやめられます</Once>}
          {here && visit && direct && !(both && toAll) && <Once id={`direct:${visit.ownerId}`}>話したことは、{visit.ownerName}のPCに届きます</Once>}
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

/** Who will hear it, to be seen before anything is written. */
function To({ name, toAll, change }: { name: string; toAll: boolean; change: (toAll: boolean) => void }) {
  return (
    <div role="group" aria-label="だれに話すか" className="mb-2 flex gap-1 text-xs">
      {[false, true].map((all) => (
        <button
          key={String(all)}
          type="button"
          aria-pressed={toAll === all}
          className={`max-w-40 truncate rounded-full px-2.5 py-1 ${toAll === all ? 'bg-ink text-paper' : 'bg-panel'}`}
          onClick={() => change(all)}
        >
          {all ? 'ふたりに' : `${name}だけに`}
        </button>
      ))}
    </div>
  )
}

interface ToOne {
  mascotId: string
  name: string
  here: boolean
  online: boolean
  /** The bubble says so below, the first time. */
  sentTo?: string
  /** The server does not hear it. */
  direct: boolean
}

function WritingToOne({ mascotId, name, here, online, sentTo, direct }: ToOne) {
  // Nothing of what is said is kept then, but for what the own mascot has made of it.
  const before = direct ? '日記' : '前の話'
  const waits = !here ? 'いまは留守です' : !online ? 'つなぎ直しています' : null
  return (
    <Writing
      draftId={mascotId}
      keep={(text) => host.setDraft(mascotId, text)}
      send={(text) => host.say(mascotId, text, sentTo)}
      label={`${name}に話しかける`}
      waits={waits}
    >
      <button type="button" title={before} aria-label={before} className="shrink-0" onClick={() => void (direct ? host.openDiary() : host.openHistory())}>
        <svg width="22" height="22" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
          <path d="M12 7.5V12l3 2M4 5v4h4M4.5 9a8.5 8.5 0 1 1-1 4" />
        </svg>
      </button>
    </Writing>
  )
}

/** Both hear it, and each of them may answer or not. So it only says that it has arrived. */
function WritingToAll({ visitId }: { visitId: string }) {
  const [said, setSaid] = useState('')
  const send = async (text: string) => {
    await host.sayToAll(text)
    setSaid(text)
  }
  return (
    <>
      <Writing draftId={visitId} keep={(text) => host.setDraftToAll(visitId, text)} send={send} label="ふたりに話しかける" waits={null} />
      <p role="status" className="mt-1.5 truncate text-xs">
        {said ? `届いた「${said}」` : 'ふたりに聞こえます。あとに残りません'}
      </p>
    </>
  )
}

interface WritingProps {
  draftId: string
  keep: (text: string) => Promise<void>
  send: (text: string) => Promise<void>
  label: string
  /** Why it cannot be sent now. */
  waits: string | null
  children?: React.ReactNode
}

function Writing({ draftId, keep, send, label, waits, children }: WritingProps) {
  const [text, setText] = useDraft(draftId, keep)
  const { busy, error, run } = useAction()
  const submit = async () => {
    const said = text.trim()
    if (!said || waits) return
    if (await run(() => send(said))) setText('')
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
          aria-label={`${label}。Enterで送る`}
          placeholder={label}
          className="field-sizing-content block max-h-28 min-w-0 flex-1 resize-none bg-transparent outline-0! placeholder:text-ink/70"
          onChange={(e) => setText(e.target.value)}
          onKeyDown={(e) => {
            // WebKit ends the composition before the Enter that did it, and marks that key with 229.
            if (e.key !== 'Enter' || e.shiftKey || e.nativeEvent.isComposing || e.keyCode === 229) return
            e.preventDefault()
            void submit()
          }}
        />
        {children}
      </div>
      <Alert text={waits ?? error} />
    </>
  )
}

function useDraft(id: string, keep: (text: string) => Promise<void>) {
  const [text, setText] = useState('')
  useEffect(() => {
    void host.draft(id).then((saved) => setText((typed) => typed || saved))
  }, [id])
  const change = (next: string) => {
    setText(next)
    void keep(next)
  }
  return [text, change] as const
}
