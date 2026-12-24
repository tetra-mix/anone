import type { Pin } from '@anone/contracts'
import { type ComponentProps, useEffect, useState } from 'react'

export function Button({ primary, className = '', ...props }: ComponentProps<'button'> & { primary?: boolean }) {
  const look = primary ? 'bg-leaf text-on-leaf border-transparent' : 'bg-card text-ink border-line hover:border-soft'
  return (
    <button
      type="button"
      className={`min-h-11 rounded-xl border px-4 text-sm font-medium transition-colors disabled:opacity-50 ${look} ${className}`}
      {...props}
    />
  )
}

export function Field({ label, hint, ...props }: ComponentProps<'input'> & { label: string; hint?: string }) {
  return (
    <label className="block">
      <span className="text-sm font-medium">{label}</span>
      <input
        className="mt-1 block min-h-11 w-full rounded-xl border border-line bg-card px-3 placeholder:text-soft/70"
        {...props}
      />
      {hint && <span className="mt-1 block text-xs text-soft">{hint}</span>}
    </label>
  )
}

export const Problem = ({ text }: { text: string | null }) =>
  text && (
    <p role="alert" className="rounded-xl border border-line bg-card px-3 py-2 text-sm">
      {text}
    </p>
  )

export const PIN_NAMES: Record<Pin, string> = {
  'paper-plane': '紙飛行機',
  star: '星',
  leaf: '葉っぱ',
  coffee: 'コーヒー',
}

const PIN_SHAPES: Record<Pin, React.ReactNode> = {
  'paper-plane': <path d="M4 12 20 5l-5 14-3.5-5.5L4 12Zm7.5 1.5L20 5" fill="#fff" stroke="#3f6fa8" />,
  star: <path d="m12 4 2.4 5 5.6.7-4.1 3.8 1.1 5.5-5-2.8L7 19l1.1-5.5L4 9.7 9.6 9 12 4Z" fill="#f6c945" stroke="#a97908" />,
  leaf: <path d="M5 19C4 10 10 5 20 4c0 10-5 16-13 14m-2 1 9-9" fill="#8fce8a" stroke="#2f6b3a" />,
  coffee: <path d="M5 8h11v6a4 4 0 0 1-4 4H9a4 4 0 0 1-4-4V8Zm11 2h1.5a2 2 0 0 1 0 5H16" fill="#c98d5f" stroke="#6b4021" />,
}

export const PinIcon = ({ pin, size = 28 }: { pin: Pin; size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 24 24" strokeWidth="1.5" strokeLinejoin="round" role="img" aria-label={PIN_NAMES[pin]}>
    {PIN_SHAPES[pin]}
  </svg>
)

/** The time that is left, in words. */
export function useLeft(until: number | null): string {
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    if (until === null) return
    setNow(Date.now())
    const timer = setInterval(() => setNow(Date.now()), 10_000)
    return () => clearInterval(timer)
  }, [until])
  if (until === null) return ''
  const minutes = Math.ceil((until - now) / 60_000)
  if (minutes <= 0) return 'もうすぐ'
  return minutes < 60 ? `あと${minutes}分` : `あと${Math.floor(minutes / 60)}時間`
}

export function useEscape(action: () => void) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.isComposing) action()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [action])
}
