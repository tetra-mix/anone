import { useEffect, useState } from 'react'
import { OfferRow, Switch, SwitchRow } from './HomeView.tsx'
import { type Offer, type Watching, host, useAction, useHost } from './host.ts'
import { Button, Card, Problem, Rows } from './ui.tsx'

/** Which windows the own mascot may look at. It stands by itself, so that it can be shown anywhere. */
export function WatchView({ name }: { name: string }) {
  const told = useHost<Watching>('watching', host.watching)
  const offers = useHost<Offer[]>('offers', host.offers)
  const [read, setRead] = useState<Watching | null>(null)
  useEffect(() => setRead(null), [told])
  useEffect(() => {
    // Other windows may have opened meanwhile, and the person may have been in the settings of the system.
    const look = () => void host.watching().then(setRead)
    window.addEventListener('focus', look)
    return () => window.removeEventListener('focus', look)
  }, [])
  const watching = read ?? told
  return watching && <Watch name={name} watching={watching} offers={offers ?? []} />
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

export function Watch({ name, watching, offers }: { name: string; watching: Watching; offers: Offer[] }) {
  const { possible, mayRead, maySee, on, apps } = watching
  const allowed = apps.filter((app) => app.allowed)
  const reader = offers.find((offer) => offer.job === 'meanings')
  const pictures = offers.find((offer) => offer.job === 'pictures')
  const isBusy = offers.some((offer) => offer.getting !== null)
  if (!possible) return <Card>このPCでは、窓を見られません。</Card>
  return (
    <>
      <Switch
        label="開いている窓を、10分に1回くらい見てもらう"
        hint={`${name}が窓のところへ行き、虫眼鏡を出して、窓のふちを光らせます。その2秒後に、一度だけ見ます。いやなときは、${name}をつつけば、見ずにやめます。`}
        on={on}
        change={host.setWatching}
      />
      {on && (
        <>
          {!mayRead && allowed.length > 0 && (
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
          {allowed.length > 0 && reader?.inUse && (
            <>
              <h3 className="px-1 pt-2 font-medium">自分で書いている文も見ていいアプリ</h3>
              <Rows>
                {allowed.map((app) => (
                  <SwitchRow key={app.id} label={app.name} on={app.typed} change={(on) => host.allowTyped(app.id, on)} />
                ))}
              </Rows>
              <p className="px-1 text-[13px] text-sub">入れるまでは、書きかけの文や検索の言葉は読みません。パスワードの欄は、入れても読みません。</p>
            </>
          )}
          <div className="space-y-2 px-1 text-[13px] text-sub">
            <p>
              窓に出ている文字を読み、「旅行」「料理」「プログラミング」など、決まった一覧から一つだけ選びます。文字が少ない窓は、一枚だけ絵として撮り、写っているものを選びます。読んだ文字も絵も、すぐに捨てます。保存はせず、どこにも送りません。
            </p>
            <p>
              日記には『旅行のことを見ていたみたいだった』のような一言をつけます。「みたいだった」とつくものは当てたもので、友達には話しません。絵や動画や曲の名前が題名で分かるときは、『「青い海」の絵を描いていた』とつけます。こちらは、友達に話してよいことにしていれば、話すことがあります。日記でいつでも止めたり、消したりできます。
            </p>
            <p>お金や体のことなど、人に知られたくなさそうな内容だと思ったら、何も残しません。パスワード、銀行、メール、チャットのアプリは、選べません。お客さんがいる間は見ません。</p>
          </div>
          {reader && (
            <>
              <h3 className="px-1 pt-2 font-medium">文字から話題を選ぶモデル</h3>
              <p className="px-1 text-[13px] text-sub">思い出を探すのと同じモデルです。なければ、窓の題名だけを見ます。</p>
              <Rows>
                <OfferRow offer={reader} get="インストール" primary={!reader.inUse} waits={isBusy} />
              </Rows>
            </>
          )}
          {pictures && (
            <>
              <h3 className="px-1 pt-2 font-medium">写っているものを見分けるモデル</h3>
              <p className="px-1 text-[13px] text-sub">文字の少ない、絵や動画の窓のためのものです。なければ、絵は撮りません。</p>
              {pictures.inUse && !maySee && (
                <Problem text="まだ絵は撮れません。Macの「システム設定」の「プライバシーとセキュリティ」から「画面収録とシステムオーディオ録音」を開いて、anoneを入れてください。そのあと、anoneを開き直してください。" />
              )}
              <Rows>
                <OfferRow offer={pictures} get="インストール" primary={false} waits={isBusy} />
              </Rows>
            </>
          )}
        </>
      )}
    </>
  )
}
