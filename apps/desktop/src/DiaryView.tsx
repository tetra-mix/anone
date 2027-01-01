import type { State } from '@anone/contracts'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useRef, useState } from 'react'
import { Switch } from './HomeView.tsx'
import { type Diary, type DiaryLine, host, messageOf, useAction, useHost } from './host.ts'
import { StopWatching } from './WatchView.tsx'
import { Button, Field, Name, Page, Problem, useEscape } from './ui.tsx'

const PAGE = 100

const close = () => void host.close()

export function DiaryView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const [most, setMost] = useState(PAGE)
  const { diary, error } = useDiary(most)
  useEscape(close)
  return <DiaryPage diary={diary} error={error} state={snapshot?.state ?? null} readOn={() => setMost(most + PAGE)} stop={<StopWatching />} />
}

/** What is in the diary, from now on. It is undefined until it has been read, and null when nobody lives here. */
function useDiary(most: number) {
  const [diary, setDiary] = useState<Diary | null>()
  const [error, setError] = useState<string | null>(null)
  useEffect(() => {
    // Only the answer to the last question counts.
    let asked = 0
    const read = async () => {
      const mine = ++asked
      try {
        const next = await host.readDiary(most)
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
  }, [most])
  return { diary, error }
}

interface DiaryPageProps {
  diary: Diary | null | undefined
  error?: string | null
  /** It is null without a network. Then there are no names, and all else is as it is. */
  state: State | null
  readOn?: () => void
  stop?: React.ReactNode
}

export function DiaryPage({ diary, error = null, state, readOn, stop }: DiaryPageProps) {
  const title = state ? `${state.me.mascotName}の日記` : '日記'
  return (
    <Page title={title}>
      <Problem text={error} />
      {diary === null && <p>まだ誰も住んでいません</p>}
      {diary && (
        <>
          <Switch
            label="友達に話してもいい"
            hint="日記のことを、友達と、その子に話します。新しいことは、10分たつまで話しません。"
            on={diary.shares}
            change={host.setShares}
          />
          {stop}
          {diary.lines.length === 0 && <p>まだ何も書いていません</p>}
          {days(diary.lines).map(({ day, lines }) => (
            <section key={day}>
              <h2 className="text-sm font-semibold">{dayName(day)}</h2>
              <ul className="divide-y divide-ink/12">
                {lines.map((line) => (
                  <Entry key={line.id} line={line} shares={diary.shares} state={state} />
                ))}
              </ul>
            </section>
          ))}
          {diary.more && <Button onClick={readOn}>もっと前を読む</Button>}
        </>
      )}
    </Page>
  )
}

/** They come with the latest first, and stay so. */
function days(lines: DiaryLine[]) {
  const all: { day: number; lines: DiaryLine[] }[] = []
  for (const line of lines) {
    const day = new Date(line.at).setHours(0, 0, 0, 0)
    const last = all.at(-1)
    if (last?.day === day) last.lines.push(line)
    else all.push({ day, lines: [line] })
  }
  return all
}

function dayName(day: number) {
  const now = new Date()
  const ago = (days: number) => new Date(now.getFullYear(), now.getMonth(), now.getDate() - days).getTime()
  if (day === ago(0)) return '今日'
  if (day === ago(1)) return '昨日'
  const date = new Date(day)
  const year = date.getFullYear() === now.getFullYear() ? undefined : 'numeric'
  return date.toLocaleDateString('ja-JP', { year, month: 'long', day: 'numeric', weekday: 'short' })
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

export function Entry({ line, shares, state }: { line: DiaryLine; shares: boolean; state: State | null }) {
  const [open, setOpen] = useState<'correct' | 'forget' | null>(null)
  const { busy, error, run } = useAction()
  const peer = state?.friends.find((f) => f.mascotId === line.peer)?.mascotName
  const names = line.told.map((id) => state?.friends.find((f) => f.userId === id)?.mascotName ?? '友達').join('と')
  const isCrossed = line.share.state === 'blocked'
  const link = 'min-h-8 underline disabled:opacity-50'
  return (
    <li className="space-y-1.5 py-4">
      <div className="flex items-center gap-3 text-xs">
        {line.place && <PlaceIcon place={line.place} />}
        {peer && <Name guest>{peer}</Name>}
        <time dateTime={new Date(line.at).toISOString()}>{new Date(line.at).toLocaleTimeString('ja-JP', { hour: 'numeric', minute: '2-digit' })}</time>
      </div>
      <p className="break-words">{line.text}</p>
      <p aria-live="polite" className={`text-xs ${isCrossed ? 'font-semibold' : ''}`}>
        {shareText(line, shares, names)}
      </p>
      {open === null && (
        <div className="flex flex-wrap gap-x-4 text-xs">
          {line.share.state !== 'never' && (
            <button type="button" className={link} disabled={busy} onClick={() => run(() => host.crossOut(line.id, !isCrossed))}>
              {isCrossed ? '話してもいいことにする' : '話さない'}
            </button>
          )}
          <button type="button" className={link} onClick={() => setOpen('correct')}>
            ちがうよ
          </button>
          <button type="button" className={link} onClick={() => setOpen('forget')}>
            消す…
          </button>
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
    </li>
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
