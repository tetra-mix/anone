import type { Pin } from '@anone/contracts'
import { type ComponentProps, useEffect } from 'react'

export const Page = ({ title, aside, children }: { title?: string; aside?: string | false; children: React.ReactNode }) => (
  <main className="h-full overflow-y-auto bg-paper">
    {title && (
      <header className="flex items-baseline justify-between gap-4 border-b border-ink/12 px-8 py-6">
        <h1 className="truncate text-2xl font-semibold">{title}</h1>
        {aside && <span className="shrink-0 text-sm">{aside}</span>}
      </header>
    )}
    <div className="mx-auto max-w-xl space-y-8 p-8">{children}</div>
  </main>
)

/** What a page ends in, always in sight. */
export const Footer = ({ children }: { children: React.ReactNode }) => (
  <div className="sticky bottom-0 -mx-8 -mb-8 flex flex-wrap gap-2 border-t border-ink/12 bg-paper px-8 py-4">{children}</div>
)

export function Button({ primary, className = '', ...props }: ComponentProps<'button'> & { primary?: boolean }) {
  const look = primary ? 'bg-ink text-paper hover:bg-ink/85' : 'bg-ink/8 hover:bg-ink/15'
  return (
    <button
      type="button"
      className={`min-h-10 rounded-lg px-4 text-sm font-medium whitespace-nowrap transition-colors disabled:opacity-50 ${look} ${className}`}
      {...props}
    />
  )
}

export function Field({ label, hint, ...props }: ComponentProps<'input'> & { label: string; hint?: string }) {
  return (
    <label className="block">
      <span className="text-sm">{label}</span>
      <input
        className="mt-1 block min-h-11 w-full rounded-t-lg border-b border-ink bg-ink/6 px-3"
        {...props}
      />
      {hint && <span className="mt-1 block text-xs">{hint}</span>}
    </label>
  )
}

export const Problem = ({ text }: { text: string | null }) =>
  text && (
    <p role="alert" className="rounded-lg bg-gift px-3 py-2 text-sm font-medium">
      {text}
    </p>
  )

/** What everyone is to know before a friend's mascot can come. */
export const Guests = () => (
  <ul className="list-disc space-y-1 pl-5 text-sm">
    <li>友達の子は、突然遊びに来ます</li>
    <li>ここで見聞きしたことを、家で話す子もいます</li>
    <li>PCどうしを直接つなぐので、友達にIPアドレスが伝わることがあります</li>
  </ul>
)

export const PIN_NAMES: Record<Pin, string> = {
  'paper-plane': '紙飛行機',
  star: '星',
  leaf: '葉っぱ',
  coffee: 'コーヒー',
}

/** The same shapes as in crates/stage. They are filled, and lines are in the color of what is around them. */
const PIN_SHAPES: Record<Pin, React.ReactNode> = {
  'paper-plane': (
    <>
      <path d="M4 12 20 5l-5 14-3.5-5.5L4 12Z" stroke="none" />
      <path d="M11.5 13.5 20 5" />
    </>
  ),
  star: <path d="m12 4 2.4 5 5.6.7-4.1 3.8 1.1 5.5-5-2.8L7 19l1.1-5.5L4 9.7 9.6 9 12 4Z" stroke="none" />,
  leaf: (
    <>
      <path d="M5 19C4 10 10 5 20 4c0 10-5 16-15 15Z" stroke="none" />
      <path d="m4 20 10-10" />
    </>
  ),
  coffee: (
    <>
      <path d="M14 9h3.5a2.8 2.8 0 0 1 0 5.6H14V13h3a1.2 1.2 0 0 0 0-2.4h-3Z" stroke="none" />
      <path d="M5 7.5h10.5V14a4 4 0 0 1-4 4H9a4 4 0 0 1-4-4Z" stroke="none" />
    </>
  ),
}

export const PinIcon = ({ pin, size = 28 }: { pin: Pin; size?: number }) => (
  <svg width={size} height={size} viewBox="-2 -2 28 28" strokeWidth="1.5" strokeLinejoin="round" role="img" aria-label={PIN_NAMES[pin]}>
    <circle cx="12" cy="12" r="14" className="fill-gift" />
    <g className="fill-ink stroke-gift">{PIN_SHAPES[pin]}</g>
  </svg>
)

/** The name of a mascot, as it is below the mascot on the desktop. */
export const Name = ({ guest, children }: { guest?: boolean; children: React.ReactNode }) => (
  <span className="whitespace-nowrap">
    <span className={`mr-1.5 inline-block size-2.5 rounded-full ${guest ? 'bg-guest' : 'bg-own'}`} />
    {children}
  </span>
)

export function useEscape(action: () => void) {
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.isComposing) action()
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [action])
}

/** Where what is said goes to. To be read before anything is said. */
export const whoAnswers = (company: string) => `話した内容と名前は、返事を作るために${company}に送られます`

/** Whom the mascot tells what is said to it. To be read before anything is said. */
export const whoHears = ({ loose, mascotName }: { loose: boolean; mascotName: string }) =>
  loose ? `${mascotName}は口が軽いです。「ないしょ」は守ります` : `${mascotName}は、聞いたことを誰にも話しません`
