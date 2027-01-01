import type { State } from '@anone/contracts'
import '@fontsource/klee-one/400.css'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useRef, useState } from 'react'
import { type Leaf, type Sheet, pagesOf, spreadsOf } from './book.ts'
import { type Diary, type DiaryLine, host, messageOf, useAction, useHost } from './host.ts'
import { Button, Field, Name, Problem, useEscape } from './ui.tsx'

const close = () => void host.close()

export function DiaryView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const { diary, error } = useDiary()
  useEscape(close)
  return <DiaryBook diary={diary} error={error} state={snapshot?.state ?? null} />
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
}

/** Between two places in the book. `from` is the one that is further on the right, which is the older one. */
interface Turning {
  from: number
  to: number
  isBack: boolean
}

/** Where the book is while its cover is still closed. */
const COVER = -1

/** It is read as books are in Japan: from the top to the bottom, and from the right to the left. */
export function DiaryBook({ diary, error = null, state, openAt }: DiaryBookProps) {
  // Null is the latest place, and stays so when more is written.
  const [at, setAt] = useState<number | null>(openAt ?? COVER)
  const [turning, setTurning] = useState<Turning | null>(null)
  const [chosenId, setChosenId] = useState<number | null>(null)
  const spreads = spreadsOf(pagesOf(diary?.lines ?? []))
  const last = spreads.length - 1
  const now = Math.min(at ?? last, last)
  const title = state ? `${state.me.mascotName}の日記` : '日記'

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
      if (e.key === 'ArrowLeft') turn(now + 1)
      if (e.key === 'ArrowRight') turn(now - 1)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  })

  const chosenSide = spreads[now]?.findIndex((page) => page?.sheets.some((sheet) => sheet.lines.some((line) => line.id === chosenId)))
  const chosen = diary?.lines.find((line) => line.id === chosenId)
  const draw = (place: number, side: 0 | 1) => {
    if (place === COVER) return side === 1 ? <Cover title={title} /> : null
    const choose = (id: number) => setChosenId(id === chosenId ? null : id)
    const number = place * 2 + side + 1
    return (
      <Page key={number} side={side} number={number} title={title} page={spreads[place]?.[side]} chosenId={chosenId} choose={choose}>
        {number === 1 && diary === null && 'まだ誰も住んでいません'}
        {number === 1 && diary?.lines.length === 0 && 'まだ何も書いていません'}
      </Page>
    )
  }
  const [right, left] = [turning?.from ?? now, turning?.to ?? now]
  return (
    <main
      className="flex h-full flex-col items-center justify-center gap-4 bg-panel"
      onKeyDown={(e) => {
        if (e.key !== 'Escape' || e.nativeEvent.isComposing || !chosen) return
        // It is for this, and not for the window.
        e.stopPropagation()
        setChosenId(null)
      }}
    >
      {error && <Problem text={error} />}
      <div className="flex items-center gap-1">
        <Turn label="次のページ" shape="M10 3 5 8l5 5" disabled={now === last || now === COVER} onClick={() => turn(now + 1)} />
        <div className="book">
          <div className="book-side book-left">{draw(left, 1)}</div>
          <div className="book-side book-right">{draw(right, 0)}</div>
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
            <div className={`absolute bottom-5 w-[21.5rem] rounded-xl bg-paper p-4 shadow-[0_2px_16px_#0003] ${chosenSide === 0 ? 'left-7' : 'right-7'}`}>
              <Chosen key={chosen.id} line={chosen} shares={diary.shares} state={state} />
            </div>
          )}
        </div>
        <Turn label="前のページ" shape="m6 3 5 5-5 5" disabled={now <= 0} onClick={() => turn(now - 1)} />
      </div>
      <div className="min-h-13">{diary && <Shares on={diary.shares} />}</div>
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

const Cover = ({ title }: { title: string }) => (
  <div className="grid size-full justify-center bg-own pt-20">
    <p className="h-fit bg-paper px-3 py-6 font-pencil text-2xl tracking-widest [font-feature-settings:'vert'] [writing-mode:vertical-rl]">{title}</p>
  </div>
)

interface PageProps {
  side: 0 | 1
  number: number
  title: string
  page: Leaf | undefined
  chosenId: number | null
  choose: (id: number) => void
  children: React.ReactNode
}

function Page({ side, number, title, page, chosenId, choose, children }: PageProps) {
  return (
    <article className={`paper ${side === 0 ? 'paper-right' : 'paper-left'}`}>
      <div className="paper-lines">
        {children}
        {page?.sheets.map((sheet) => (
          <SheetText key={`${sheet.day}-${sheet.lines[0]!.id}`} sheet={sheet} chosenId={chosenId} choose={choose} />
        ))}
      </div>
      {/* Nobody has written on it yet, so it has no number either. */}
      {page && (
        <p className={`absolute bottom-4 flex gap-3 text-[10px] ${side === 0 ? 'right-9' : 'left-9 flex-row-reverse'}`}>
          {side === 0 && <span>{title}</span>}
          <span>{number}</span>
        </p>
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

const DIGITS = '〇一二三四五六七八九'

/** As books in Japan write it, up to 99. */
function kanji(n: number) {
  const [tens, ones] = [Math.floor(n / 10), n % 10]
  return `${tens > 1 ? DIGITS[tens] : ''}${tens > 0 ? '十' : ''}${ones > 0 ? DIGITS[ones] : ''}`
}

function DayName({ day }: { day: number }) {
  const date = new Date(day)
  const year = date.getFullYear()
  const inYear = year === new Date().getFullYear() ? '' : `${[...String(year)].map((digit) => DIGITS[Number(digit)]).join('')}年`
  return (
    <h2 className="h-full w-(--heading)">
      <time dateTime={date.toLocaleDateString('sv-SE')}>
        <span className="text-2xl">
          {inYear}
          {kanji(date.getMonth() + 1)}月{kanji(date.getDate())}日
        </span>
        <span className="mt-4 text-sm">{date.toLocaleDateString('ja-JP', { weekday: 'long' })}</span>
      </time>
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
      className={`cursor-pointer rounded-sm box-decoration-clone px-1 transition-colors ${look} ${line.share.state === 'blocked' ? 'text-ink/60 line-through' : ''}`}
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
