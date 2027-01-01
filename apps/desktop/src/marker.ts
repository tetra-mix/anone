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
 * The marker for what friends are not to hear of. A stroke over the sentences draws the mark, and another one takes it away.
 * `explain` is for a sentence that there is more to say about.
 */
export function useMarker(lines: DiaryLine[], explain: (id: number | null) => void) {
  /** What was drawn here, until the diary has it too. */
  const [drawn, setDrawn] = useState<Record<number, boolean>>({})
  const [error, setError] = useState<string | null>(null)
  const stroke = useRef<Stroke | null>(null)
  const isPress = useRef(true)
  const writing = useRef(Promise.resolve())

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
      const now = stroke.current
      if (!now) return
      const far = Math.hypot(x - now.x, y - now.y)
      if (!now.isDrawn) {
        if (far < STROKE_PX) return
        now.isDrawn = true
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
      // The click that comes after it is not one.
      isPress.current = false
      setTimeout(() => (isPress.current = true))
      if (type === 'pointercancel') undraw(now.ids)
      else if (now.on !== null) mark(now.ids, now.on)
      else if (now.fixed !== null) explain(now.fixed)
    }
    window.addEventListener('pointermove', onMove)
    window.addEventListener('pointerup', onEnd)
    window.addEventListener('pointercancel', onEnd)
    return () => {
      window.removeEventListener('pointermove', onMove)
      window.removeEventListener('pointerup', onEnd)
      window.removeEventListener('pointercancel', onEnd)
    }
  })

  return {
    isMarked,
    mark,
    error,
    /** For the paper. */
    begin: (e: Press) => {
      if (e.button === 0) stroke.current = { x: e.clientX, y: e.clientY, isDrawn: false, on: null, ids: [], fixed: null }
    },
    /** Whether a click is a press, and not the end of a stroke. */
    isPress: () => isPress.current,
  }
}
