import { useEffect, useState } from 'react'
import { Switch, SwitchRow } from './HomeView.tsx'
import { type Watching, host, useAction, useHost } from './host.ts'
import { Button, Card, Problem, Rows } from './ui.tsx'

/** Which windows the own mascot may look at. It stands by itself, so that it can be shown anywhere. */
export function WatchView({ name }: { name: string }) {
  const told = useHost<Watching>('watching', host.watching)
  const [read, setRead] = useState<Watching | null>(null)
  useEffect(() => setRead(null), [told])
  useEffect(() => {
    // Other windows may have opened meanwhile, and the person may have been in the settings of the system.
    const look = () => void host.watching().then(setRead)
    window.addEventListener('focus', look)
    return () => window.removeEventListener('focus', look)
  }, [])
  const watching = read ?? told
  return watching && <Watch name={name} watching={watching} />
}

/** For where one reads what it has seen. */
export function StopWatching() {
  const watching = useHost<Watching>('watching', host.watching)
  const { busy, error, run } = useAction()
  if (!watching?.on) return null
  return (
    <div>
      <Button disabled={busy} onClick={() => run(() => host.setWatching(false))}>
        窓を見るのをやめてもらう
      </Button>
      <Problem text={error} />
    </div>
  )
}

export function Watch({ name, watching }: { name: string; watching: Watching }) {
  const { possible, mayRead, on, apps } = watching
  if (!possible) return <Card>このPCでは、窓を見られません。</Card>
  return (
    <>
      <Switch
        label="開いている窓を、ときどき見てもらう"
        hint={`${name}が窓のところへ行き、虫眼鏡を出して、窓のふちを光らせます。その2秒後に、一度だけ見ます。いやなときは、${name}をつつけば、見ずにやめます。`}
        on={on}
        change={host.setWatching}
      />
      {on && (
        <>
          {!mayRead && apps.some((app) => app.allowed) && (
            <Problem text="まだ見られません。Macの「システム設定」の「プライバシーとセキュリティ」から「アクセシビリティ」を開いて、anoneを入れてください。" />
          )}
          {apps.length === 0 ? (
            <p className="px-1 text-sm text-sub">見てほしいアプリを開いてから、ここに戻ってください。</p>
          ) : (
            <Rows>
              {apps.map((app) => (
                <SwitchRow key={app.id} label={app.name} on={app.allowed} change={(on) => host.allowApp(app.id, app.name, on)} />
              ))}
            </Rows>
          )}
          <div className="space-y-2 px-1 text-[13px] text-sub">
            <p>
              見るのは窓の題名です。題名で分からないときは、言語モデルが入っていれば、窓の中の文字も読みます。読んだものは残さず、どこにも送りません。
            </p>
            <p>
              日記には『「青い海」の絵を描いていた』のような一言をつけます。友達に話してよいことにしていれば、その一言は友達に話すことがあります。日記でいつでも止めたり、消したりできます。
            </p>
            <p>パスワード、銀行、メール、チャットのアプリは、選べません。お客さんがいる間は見ません。</p>
          </div>
        </>
      )}
    </>
  )
}
