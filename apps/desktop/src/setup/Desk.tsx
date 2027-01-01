import { type Ref } from 'react'
import { clamp, ease, easeOut } from './motion.ts'
import { CAPTIONS, SCALE } from './play.ts'

/** The little desktop of the introduction. It is drawn in its own measure, and then made as large as the window is. */
export const Desk = ({ ref }: { ref: Ref<HTMLDivElement> }) => (
  <div ref={ref} aria-hidden hidden className="absolute top-0 left-0 h-[1080px] w-[1920px] origin-top-left" style={{ scale: SCALE }}>
    <svg className="absolute inset-0" width="1920" height="1080" viewBox="0 0 1920 1080">
      <defs>
        <linearGradient id="sky" x2="0" y2="1">
          <stop stopColor="#d9d4f2" />
          <stop offset="1" stopColor="#f3f0fb" />
        </linearGradient>
        <linearGradient id="far" x2="1" y2="1">
          <stop stopColor="#cbc4ec" />
          <stop offset="1" stopColor="#e4dff6" />
        </linearGradient>
        <linearGradient id="near" x2="1" y2=".6">
          <stop stopColor="#b5abe0" />
          <stop offset="1" stopColor="#d5cef0" />
        </linearGradient>
      </defs>
      <rect width="1920" height="1080" fill="url(#sky)" />
      <path d="M0 640C330 470 620 560 930 690S1560 800 1920 560V1080H0z" fill="url(#far)" />
      <path d="M0 860C420 700 760 900 1120 870S1660 700 1920 790V1080H0z" fill="url(#near)" opacity=".8" />
    </svg>
    <div className="setup-dock">
<svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#fff"/><path d="M14 24a5 5 0 0 1 5-5h13l6 7h21a5 5 0 0 1 5 5v24a5 5 0 0 1-5 5H19a5 5 0 0 1-5-5z" fill="#69b9e6"/></svg><svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#3f97cc"/><g fill="none" stroke="#fff" strokeWidth="4"><circle cx="39" cy="39" r="22"/><ellipse cx="39" cy="39" rx="10" ry="22"/><path d="M17 39h44"/></g></svg><svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#86c8ea"/><rect x="15" y="23" width="48" height="33" rx="6" fill="#fff"/><path d="M17 27l22 17 22-17" fill="none" stroke="#3f97cc" strokeWidth="4"/></svg><svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#fff"/><rect width="78" height="22" fill="#e8705a"/><text x="39" y="60" textAnchor="middle" fontSize="36" fontWeight="600" fill="#1d1c1f">1</text></svg><svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#f7d774"/><rect x="16" y="14" width="46" height="50" rx="5" fill="#fff"/><path d="M24 28h30M24 39h30M24 50h18" stroke="#c9b37a" strokeWidth="4" strokeLinecap="round"/></svg><svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#f09db5"/><path d="M32 54V24l24-5v29" fill="none" stroke="#fff" strokeWidth="5"/><circle cx="26" cy="54" r="7" fill="#fff"/><circle cx="50" cy="49" r="7" fill="#fff"/></svg><svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#fff"/><g transform="translate(39 39)"><ellipse cy="-14" rx="8" ry="13" fill="#e8705a" fillOpacity=".85" transform="rotate(0)"/><ellipse cy="-14" rx="8" ry="13" fill="#f2a65a" fillOpacity=".85" transform="rotate(60)"/><ellipse cy="-14" rx="8" ry="13" fill="#f7d774" fillOpacity=".85" transform="rotate(120)"/><ellipse cy="-14" rx="8" ry="13" fill="#8cc084" fillOpacity=".85" transform="rotate(180)"/><ellipse cy="-14" rx="8" ry="13" fill="#69b9e6" fillOpacity=".85" transform="rotate(240)"/><ellipse cy="-14" rx="8" ry="13" fill="#b49bd6" fillOpacity=".85" transform="rotate(300)"/></g></svg><svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#8cc084"/><path d="M39 17c-14 0-25 9-25 20 0 7 4 13 11 16l-2 10 12-7h4c14 0 25-8 25-19S53 17 39 17z" fill="#fff"/></svg>
      <img src={`${import.meta.env.BASE_URL}anone.png`} alt="" />
      <em />
<svg viewBox="0 0 78 78"><rect width="78" height="78" fill="#e9eef1"/><path d="M24 26h30l-4 36H28z" fill="#fff" stroke="#a9b4bb" strokeWidth="3"/><path d="M21 25h36" stroke="#a9b4bb" strokeWidth="4" strokeLinecap="round"/></svg>
    </div>
    <div data-glow className="setup-film shadow-[0_0_0_6px_var(--color-own),0_0_56px_14px_rgb(134_200_234/0.95)]" />
    <div data-film className="setup-film overflow-hidden bg-paper shadow-[0_0_0_1px_rgb(20_40_60/0.1),0_34px_80px_rgb(16_44_66/0.24)]">
      <i className="left-5 bg-[#ff5f57]" />
      <i className="left-[45px] bg-[#dcdce0]" />
      <i className="left-[70px] bg-[#dcdce0]" />
<svg className="absolute top-[50px] left-0" width="912" height="480" preserveAspectRatio="xMidYMid slice" viewBox="0 0 860 450"><rect width="860" height="450" fill="#f6c27a"/><circle cx="640" cy="120" r="300" fill="#f9d193"/>
<g transform="translate(440 236) rotate(-24)"><rect x="96" y="-17" width="300" height="34" rx="5" fill="#6b4430"/><path d="M390-24h62q10 24 0 48h-62z" fill="#4f3123"/><g fill="#e9e3d8"><circle cx="404" cy="-31" r="6"/><circle cx="424" cy="-31" r="6"/><circle cx="444" cy="-31" r="6"/><circle cx="404" cy="31" r="6"/><circle cx="424" cy="31" r="6"/><circle cx="444" cy="31" r="6"/></g>
<path d="M116 0c0-70-44-92-88-92-44 0-52 20-88 20-50 0-112-30-148-30-62 0-94 48-94 102s32 102 94 102c36 0 98-30 148-30 36 0 44 20 88 20 44 0 88-22 88-92z" fill="#c9713a"/><path d="M104 0c0-60-38-80-76-80-42 0-50 20-88 20-50 0-112-30-148-30-54 0-82 42-82 90s28 90 82 90c36 0 98-30 148-30 38 0 46 20 88 20 38 0 76-20 76-80z" fill="#dd8a4b"/><circle r="38" cx="28" fill="#3f2a20"/><rect x="-176" y="-32" width="18" height="64" rx="5" fill="#4f3123"/>
<g stroke="#4a4038" strokeOpacity=".35"><path d="M150-17v34M190-17v34M228-17v34M264-17v34M298-17v34M330-17v34M360-17v34" stroke="#d9c6b4" strokeOpacity=".7" strokeWidth="2.5"/></g><g data-strings stroke="#fff6e6" strokeWidth="2.2" fill="none">{Array.from({ length: 6 }, (_, i) => <path key={i} />)}</g></g>
<g data-notes fill="#fff">{Array.from({ length: 3 }, (_, i) => <g key={i}><ellipse rx="9" ry="7" transform="rotate(-20)" /><path d="M6-2V-34l14 5v8l-10-4V0z" /></g>)}</g>
<rect x="28" y="412" width="804" height="8" rx="4" fill="#fff" fillOpacity=".55"/><rect data-bar x="28" y="412" width="0" height="8" rx="4" fill="#fff"/></svg>
    </div>
    {CAPTIONS.map(([from, , text]) => (
      <p key={from} data-caption className="absolute inset-x-0 top-[1108px] text-center text-[50px] leading-normal font-bold whitespace-nowrap">
        {text.split(/(?<=、)/).map((words) => (
          <span key={words} className="inline-block">
            {words}
          </span>
        ))}
      </p>
    ))}
  </div>
)

const show = (element: HTMLElement, opacity: number, transform: string) =>
  Object.assign(element.style, { opacity, visibility: opacity > 0 ? 'visible' : 'hidden', transform })

/** Brings the desktop to where it is at `t`, in seconds. None: nobody looks at it. */
export function moveDesk(desk: HTMLElement, t: number | null) {
  desk.hidden = t === null
  if (t === null) return
  const find = <T extends Element = HTMLElement>(name: string) => desk.querySelector<HTMLElement & T>(`[data-${name}]`)!
  Object.assign(desk.style, { opacity: easeOut(t, 0.05, 0.65), transform: `translateY(${(1 - easeOut(t, 0.05, 0.65)) * 43}px)` })

  // A window that someone watches something in, until it goes to the dock.
  const [comes, goes] = [easeOut(t, 0.2, 0.85), ease(t, 9.25, 9.85)]
  const size = 0.94 + 0.06 * comes
  const place = `translate(${-215 * goes}px, ${(1 - comes) * 260 + 205 * goes * goes}px) scale(${size * (1 - 0.93 * goes)}, ${size * (1 - 0.9 * goes ** 1.5)})`
  show(find('film'), comes * (1 - clamp(goes * 6 - 5)), place)
  show(find('glow'), ease(t, 6.6, 7) * (1 - ease(t, 8.8, 9.1)) * (0.82 + 0.18 * Math.sin(t * 5)), place)
  if (goes < 1) {
    find<SVGRectElement>('bar').setAttribute('width', String(804 * clamp((t + 1.1) / 22)))
    ;[...find('strings').children].forEach((string, i) => {
      const y = -11 + 4.4 * i
      const swing = Math.sin(t * 95 + i) * 4 * Math.exp(-((t * 1.9 + i * 0.04) % 1) * 4)
      string.setAttribute('d', `M-167 ${y}Q20 ${y + swing} 420 ${y * 0.9}`)
    })
    ;[...find('notes').children].forEach((note, i) => {
      const p = (t * 0.38 + i / 3) % 1
      note.setAttribute('opacity', String(Math.sin(p * Math.PI) * 0.9))
      note.setAttribute('transform', `translate(${150 + i * 52 + Math.sin(p * 6 + i) * 14} ${250 - p * 170}) scale(1.5)`)
    })
  }

  desk.querySelectorAll<HTMLElement>('[data-caption]').forEach((caption, i) => {
    const [from, to] = CAPTIONS[i]!
    caption.style.visibility = t < from || t > to + 0.3 ? 'hidden' : 'visible'
    ;[...caption.children].forEach((words, j) => {
      const [comes, goes] = [easeOut(t, from + j * 0.16, from + j * 0.16 + 0.6), ease(t, to, to + 0.28)]
      Object.assign((words as HTMLElement).style, { opacity: comes * (1 - goes), transform: `translateY(${(1 - comes) * 26 - goes * 10}px)` })
    })
  })
}
