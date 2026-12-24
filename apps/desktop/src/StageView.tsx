import { type PointerEvent, useLayoutEffect, useRef } from 'react'
import { type Actor, type Rect, type Scene, host, useHost } from './host.ts'
import { PinIcon, useLeft } from './ui.tsx'

const DRAG_FROM = 6

/** What is around the mascots, and a drawing for each of them where Ambit does not draw it behind this. */
export function StageView() {
  const scene = useHost('scene', host.scene)
  const native = useHost('native', host.native)
  const root = useRef<HTMLDivElement>(null)

  // Clicks anywhere else go through to what is behind the window.
  useLayoutEffect(() => {
    const measure = () => {
      const hits = [...(root.current?.querySelectorAll('[data-hit]') ?? [])].map((element): Rect => {
        const { x, y, width, height } = element.getBoundingClientRect()
        return [x, y, width, height]
      })
      void host.setHits(hits)
    }
    // It also measures right away. The window gets its size only when it is first shown.
    const observer = new ResizeObserver(measure)
    observer.observe(root.current!)
    return () => observer.disconnect()
  }, [scene])

  return (
    <div ref={root} className="relative h-full select-none" onContextMenu={openMenu}>
      {scene?.notice && <NoticeBubble notice={scene.notice} />}
      {scene?.actors.map((actor) => (
        <Mascot key={`${actor.place}-${actor.mascotId}`} actor={actor} drawn={native === false} />
      ))}
      {scene?.cushion && <Cushion {...scene.cushion} />}
    </div>
  )
}

function openMenu(event: React.MouseEvent) {
  event.preventDefault()
  void host.showMenu()
}

function NoticeBubble({ notice }: { notice: NonNullable<Scene['notice']> }) {
  return (
    <button
      type="button"
      data-hit
      onClick={() => void host.openHome()}
      className="absolute top-1 right-2 max-w-[300px] rounded-[18px] border border-line bg-paper px-4 py-2 text-left text-sm shadow-sm"
    >
      {notice.kind === 'wantsToCome'
        ? `${notice.ownerName}の${notice.mascotName}が遊びに来たいって`
        : `${notice.hostName}が「うちに来ない？」って`}
    </button>
  )
}

const SIDE = { own: 'right-2', guest: 'left-2' }

function Mascot({ actor, drawn }: { actor: Actor; drawn: boolean }) {
  return (
    <div className={`absolute bottom-0 h-[170px] w-[150px] ${SIDE[actor.place]}`}>
      <div key={actor.cue?.id} className={actor.cue ? `cue-${actor.cue.motion}` : ''}>
        <div className="h-[140px]">{drawn && <Drawing {...actor} />}</div>
        {actor.pin && (
          <span className={`absolute rounded-full bg-white/90 p-0.5 shadow ${drawn ? 'top-[88px] left-[88px]' : 'top-[112px] left-[84px]'}`}>
            <PinIcon pin={actor.pin} size={24} />
          </span>
        )}
      </div>
      <Handle label={`${actor.name}と話す`} onClick={() => void host.openChat(actor.mascotId)} />
      <p className="mx-auto mt-1 w-fit max-w-full truncate rounded-full bg-paper/90 px-3 text-xs text-ink">
        {actor.ownerName ? `${actor.ownerName}の${actor.name}` : actor.name}
      </p>
    </div>
  )
}

function Drawing({ mascotId, thinking }: Actor) {
  const color = colorOf(mascotId)
  return (
    <svg viewBox="0 0 150 140" className="breathe block h-[140px] w-[150px]" aria-hidden>
      <ellipse cx="75" cy="132" rx="42" ry="6" fill="#000" opacity=".12" />
      <path d="M42 48 36 22l22 14M108 48l6-26-22 14" fill={color} stroke={color} strokeWidth="8" strokeLinejoin="round" />
      <path d="M75 30c34 0 48 26 48 54s-18 46-48 46-48-18-48-46 14-54 48-54Z" fill={color} />
      <ellipse cx="75" cy="104" rx="27" ry="21" fill="#fff" opacity=".55" />
      <g fill="#2b2a28">
        <ellipse cx="57" cy="74" rx="4.5" ry={thinking ? 1.5 : 6} />
        <ellipse cx="93" cy="74" rx="4.5" ry={thinking ? 1.5 : 6} />
      </g>
      <path d="M69 85q6 5 12 0" fill="none" stroke="#2b2a28" strokeWidth="2.5" strokeLinecap="round" />
      <g fill="#f08a8a" opacity=".5">
        <circle cx="46" cy="86" r="6" />
        <circle cx="104" cy="86" r="6" />
      </g>
      {thinking && (
        <g fill="#8a8d88">
          <circle cx="112" cy="22" r="4" />
          <circle cx="124" cy="14" r="5" />
          <circle cx="138" cy="10" r="6" />
        </g>
      )}
    </svg>
  )
}

/** The part of a mascot that takes the pointer: a click talks, a drag moves the window. */
function Handle({ label, onClick }: { label: string; onClick: () => void }) {
  const from = useRef<[number, number] | null>(null)
  const move = (e: PointerEvent) => {
    if (!from.current) return
    const [x, y] = from.current
    if (Math.hypot(e.clientX - x, e.clientY - y) < DRAG_FROM) return
    from.current = null
    void host.drag()
  }
  return (
    <button
      type="button"
      data-hit
      aria-label={label}
      className="absolute top-[22px] left-[30px] h-[112px] w-[90px] cursor-pointer rounded-[40px]"
      onPointerDown={(e) => {
        from.current = e.button === 0 ? [e.clientX, e.clientY] : null
      }}
      onPointerMove={move}
      onPointerUp={() => {
        if (from.current) onClick()
        from.current = null
      }}
      onKeyDown={(e) => {
        if (e.key === 'Enter' || e.key === ' ') onClick()
      }}
    />
  )
}

function Cushion({ hostName, until }: NonNullable<Scene['cushion']>) {
  const left = useLeft(until)
  return (
    <button
      type="button"
      data-hit
      onClick={() => void host.openHome()}
      className="absolute right-2 bottom-0 flex max-w-[310px] flex-col items-center"
    >
      <svg width="64" height="30" viewBox="0 0 64 30" aria-hidden>
        <ellipse cx="32" cy="18" rx="30" ry="11" fill="#b9705d" />
        <ellipse cx="32" cy="14" rx="28" ry="9" fill="#d48f78" />
        <circle cx="32" cy="14" r="2" fill="#8f4d3d" />
      </svg>
      <span className="mt-1 max-w-full truncate rounded-full bg-paper/90 px-3 text-xs">
        {until ? `${hostName}のところ・${left}` : '移動中'}
      </span>
    </button>
  )
}

const COLORS = ['#f2c9a1', '#b9d7ea', '#cfe3b4', '#e6c3dc', '#f3dd8f', '#c9c3ec']
const colorOf = (id: string) => COLORS[parseInt(id.slice(0, 6), 16) % COLORS.length]
