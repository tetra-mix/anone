import { useEffect, useRef, useState } from 'react'
import { host } from '../host.ts'
import { Desk, moveDesk } from './Desk.tsx'
import type { Frame } from './director.ts'
import { clamp, spring } from './motion.ts'

const SIZE = { width: 900, height: 650 }
/** From one picture to the next at rest, in milliseconds. As on the desktop, see IDLE in artist.rs. */
const IDLE = 66
/** A picture of the screen, which comes after the wait. */
const REFRESH = 16

/** Says what there is to see at a time, in seconds. */
export interface Leads {
  /** The last picture stays. */
  waits: boolean
  /** Nothing moves but what Ambit does by itself, as breathing. Fewer pictures do for that. */
  rests?: boolean
  frame(now: number): Frame
}

/** Shows what the director says. Ambit draws the mascots, one picture at a time, and the page everything around them. */
export function Theater({ director, still }: { director: Leads; still: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const desk = useRef<HTMLDivElement>(null)
  const shadows = useRef<HTMLDivElement>(null)
  const bubbles = useRef<HTMLDivElement>(null)
  const plain = useRef<HTMLImageElement>(null)
  const [cannotDraw, setCannotDraw] = useState(false)

  useEffect(() => {
    let live = true
    let failed = false
    let before = performance.now()
    const scale = window.devicePixelRatio || 1
    const context = canvas.current!.getContext('2d')!
    canvas.current!.width = Math.round(SIZE.width * scale)
    canvas.current!.height = Math.round(SIZE.height * scale)

    let timer = 0
    const next = () => requestAnimationFrame(() => live && void step())
    // Each picture goes from the GPU through the app to the page, which costs a lot for someone who only stands there.
    const later = () => {
      timer = window.setTimeout(next, Math.max(0, before + IDLE - REFRESH - performance.now()))
    }
    const step = async () => {
      if (director.waits) return next()
      const now = performance.now()
      const frame = director.frame(now / 1000)
      let picture: ArrayBuffer | null = null
      if (!failed) {
        const play = { acts: frame.acts, size: [SIZE.width, SIZE.height] as [number, number], scale, ms: now - before, still }
        let isElsewhere = false
        picture = await host.perform(play).catch((code) => {
          isElsewhere = code === 'CONFLICT'
          return null
        })
        if (!live) return
        // They are on the desktop, or not here yet.
        if (!picture && (director.waits || isElsewhere)) return next()
        if (!picture) {
          failed = true
          setCannotDraw(true)
        }
      }
      before = now
      context.clearRect(0, 0, context.canvas.width, context.canvas.height)
      if (picture) put(context, picture)
      for (const cut of frame.cuts ?? []) context.clearRect(...(cut.map((length) => Math.round(length * scale)) as typeof cut))
      moveDesk(desk.current!, frame.film, now / 1000)
      drawShadows(shadows.current!, frame)
      drawBubbles(bubbles.current!, frame)
      const own = frame.acts.find((act) => act.who === 'own')
      if (plain.current) {
        plain.current.hidden = !own
        if (own) plain.current.style.transform = `translate(${own.x! - 128}px, ${own.y! - 200}px) scale(${own.side! / 256})`
      }
      if (director.rests) later()
      else next()
    }
    void step()
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [director, still])

  return (
    <>
      <Desk ref={desk} />
      <div className="pointer-events-none absolute inset-0 z-2 overflow-hidden" aria-hidden>
        <div ref={shadows} />
        <canvas ref={canvas} className="absolute inset-0 size-full" />
        {cannotDraw && <img ref={plain} src={`${import.meta.env.BASE_URL}anone.png`} alt="" className="absolute top-0 left-0 size-64 origin-[50%_78%]" />}
        <div ref={bubbles} />
      </div>
    </>
  )
}

/** Four numbers say which part of the window it is, see theater.rs. */
function put(context: CanvasRenderingContext2D, picture: ArrayBuffer) {
  const [x, y, width, height] = new Int32Array(picture, 0, 4) as unknown as [number, number, number, number]
  if (width && height) context.putImageData(new ImageData(new Uint8ClampedArray(picture, 16), width, height), x, y)
}

/** As many children as there are things to show. */
function children(parent: HTMLElement, count: number, className: string) {
  while (parent.childElementCount > count) parent.lastElementChild!.remove()
  while (parent.childElementCount < count) parent.append(Object.assign(document.createElement('div'), { className }))
  return [...parent.children] as HTMLElement[]
}

function drawShadows(parent: HTMLElement, { shadows }: Frame) {
  children(parent, shadows.length, 'setup-shadow').forEach((element, i) => {
    const { x, y, width, height, opacity } = shadows[i]!
    Object.assign(element.style, { left: `${x}px`, top: `${y}px`, width: `${width}px`, height: `${height}px`, opacity })
  })
}

function drawBubbles(parent: HTMLElement, { bubbles }: Frame) {
  children(parent, bubbles.length, 'setup-bubble').forEach((element, i) => {
    const { x, y, text, since, left } = bubbles[i]!
    if (element.textContent !== text) element.textContent = text
    const goes = clamp(left / 0.16)
    Object.assign(element.style, {
      left: `${clamp(x, element.offsetWidth / 2 + 8, SIZE.width - element.offsetWidth / 2 - 8)}px`,
      top: `${y}px`,
      opacity: clamp(since * 14) * goes,
      transform: `translate(-50%, -100%) scale(${(0.4 + 0.6 * spring(since, 0)) * (0.9 + 0.1 * goes)})`,
    })
  })
}
