import { type Ref } from 'react'
import type { Film } from './director.ts'
import { clamp, ease } from './motion.ts'
import { SCALE } from './play.ts'

const TYPED = [560, 720, 430]

/** The window in the introduction, with something to work on or a film in it. It is drawn in the measure of play.ts. */
export const Desk = ({ ref }: { ref: Ref<HTMLDivElement> }) => (
  <div ref={ref} aria-hidden hidden className="absolute top-0 left-0 w-[1920px] origin-top-left" style={{ scale: SCALE }}>
    <div data-glow className="setup-film shadow-[0_0_0_6px_var(--color-own),0_0_56px_14px_rgb(134_200_234/0.95)]" />
    <div data-film className="setup-film overflow-hidden bg-paper shadow-[0_0_0_2px_rgb(20_40_60/0.1),0_30px_70px_rgb(16_44_66/0.16)]">
      <i className="left-5 bg-[#ff5f57]" />
      <i className="left-[45px] bg-[#dcdce0]" />
      <i className="left-[70px] bg-[#dcdce0]" />
      <svg data-work className="absolute top-[50px] left-0" width="912" height="480" viewBox="0 0 912 480">
        <rect width="912" height="480" fill="#f4f4f7" />
        <rect x="70" y="40" width="772" height="460" rx="8" fill="#fff" />
        <text x="120" y="118" fontSize="42" fontWeight="700" fill="#1d1c1f">
          今日の仕事
        </text>
        <g data-lines fill="#d3d8de">
          {TYPED.map((_, i) => (
            <rect key={i} x="120" y={162 + i * 50} height="20" rx="10" />
          ))}
        </g>
        <text data-asleep x="120" y="345" fontSize="36" fontWeight="500" fill="#1d1c1f" />
        <rect data-caret width="4" height="38" rx="2" fill="#3f97cc" />
      </svg>
      <svg data-guitar className="absolute top-[50px] left-0" width="912" height="480" preserveAspectRatio="xMidYMid slice" viewBox="0 0 860 450"><rect width="860" height="450" fill="#f6c27a"/><circle cx="640" cy="120" r="300" fill="#f9d193"/>
<g transform="translate(440 236) rotate(-24)"><rect x="96" y="-17" width="300" height="34" rx="5" fill="#6b4430"/><path d="M390-24h62q10 24 0 48h-62z" fill="#4f3123"/><g fill="#e9e3d8"><circle cx="404" cy="-31" r="6"/><circle cx="424" cy="-31" r="6"/><circle cx="444" cy="-31" r="6"/><circle cx="404" cy="31" r="6"/><circle cx="424" cy="31" r="6"/><circle cx="444" cy="31" r="6"/></g>
<path d="M116 0c0-70-44-92-88-92-44 0-52 20-88 20-50 0-112-30-148-30-62 0-94 48-94 102s32 102 94 102c36 0 98-30 148-30 36 0 44 20 88 20 44 0 88-22 88-92z" fill="#c9713a"/><path d="M104 0c0-60-38-80-76-80-42 0-50 20-88 20-50 0-112-30-148-30-54 0-82 42-82 90s28 90 82 90c36 0 98-30 148-30 38 0 46 20 88 20 38 0 76-20 76-80z" fill="#dd8a4b"/><circle r="38" cx="28" fill="#3f2a20"/><rect x="-176" y="-32" width="18" height="64" rx="5" fill="#4f3123"/>
<g stroke="#4a4038" strokeOpacity=".35"><path d="M150-17v34M190-17v34M228-17v34M264-17v34M298-17v34M330-17v34M360-17v34" stroke="#d9c6b4" strokeOpacity=".7" strokeWidth="2.5"/></g><g data-strings stroke="#fff6e6" strokeWidth="2.2" fill="none">{Array.from({ length: 6 }, (_, i) => <path key={i} />)}</g></g>
<g data-notes fill="#fff">{Array.from({ length: 3 }, (_, i) => <g key={i}><ellipse rx="9" ry="7" transform="rotate(-20)" /><path d="M6-2V-34l14 5v8l-10-4V0z" /></g>)}</g>
<rect x="28" y="412" width="804" height="8" rx="4" fill="#fff" fillOpacity=".55"/><rect data-bar x="28" y="412" width="0" height="8" rx="4" fill="#fff"/></svg>
    </div>
  </div>
)

const show = (element: HTMLElement, opacity: number, transform = '') =>
  Object.assign(element.style, { opacity, visibility: opacity > 0.005 ? 'visible' : 'hidden', transform })

/** Brings the window to where it is. None: it is not there. */
export function moveDesk(desk: HTMLElement, film: Film | null, now: number) {
  desk.hidden = film === null
  if (film === null) return
  const find = <T extends Element = HTMLElement>(name: string) => desk.querySelector<HTMLElement & T>(`[data-${name}]`)!
  const { work, guitar, t } = film
  const there = clamp(work + guitar)
  const place = `translateY(${(1 - there) * 110}px) scale(${0.9 + 0.1 * there})`
  show(find('film'), there, place)
  show(find('glow'), guitar * ease(t, 1.5, 1.9) * (1 - ease(t, 3.7, 4.1)) * (0.82 + 0.18 * Math.sin(t * 5)), place)
  show(find('guitar'), guitar / (work + guitar))
  if (work > 0.005) writeWork(find, t)
  if (guitar > 0.005) playGuitar(find, now)
}

type Find = <T extends Element = HTMLElement>(name: string) => HTMLElement & T

/** It gets three lines done. The fourth is what one types with the head on the keys. In the end it all goes. */
function writeWork(find: Find, t: number) {
  const all = TYPED.reduce((a, b) => a + b)
  let left = clamp((t - 2.5) / 2) * all
  const goes = 1 - ease(t, 9, 9.5)
  let caret = [120, 153]
  ;[...find('lines').children].forEach((line, i) => {
    const width = clamp(left, 0, TYPED[i])
    left -= width
    // In words, not evenly.
    const shown = Math.round(width / 36) * 36
    line.setAttribute('width', String(Math.min(shown, TYPED[i]!)))
    if (shown) caret = [128 + Math.min(shown, TYPED[i]!), 153 + i * 50]
  })
  const asleep = 'あ'.repeat(clamp(Math.floor((t - 5.2) * 18), 0, 19))
  const text = find('asleep')
  if (text.textContent !== asleep) text.textContent = asleep
  if (asleep) caret = [124 + asleep.length * 36, 314]
  for (const name of ['lines', 'asleep']) find(name).setAttribute('opacity', String(goes))
  find('caret').setAttribute('x', String(t > 9.4 ? 120 : caret[0]))
  find('caret').setAttribute('y', String(t > 9.4 ? 153 : caret[1]))
  find('caret').setAttribute('opacity', (t > 2.5 && t < 4.5) || t % 1 < 0.55 ? '1' : '0')
}

/** It goes on, whatever happens around it. */
function playGuitar(find: Find, now: number) {
  find('bar').setAttribute('width', String(804 * ((now / 40) % 1)))
  ;[...find('strings').children].forEach((string, i) => {
    const y = -11 + 4.4 * i
    const swing = Math.sin(now * 95 + i) * 4 * Math.exp(-((now * 1.9 + i * 0.04) % 1) * 4)
    string.setAttribute('d', `M-167 ${y}Q20 ${y + swing} 420 ${y * 0.9}`)
  })
  ;[...find('notes').children].forEach((note, i) => {
    const p = (now * 0.38 + i / 3) % 1
    note.setAttribute('opacity', String(Math.sin(p * Math.PI) * 0.9))
    note.setAttribute('transform', `translate(${150 + i * 52 + Math.sin(p * 6 + i) * 14} ${250 - p * 170}) scale(1.5)`)
  })
}
