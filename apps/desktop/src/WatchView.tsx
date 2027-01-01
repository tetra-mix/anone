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
        hint={`アプリの画面をたまに見て、日記に書いたり、話題にしたりします。${name}をクリックすると、「見ないで」と伝えられます。`}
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
              <p className="px-1 text-[13px] text-sub">オフの間は、入力中の文章や検索の言葉を読みません。パスワードは、オンにしても読みません。</p>
            </>
          )}
          {/* Once it is here, it is found where memories are looked for. */}
          {reader && !reader.inUse && (
            <>
              <h3 className="px-1 pt-2 font-medium">画面の文字を読み取る</h3>
              <p className="px-1 text-[13px] text-sub">インストールすると、画面の文字からも話題を見つけます。それまでは、タイトルだけを見ます。</p>
              <Rows>
                <OfferRow offer={reader} get="インストール" primary waits={isBusy} />
              </Rows>
            </>
          )}
          {pictures && (
            <>
              <h3 className="px-1 pt-2 font-medium">画像を見分ける</h3>
              <p className="px-1 text-[13px] text-sub">{pictures.inUse ? 'イラストや動画に、何が写っているかが分かります。' : 'インストールすると、イラストや動画に何が写っているかも分かるようになります。'}</p>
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
      {/* Also before it is on, so that one knows all of it before. */}
      <h3 className="px-1 pt-2 font-medium">プライバシー</h3>
      <ul className="list-disc space-y-1.5 pr-1 pl-6 text-[13px] text-sub">
        <li>見るのは、許可したアプリだけです。約10分おきに見ます。</li>
        <li>見る2秒前に、ウィンドウのふちが光ります。その間に{name}をクリックすると、見るのをやめます。</li>
        <li>読み取った文字や画像は、このPCの中だけで使い、すぐに消します。</li>
        <li>日記に残るのは「旅行のことを見ていたみたいだった」のような一言だけで、いつでも消せます。</li>
        <li>推測したことは、友達に話しません。タイトルから分かった作品名や曲名は、友達に話すことを許可していれば、話すことがあります。</li>
        <li>お金や健康など、人に知られたくない内容だと判断したときは、何も残しません。</li>
        <li>パスワード管理、銀行、メール、チャットのアプリは選べません。友達の子が来ている間も見ません。</li>
      </ul>
    </>
  )
}
