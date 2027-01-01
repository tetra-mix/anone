import type { State } from '@anone/contracts'
import '@fontsource/fredoka/latin-600.css'
import '@fontsource/zen-maru-gothic/500.css'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useRef, useState } from 'react'
import { type Leaf, type Sheet, pagesOf, spreadsOf } from './book.ts'
import { type Diary, type DiaryLine, host, messageOf, useAction, useHost } from './host.ts'
import { Button, Field, Name, Problem, useEscape } from './ui.tsx'
import { StopWatching } from './WatchView.tsx'

const close = () => void host.close()

export function DiaryView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const { diary, error } = useDiary()
  useEscape(close)
  return <DiaryBook diary={diary} error={error} state={snapshot?.state ?? null} stop={<StopWatching />} />
}

/** What is in the diary, from now on. It is undefined until it has been read, and null when nobody lives here. */
function useDiary() {
  const [diary, setDiary] = useState<Diary | null>()
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    // Only the answer to the last question counts.
    let asked = 0
    const read = async () => {
      const mine = ++asked
      try {
        const next = await host.readDiary()
        if (mine !== asked) return
        setDiary(next)
        setError(null)
      } catch (e) {
        if (mine === asked) setError(messageOf(e))
      }
    }
    const listening = listen('diary', read)
    void listening.then(read)
    return () => {
      asked = -1
      void listening.then((stop) => stop())
    }
  }, [])
  return { diary, error }
}

interface DiaryBookProps {
  diary: Diary | null | undefined
  error?: string | null
  /** It is null without a network. Then there are no names, and all else is as it is. */
  state: State | null
  /** Which pages it is open at. Without that it is closed at first, and opens at the latest ones. */
  openAt?: number
  stop?: React.ReactNode
}

/** Between two places in the book. `from` is the older one. */
interface Turning {
  from: number
  to: number
  isBack: boolean
}

/** Where the book is while its cover is still closed. */
const COVER = -1

export function DiaryBook({ diary, error = null, state, openAt, stop }: DiaryBookProps) {
  // Null is the latest place, and stays so when more is written.
  const [at, setAt] = useState<number | null>(openAt ?? COVER)
  const [turning, setTurning] = useState<Turning | null>(null)
  const [chosenId, setChosenId] = useState<number | null>(null)
  const spreads = spreadsOf(pagesOf(diary?.lines ?? []))
  const last = spreads.length - 1
  const now = Math.min(at ?? last, last)
  const name = state?.me.mascotName ?? null

  const turn = (to: number) => {
    if (turning || to < 0 || to > last || to === now) return
    setChosenId(null)
    setAt(to === last ? null : to)
    if (matchMedia('(prefers-reduced-motion: reduce)').matches) return
    setTurning({ from: Math.min(now, to), to: Math.max(now, to), isBack: to < now })
  }
  const isRead = diary !== undefined
  useEffect(() => {
    if (isRead && now === COVER) turn(last)
  }, [isRead])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.target instanceof HTMLInputElement) return
      if (e.key === 'ArrowRight') turn(now + 1)
      if (e.key === 'ArrowLeft') turn(now - 1)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })

  const chosenSide = spreads[now]?.findIndex((page) => page?.sheets.some((sheet) => sheet.lines.some((line) => line.id === chosenId)))
  const chosen = diary?.lines.find((line) => line.id === chosenId)
  const draw = (place: number, side: 0 | 1) => {
    if (place === COVER) return side === 1 ? <Cover name={name} /> : null
    const choose = (id: number) => setChosenId(id === chosenId ? null : id)
    const number = place * 2 + side + 1
    return (
      <Page key={number} side={side} number={number} page={spreads[place]?.[side]} chosenId={chosenId} choose={choose}>
        {number === 1 && diary === null && 'まだ誰も住んでいません'}
        {number === 1 && diary?.lines.length === 0 && 'まだ何も書いていません'}
      </Page>
    )
  }
  const [left, right] = [turning?.from ?? now, turning?.to ?? now]
  return (
    <main
      className="flex h-full flex-col items-center justify-center gap-6 bg-gift/25"
      onKeyDown={(e) => {
        if (e.key !== 'Escape' || e.nativeEvent.isComposing || !chosen) return
        // It is for this, and not for the window.
        e.stopPropagation()
        setChosenId(null)
      }}
    >
      {error && <Problem text={error} />}
      <div className="flex items-center gap-1">
        <Turn label="前のページ" shape="M10 3 5 8l5 5" disabled={now <= 0} onClick={() => turn(now - 1)} />
        <div className="book">
          <div className="book-side">{draw(left, 0)}</div>
          <div className="book-side book-right">{draw(right, 1)}</div>
          {now === last && !turning && <div className="bookmark" aria-hidden />}
          {turning && (
            <div
              className={`book-leaf ${turning.isBack ? 'book-leaf-back' : ''} ${turning.from === COVER ? 'book-leaf-cover' : ''}`}
              onAnimationEnd={(e) => e.animationName === 'turn' && setTurning(null)}
            >
              <div className="book-face">{draw(turning.from, 1)}</div>
              <div className="book-face book-face-under">{draw(turning.to, 0)}</div>
            </div>
          )}
          {/* On the other page, so that what it is about can still be read. */}
          {diary && chosen && !turning && (
            <div className={`absolute bottom-5 w-[21.5rem] rounded-2xl bg-paper p-4 shadow-[0_2px_16px_#0003] ${chosenSide === 0 ? 'right-7' : 'left-7'}`}>
              <Chosen key={chosen.id} line={chosen} shares={diary.shares} state={state} />
            </div>
          )}
        </div>
        <Turn label="次のページ" shape="m6 3 5 5-5 5" disabled={now === last || now === COVER} onClick={() => turn(now + 1)} />
      </div>
      <div className="flex min-h-13 items-center gap-6">
        {diary && <Shares on={diary.shares} />}
        {stop}
      </div>
    </main>
  )
}

const Turn = ({ label, shape, ...props }: { label: string; shape: string; disabled: boolean; onClick: () => void }) => (
  <button type="button" aria-label={label} title={label} className="grid size-9 place-items-center rounded-full transition-colors enabled:hover:bg-ink/8 disabled:opacity-20" {...props}>
    <svg width="16" height="16" viewBox="0 0 16 16" aria-hidden fill="none" stroke="currentColor" strokeWidth="1.75" strokeLinecap="round" strokeLinejoin="round">
      <path d={shape} />
    </svg>
  </button>
)

const Cover = ({ name }: { name: string | null }) => (
  <div className="relative size-full overflow-hidden rounded-r-lg bg-own font-pop font-semibold">
    <svg viewBox="0 0 400 520" aria-hidden className="absolute inset-0">
      <circle cx="318" cy="92" r="128" className="fill-gift" />
      <path d="M0 520V372a148 148 0 0 1 148 148Z" className="fill-guest" />
      <circle cx="322" cy="434" r="26" className="fill-paper" />
    </svg>
    <p className="relative px-10 pt-44 leading-none break-words">
      {name && <span className="block text-4xl">{name}</span>}
      <span className="mt-2 block text-7xl">Diary</span>
    </p>
  </div>
)

interface PageProps {
  side: 0 | 1
  number: number
  page: Leaf | undefined
  chosenId: number | null
  choose: (id: number) => void
  children: React.ReactNode
}

function Page({ side, number, page, chosenId, choose, children }: PageProps) {
  return (
    <article className={`paper ${side === 0 ? '' : 'paper-right'}`}>
      <div className="paper-lines">
        {children}
        {page?.sheets.map((sheet) => (
          <SheetText key={`${sheet.day}-${sheet.lines[0]!.id}`} sheet={sheet} chosenId={chosenId} choose={choose} />
        ))}
      </div>
      {/* Nobody has written on it yet, so it has no number either. */}
      {page && (
        <p className={`absolute bottom-5 font-pop text-sm font-semibold ${side === 0 ? 'left-10' : 'right-10'}`}>{number}</p>
      )}
    </article>
  )
}

const SheetText = ({ sheet, chosenId, choose }: { sheet: Sheet; chosenId: number | null; choose: (id: number) => void }) => (
  <>
    {sheet.begins && <DayName day={sheet.day} />}
    <p className={`break-words ${sheet.goesOn ? '' : 'indent-[1em]'}`}>
      {sheet.lines.map((line) => (
        <Sentence key={line.id} line={line} chosen={line.id === chosenId} choose={() => choose(line.id)} />
      ))}
    </p>
  </>
)

const DAY_MS = 24 * 3_600_000
const TINTS = ['bg-gift', 'bg-guest', 'bg-own']

/** As tall as book.ts has it. Each day has a color, and the next one has another. */
function DayName({ day }: { day: number }) {
  const date = new Date(day)
  const year = date.getFullYear() === new Date().getFullYear() ? undefined : 'numeric'
  const tint = TINTS[Math.round(day / DAY_MS) % TINTS.length]
  return (
    <h2 className="h-[calc(var(--line)*4)] font-pop leading-none font-semibold" aria-label={date.toLocaleDateString('ja-JP', { dateStyle: 'full' })}>
      <span aria-hidden className="flex items-center gap-4">
        <span className={`grid size-24 place-items-center rounded-full text-5xl ${tint}`}>{date.getDate()}</span>
        <span>
          <span className="block text-2xl">{date.toLocaleDateString('en-US', { month: 'long', year })}</span>
          <span className="mt-1.5 block text-base">{date.toLocaleDateString('en-US', { weekday: 'long' })}</span>
        </span>
      </span>
    </h2>
  )
}

/** A button cannot go on in the next line, and a sentence has to. */
function Sentence({ line, chosen, choose }: { line: DiaryLine; chosen: boolean; choose: () => void }) {
  const look = chosen ? 'bg-own/40' : 'hover:bg-own/20'
  return (
    <span
      role="button"
      tabIndex={0}
      aria-pressed={chosen}
      className={`cursor-pointer rounded-md box-decoration-clone py-1 transition-colors ${look} ${line.share.state === 'blocked' ? 'text-ink/60 line-through' : ''}`}
      onClick={choose}
      onKeyDown={(e) => {
        if (e.key !== 'Enter' && e.key !== ' ') return
        e.preventDefault()
        choose()
      }}
    >
      {line.text}
    </span>
  )
}

function Shares({ on }: { on: boolean }) {
  const { busy, error, run } = useAction()
  return (
    <div className="text-center text-sm">
      <label className="inline-flex min-h-8 items-center gap-2">
        <input type="checkbox" className="size-4 accent-ink" checked={on} disabled={busy} onChange={(e) => run(() => host.setShares(e.target.checked))} />
        友達と、その子に話してもいい
      </label>
      <p className="text-xs">{on ? '新しいことは、10分待ってから話します。' : ''}文を押すと、直したり消したりできます。</p>
      <Problem text={error} />
    </div>
  )
}

function shareText({ share, told }: DiaryLine, shares: boolean, names: string) {
  if (share.state === 'blocked' || share.state === 'never') {
    if (told.length > 0) return `${names}にはもう話しました。これからは話しません`
    return share.state === 'blocked' ? '話さない' : '友達には話さない'
  }
  const before = told.length > 0 ? `話した・${names}に` : null
  if (!shares) return before ?? 'いまは話さない'
  if (share.state === 'held') {
    const wait = `まだ話さない（あと${Math.ceil(share.leftMs / 60_000)}分）`
    return before ? `${before}。直した後は、${wait}` : wait
  }
  return before ?? '話してもいい'
}

export function Chosen({ line, shares, state }: { line: DiaryLine; shares: boolean; state: State | null }) {
  const [open, setOpen] = useState<'correct' | 'forget' | null>(null)
  const { busy, error, run } = useAction()
  const peer = state?.friends.find((f) => f.mascotId === line.peer)?.mascotName
  const names = line.told.map((id) => state?.friends.find((f) => f.userId === id)?.mascotName ?? '友達').join('と')
  const isCrossed = line.share.state === 'blocked'
  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center gap-x-3 text-xs">
        {line.place && <PlaceIcon place={line.place} />}
        {peer && <Name guest>{peer}</Name>}
        <time dateTime={new Date(line.at).toISOString()}>{new Date(line.at).toLocaleTimeString('ja-JP', { hour: 'numeric', minute: '2-digit' })}</time>
        <span aria-live="polite" className="ml-auto font-semibold">
          {shareText(line, shares, names)}
        </span>
      </div>
      {open === null && (
        <div className="flex flex-wrap gap-2">
          {line.share.state !== 'never' && (
            <Button disabled={busy} onClick={() => run(() => host.crossOut(line.id, !isCrossed))}>
              {isCrossed ? '話してもいい' : '話さない'}
            </Button>
          )}
          <Button onClick={() => setOpen('correct')}>ちがうよ</Button>
          <Button onClick={() => setOpen('forget')}>消す…</Button>
        </div>
      )}
      <Problem text={error} />
      {open === 'correct' && <Correct line={line} done={() => setOpen(null)} />}
      {open === 'forget' && (
        <div className="space-y-2">
          <p className="text-sm">元に戻せません。ここから考えたことも消えます。</p>
          <div className="flex gap-2">
            <Button disabled={busy} onClick={() => run(() => host.forget(line.id))}>
              消す
            </Button>
            <Button onClick={() => setOpen(null)}>消さない</Button>
          </div>
        </div>
      )}
    </div>
  )
}

function Correct({ line, done }: { line: DiaryLine; done: () => void }) {
  const [fact, setFact] = useState(line.fact)
  const { busy, error, run } = useAction()
  const form = useRef<HTMLFormElement>(null)
  useEffect(() => form.current?.querySelector('input')?.focus({ preventScroll: true }), [])
  const next = fact.trim()
  return (
    <form
      ref={form}
      className="space-y-3"
      onKeyDown={(e) => {
        if (e.key !== 'Escape' || e.nativeEvent.isComposing) return
        // It is for this, and not for the window.
        e.stopPropagation()
        done()
      }}
      onSubmit={async (e) => {
        e.preventDefault()
        if (await run(() => host.correct(line.id, next))) done()
      }}
    >
      <Field label="ほんとうは" hint="ここから考えたことは消えます" maxLength={60} value={fact} onChange={(e) => setFact(e.target.value)} />
      <Problem text={error} />
      <div className="flex gap-2">
        <Button type="submit" primary disabled={busy || !next || next === line.fact}>
          直す
        </Button>
        <Button onClick={done}>やめる</Button>
      </div>
    </form>
  )
}

type Place = NonNullable<DiaryLine['place']>

const PLACE_NAMES: Record<Place, string> = { home: '家で', away: 'おでかけ先で', window: '窓を見て' }

const PLACE_SHAPES: Record<Place, React.ReactNode> = {
  home: <path d="M8 1.5 1 8h2v6h4v-4h2v4h4V8h2Z" />,
  away: <path d="M8 1a5 5 0 0 0-5 5c0 3.6 5 9 5 9s5-5.4 5-9a5 5 0 0 0-5-5Zm0 3.2a1.8 1.8 0 1 1 0 3.6 1.8 1.8 0 0 1 0-3.6Z" fillRule="evenodd" />,
  window: <path d="M1.5 2.5h13v11h-13Zm1.5 3.5v6h10V6Z" fillRule="evenodd" />,
}

const PlaceIcon = ({ place }: { place: Place }) => (
  <span className="flex items-center gap-1">
    <svg width="14" height="14" viewBox="0 0 16 16" aria-hidden className="fill-ink">
      {PLACE_SHAPES[place]}
    </svg>
    {PLACE_NAMES[place]}
  </span>
)
