import { type ComponentProps, useEffect } from 'react'

/** The look of all windows is that of the first day: white, one big line in the middle, and round things to press. */
export const Page = ({ title, aside, children }: { title?: string; aside?: string | false; children: React.ReactNode }) => (
  <main className="h-full overflow-y-auto bg-paper">
    <div className="mx-auto max-w-xl space-y-8 px-8 pt-10 pb-8">
      {title && <Heading title={title}>{aside}</Heading>}
      {children}
    </div>
  </main>
)

export const Heading = ({ title, children }: { title: string; children?: React.ReactNode }) => (
  <header className="space-y-2 text-center text-balance">
    <h1 className="text-[30px] leading-snug font-bold tracking-[-0.01em] break-words">{title}</h1>
    {children && <p className="text-sub">{children}</p>}
  </header>
)

export function Button({ primary, big, className = '', ...props }: ComponentProps<'button'> & { primary?: boolean; big?: boolean }) {
  const look = primary ? 'bg-ink text-paper hover:bg-ink/85' : 'bg-quiet hover:bg-line in-data-panel:bg-paper in-data-panel:hover:bg-line'
  const size = big ? 'min-h-[54px] min-w-44 px-7 text-[17px]' : 'min-h-11 px-5 text-[15px]'
  return (
    <button
      type="button"
      className={`rounded-full font-semibold whitespace-nowrap transition duration-200 active:scale-96 disabled:pointer-events-none disabled:opacity-45 motion-reduce:transition-none ${look} ${size} ${className}`}
      {...props}
    />
  )
}

/** For what is rarely needed. */
export const Link = ({ className = '', ...props }: ComponentProps<'button'>) => (
  <button type="button" className={`min-h-8 text-[13px] text-sub underline underline-offset-3 hover:text-ink disabled:opacity-45 ${className}`} {...props} />
)

export function Field({ label, hint, ...props }: ComponentProps<'input'> & { label: string; hint?: string }) {
  return (
    <label className="block">
      <span className="text-sm font-semibold">{label}</span>
      <input className="mt-2 block min-h-12 w-full rounded-2xl bg-field px-4 font-medium in-data-panel:bg-paper placeholder:text-sub" {...props} />
      {hint && <span className="mt-1.5 block text-[13px] text-sub">{hint}</span>}
    </label>
  )
}

export const Card = ({ children }: { children: React.ReactNode }) => <div data-panel className="space-y-4 rounded-[20px] bg-panel p-5">{children}</div>

/** Things that belong together, one below the other. */
export const Rows = ({ children }: { children: React.ReactNode }) => (
  <div data-panel className="divide-y divide-line rounded-[20px] bg-panel px-5 *:py-4">{children}</div>
)

/** A name and what it means, and at the right what can be done about it. */
export const Row = ({ title, hint, children }: { title: React.ReactNode; hint?: React.ReactNode; children?: React.ReactNode }) => (
  <div className="flex items-center justify-between gap-4">
    <div className="min-w-0">
      <p className="font-semibold break-words">{title}</p>
      {hint && <p className="mt-0.5 text-[13px] text-sub">{hint}</p>}
    </div>
    {children && <div className="flex shrink-0 gap-2">{children}</div>}
  </div>
)

export const Toggle = ({ on, ...props }: Omit<ComponentProps<'button'>, 'children'> & { on: boolean }) => (
  <button type="button" role="switch" aria-checked={on} className="group rounded-full py-1.5 disabled:opacity-45" {...props}>
    <span className="block h-[30px] w-[52px] rounded-full bg-[#8d8c94] p-[3px] transition-colors group-aria-checked:bg-ink motion-reduce:transition-none">
      <span className="block size-6 rounded-full bg-paper transition-transform group-aria-checked:translate-x-[22px] motion-reduce:transition-none" />
    </span>
  </button>
)

/** There is something new behind it. */
export const Dot = () => (
  <span role="img" aria-label="新しいものがあります" className="ml-1.5 inline-block size-2 rounded-full bg-cross align-middle" />
)

export const Tabs = <T extends string>({ name, all, now, choose }: { name: string; all: { id: T; name: string; isNew?: boolean }[]; now: T; choose: (id: T) => void }) => (
  <div role="tablist" aria-label={name} className="flex flex-wrap justify-center gap-1">
    {all.map((tab) => (
      <button
        key={tab.id}
        type="button"
        role="tab"
        aria-selected={tab.id === now}
        className="min-h-10 rounded-[14px] px-3.5 text-[15px] font-semibold transition-colors hover:bg-field aria-selected:bg-ink aria-selected:text-paper motion-reduce:transition-none"
        onClick={() => choose(tab.id)}
      >
        {tab.name}
        {tab.isNew && <Dot />}
      </button>
    ))}
  </div>
)

export const Problem = ({ text }: { text: string | null }) =>
  text && (
    <p role="alert" className="rounded-2xl bg-gift px-4 py-3 text-sm font-semibold">
      {text}
    </p>
  )

/** What everyone is to know before a friend's mascot can come. */
export const Guests = () => (
  <ul className="list-disc space-y-1.5 pl-5 text-sm text-sub">
    <li>友達の子は、突然遊びに来ます</li>
    <li>ここで見聞きしたことを、家で話す子もいます</li>
    <li>あなたの子も、日記のことを友達とその子に話します。話してほしくないことは、日記で「友達に話さない」を選べます</li>
    <li>友達にIPアドレスは見せません。「友達」で、PCどうしを直接つなぐように変えると、伝わることがあります</li>
  </ul>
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
