import { useEffect, useState } from 'react'
import { type Update, host, useAction, useHost } from './host.ts'
import { Button, Card, Link, Problem, Row, Rows, Tabs, useEscape } from './ui.tsx'

/** `part`: how much of the newer version is here, from 0 to 1. */
export const Getting = ({ part }: { part: number }) => (
  <div role="progressbar" aria-label="新しいバージョンを受け取っています" aria-valuenow={Math.floor(part * 100)} className="h-2.5 overflow-hidden rounded-full bg-line">
    <div className="h-full rounded-full bg-ink transition-[width]" style={{ width: `${part * 100}%` }} />
  </div>
)

/** `next`: the newer version. */
export const canChangeTo = (next: string) => `新しいバージョン(v${next})に更新できます`

/** What is new in it, in the browser. */
export function ReleaseNotes() {
  const { busy, error, run } = useAction()
  return (
    <>
      <Link className="block" disabled={busy} onClick={() => run(host.openReleaseNotes)}>
        リリースノートを開く
      </Link>
      <Problem text={error} />
    </>
  )
}

/** What the person can press to change to the newer version, and how far that is. */
function Change({ update }: { update: Update }) {
  const { busy, error, run } = useAction()
  return (
    <>
      {update.getting === null ? (
        <Button primary disabled={busy} onClick={() => run(host.installUpdate)}>
          更新して開き直す
        </Button>
      ) : (
        <Getting part={update.getting} />
      )}
      <Problem text={error} />
    </>
  )
}

export const useUpdate = () => useHost<Update>('update', host.updateState)

/** Only there when there is a newer version. */
export function Newer({ update }: { update: Update | null }) {
  if (!update?.next) return null
  return (
    <Card>
      <div>
        <p className="text-lg font-bold">{canChangeTo(update.next)}</p>
        <ReleaseNotes />
      </div>
      <Change update={update} />
    </Card>
  )
}

/** The server speaks a language that this version does not know. */
export function Outdated({ update }: { update: Update | null }) {
  const { busy, run } = useAction()
  const mayLook = Boolean(update?.possible && !update.next)
  useEffect(() => {
    if (mayLook) void run(host.lookForUpdate)
  }, [mayLook])
  if (update?.next) return <Newer update={update} />
  return <p className="text-center text-sub">{busy ? '新しいバージョンを探しています…' : 'リリースページから、新しいバージョンを入れてください。'}</p>
}

export function About({ update, licenses }: { update: Update | null; licenses: () => void }) {
  const [isNewest, setNewest] = useState(false)
  const { busy, error, run } = useAction()
  const privacy = useAction()
  return (
    <>
      <Newer update={update} />
      <Rows>
        {update && (
          <div className="space-y-3">
            <Row title={`anone ${update.version}`} hint={isNewest && !update.next ? '最新のバージョンです' : undefined}>
              {update.possible && !update.next && (
                <Button disabled={busy} onClick={async () => setNewest(await run(host.lookForUpdate))}>
                  更新を確認
                </Button>
              )}
            </Row>
            <Problem text={error} />
          </div>
        )}
        <div className="flex flex-wrap gap-x-6">
          <Link onClick={() => privacy.run(host.openPrivacy)}>プライバシー</Link>
          <Link onClick={licenses}>ライセンス</Link>
          <Problem text={privacy.error} />
        </div>
      </Rows>
    </>
  )
}

/** The server forgets the person. Whoever has no friends has nothing there. */
export function LeaveServer({ name }: { name: string }) {
  const [leaves, setLeaves] = useState(false)
  const { busy, error, run } = useAction()
  return (
    <div className="space-y-3">
      <p className="px-1 text-sm text-sub">友達と行き来するために、あなたと{name}の名前、{name}の見た目、友達などを、サーバーに保存しています。</p>
      {leaves ? (
        <Rows>
          <div className="space-y-3">
            <Row
              title="登録を消しますか？"
              hint={`サーバーのデータと、すべての友達と、友達についての日記が消えます。元に戻せません。友達からは、あなたと${name}が見えなくなります。${name}と、ほかの日記は、このPCに残ります。`}
            />
            <div className="flex gap-2">
              <Button disabled={busy} onClick={() => run(host.leaveServer)}>
                登録を消す
              </Button>
              <Button disabled={busy} onClick={() => setLeaves(false)}>
                消さない
              </Button>
            </div>
            <Problem text={error} />
          </div>
        </Rows>
      ) : (
        <Link className="px-1" onClick={() => setLeaves(true)}>
          登録を消す…
        </Link>
      )}
    </div>
  )
}

type Of = 'anone' | 'software' | 'models' | 'zen-maru-gothic'
const TEXTS: { id: Of; name: string }[] = [
  { id: 'anone', name: 'anone' },
  { id: 'software', name: 'ソフトウェア' },
  { id: 'models', name: 'モデル' },
  { id: 'zen-maru-gothic', name: '文字' },
]

/** They come with the app, in public/licenses. */
export function Licenses({ close }: { close: () => void }) {
  const [of, setOf] = useState<Of>('anone')
  const [text, setText] = useState<string | null>(null)
  useEffect(() => {
    let live = true
    setText(null)
    const read = async () => {
      const answer = await fetch(`/licenses/${of}.txt`)
      if (!answer.ok) throw new Error(String(answer.status))
      return answer.text()
    }
    void read().then(
      (read) => live && setText(read),
      () => live && setText('読めませんでした'),
    )
    return () => void (live = false)
  }, [of])
  useEscape(close)
  return (
    <section aria-label="ライセンス" className="absolute inset-0 z-5 flex flex-col bg-paper pt-11.5">
      <header className="flex items-center justify-between gap-4 px-8 pb-4">
        <Tabs name="ライセンス" all={TEXTS} now={of} choose={setOf} />
        <Button onClick={close}>もどる</Button>
      </header>
      {/* Its parts are only drawn when they are near: it has twenty thousand lines. */}
      <div key={of} tabIndex={0} lang="en" className="grow overflow-y-auto px-8 pb-8 text-xs leading-relaxed text-sub select-text">
        {text?.split(/\n-{80}\n/).map((part, i) => (
          <p key={i} className="border-line py-4 break-words whitespace-pre-wrap [contain-intrinsic-size:auto_600px] [content-visibility:auto] not-first:border-t">
            {part.trim()}
          </p>
        ))}
      </div>
    </section>
  )
}
