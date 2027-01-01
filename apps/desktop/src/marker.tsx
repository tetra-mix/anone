import { type PointerEvent as Press, useEffect, useRef, useState } from 'react'
import { type DiaryLine, host, messageOf } from './host.ts'

/** From here on it is a stroke, and no longer a press. */
const STROKE_PX = 6

interface Stroke {
  x: number
  y: number
  isDrawn: boolean
  /** What it does to all that it touches: the opposite of what the first one was. */
  on: boolean | null
  ids: number[]
  /** It went over something that friends never hear of, marked or not. */
  fixed: number | null
}

/**
 * The marker for what friends are not to hear of. A stroke over the sentences draws the mark, and another one takes it away, with
 * the pen in the hand or not. With it in the hand, a press does so too. `explain` is for a sentence that there is more to say about.
 */
export function useMarker(lines: DiaryLine[], explain: (id: number | null) => void) {
  const [isHeld, setHeld] = useState(false)
  const [isDrawing, setDrawing] = useState(false)
  /** What was drawn here, until the diary has it too. */
  const [drawn, setDrawn] = useState<Record<number, boolean>>({})
  const [error, setError] = useState<string | null>(null)
  const stroke = useRef<Stroke | null>(null)
  const isPress = useRef(true)
  const writing = useRef(Promise.resolve())
  const hand = useRef<HTMLDivElement>(null)
  const place = useRef<[x: number, y: number]>([-999, 0])

  const isMarked = (line: DiaryLine) => drawn[line.id] ?? line.share.state === 'blocked'
  const undraw = (ids: number[]) => setDrawn((all) => Object.fromEntries(Object.entries(all).filter(([id]) => !ids.includes(Number(id)))))
  useEffect(() => undraw(lines.filter((line) => (line.share.state === 'blocked') === drawn[line.id]).map((line) => line.id)), [lines])

  const mark = (ids: number[], on: boolean) => {
    setDrawn((all) => ({ ...all, ...Object.fromEntries(ids.map((id) => [id, on])) }))
    setError(null)
    // One after the other, so that the last stroke is the one that counts.
    writing.current = writing.current.then(async () => {
      for (const id of ids) {
        try {
          await host.crossOut(id, on)
        } catch (e) {
          undraw([id])
          setError(messageOf(e))
        }
      }
    })
    // What has been told cannot be taken back, and that has to be said.
    const told = on && lines.find((line) => ids.includes(line.id) && line.told.length > 0)
    if (told) explain(told.id)
  }

  const touch = (now: Stroke, x: number, y: number) => {
    const id = Number(document.elementFromPoint(x, y)?.closest<HTMLElement>('[data-line]')?.dataset.line)
    const line = lines.find((each) => each.id === id)
    if (!line || now.ids.includes(id)) return
    if (line.share.state === 'never') {
      now.fixed = id
      return
    }
    now.on ??= !isMarked(line)
    now.ids.push(id)
    setDrawn((all) => ({ ...all, [id]: now.on! }))
  }

  useEffect(() => {
    const onMove = ({ clientX: x, clientY: y }: PointerEvent) => {
      place.current = [x, y]
      if (hand.current) hand.current.style.translate = `${x}px ${y}px`
      const now = stroke.current
      if (!now) return
      const far = Math.hypot(x - now.x, y - now.y)
      if (!now.isDrawn) {
        if (far < STROKE_PX) return
        now.isDrawn = true
        setDrawing(true)
        explain(null)
      }
      // A quick hand leaves out much of the way.
      const steps = Math.ceil(far / STROKE_PX)
      for (let i = 0; i <= steps; i++) touch(now, now.x + ((x - now.x) * i) / steps, now.y + ((y - now.y) * i) / steps)
      now.x = x
      now.y = y
    }
    const onEnd = ({ type }: PointerEvent) => {
      const now = stroke.current
      stroke.current = null
      if (!now?.isDrawn) return
      setDrawing(false)
      // The click that comes after it is not one.
      isPress.current = false
      setTimeout(() => (isPress.current = true))
      if (type === 'pointercancel') undraw(now.ids)
      else if (now.on !== null) mark(now.ids, now.on)
      else if (now.fixed !== null) explain(now.fixed)
    }
    const onKey = (e: KeyboardEvent) => {
      if (e.key !== 'Escape' || !isHeld) return
      // It is for the pen, and not for the window.
      e.stopPropagation()
      setHeld(false)
    }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onEnd)
    window.addEventListener('pointercancel', onEnd)
    window.addEventListener('keydown', onKey, true)
    return () => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onEnd)
      window.removeEventListener('pointercancel', onEnd)
      window.removeEventListener('keydown', onKey, true)
    }
  })

  const [x, y] = place.current
  return {
    isMarked,
    mark,
    error,
    isHeld,
    /** Picks it up, or puts it down. */
    hold: () => {
      setHeld(!isHeld)
      explain(null)
    },
    /** For the paper. */
    begin: (e: Press) => {
      if (e.button === 0) stroke.current = { x: e.clientX, y: e.clientY, isDrawn: false, on: null, ids: [], fixed: null }
    },
    /** A press on a sentence, or the key for it. Says whether the pen took it. */
    press: (line: DiaryLine) => {
      if (!isPress.current) return true
      if (!isHeld || line.share.state === 'never') return false
      explain(null)
      mark([line.id], !isMarked(line))
      return true
    },
    isInHand: isHeld || isDrawing,
    inHand: (isHeld || isDrawing) && (
      <div ref={hand} aria-hidden className="pointer-events-none fixed top-0 left-0 z-10" style={{ translate: `${x}px ${y}px` }}>
        <Pen className="origin-[0_50%] -translate-y-1/2 -rotate-52 drop-shadow-[0_3px_3px_#0003]" />
      </div>
    ),
  }
}

/** It says what it is for. Its tip is at the left. */
export const Pen = ({ className = '' }: { className?: string }) => (
  <svg width="156" height="26" viewBox="0 0 156 26" aria-hidden className={className}>
    <path d="M0 15 12 7v12L0 19Z" className="fill-guest" />
    <path d="M11 6.5 26 3v20l-15-3.5Z" className="fill-edge" />
    <path d="M25 0h125a6 6 0 0 1 6 6v14a6 6 0 0 1-6 6H25Z" className="fill-paper" />
    <path d="M132 0h18a6 6 0 0 1 6 6v14a6 6 0 0 1-6 6h-18Z" className="fill-guest" />
    <path d="M25 0h5v26h-5Z" className="fill-guest" />
    <text x="81" y="18" textAnchor="middle" className="fill-ink text-[14px] font-semibold">
      話さない
    </text>
  </svg>
)
