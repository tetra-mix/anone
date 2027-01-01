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
        画面を見るのをやめる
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
  if (!possible) return <Card>このPCでは使用できません。</Card>
  return (
    <>
      <Switch
        label="アプリの画面を見る"
        hint={`選んだアプリの画面を約10分おきに見て、日記に書いたり、話題にしたりします。見る2秒前にウィンドウのふちが光り、その間に${name}をクリックすると中止できます。`}
        on={on}
        change={host.setWatching}
      />
      {on && (
        <>
          {!mayRead && allowed.length > 0 && (
            <Problem text="画面を見るには、Macの「システム設定」→「プライバシーとセキュリティ」→「アクセシビリティ」で、anoneをオンにしてください。" />
          )}
          <h3 className="px-1 pt-2 font-medium">見てもいいアプリ</h3>
          {apps.length === 0 ? (
            <p className="px-1 text-sm text-sub">アプリを開くと、ここに表示されます。</p>
          ) : (
            <Rows>
              {apps.map((app) => (
                <SwitchRow key={app.id} label={app.name} on={app.allowed} change={(on) => host.allowApp(app.id, app.name, on)} />
              ))}
            </Rows>
          )}
          {allowed.length > 0 && reader?.inUse && (
            <>
              <h3 className="px-1 pt-2 font-medium">入力中の文章も読み取るアプリ</h3>
              <Rows>
                {allowed.map((app) => (
                  <SwitchRow key={app.id} label={app.name} on={app.typed} change={(on) => host.allowTyped(app.id, on)} />
                ))}
              </Rows>
              <p className="px-1 text-[13px] text-sub">オフのアプリでは、入力中の文章や検索語句を読み取りません。パスワードは、オンにしても読み取りません。</p>
            </>
          )}
          <h3 className="px-1 pt-2 font-medium">プライバシー</h3>
          <ul className="list-disc space-y-1.5 pr-1 pl-6 text-[13px] text-sub">
            <li>読み取った文字や画像は、このPCの中で処理してすぐに削除します。保存や外部への送信はしません。</li>
            <li>日記には「旅行のことを見ていたみたいだった」のような一言だけを残します。日記からいつでも削除できます。</li>
            <li>推測した内容は友達に話しません。ウィンドウのタイトルから分かった作品名や曲名は、友達に話すことを許可している場合だけ、話すことがあります。</li>
            <li>お金や健康など、人に知られたくない内容だと判断したときは、何も残しません。</li>
            <li>パスワード管理、銀行、メール、チャットのアプリは選べません。友達の子が来ている間は、画面を見ません。</li>
          </ul>
          {/* Once it is here, it is found where memories are looked for. */}
          {reader && !reader.inUse && (
            <>
              <h3 className="px-1 pt-2 font-medium">画面の文字を読み取る</h3>
              <p className="px-1 text-[13px] text-sub">インストールすると、画面の文字から話題を見つけます。それまでは、ウィンドウのタイトルだけを見ます。</p>
              <Rows>
                <OfferRow offer={reader} get="インストール" primary waits={isBusy} />
              </Rows>
            </>
          )}
          {pictures && (
            <>
              <h3 className="px-1 pt-2 font-medium">画像を見分ける</h3>
              <p className="px-1 text-[13px] text-sub">{pictures.inUse ? 'イラストや動画など、文字の少ない画面に何が写っているかを見分けます。' : 'インストールすると、イラストや動画など、文字の少ない画面も見分けられるようになります。'}</p>
              {pictures.inUse && !maySee && (
                <Problem text="画像を見分けるには、Macの「システム設定」→「プライバシーとセキュリティ」→「画面収録とシステムオーディオ録音」でanoneをオンにし、anoneを開き直してください。" />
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
