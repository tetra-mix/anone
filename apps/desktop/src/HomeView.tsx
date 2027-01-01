import type { Friend, ReceiveMode, State, Visit } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { Dressing } from './Dressing.tsx'
import { type Offer, type Snapshot, type Wardrobe, FAILED, host, mb, useAction, useHost } from './host.ts'
import { Manners } from './Manners.tsx'
import { Button, Card, Field, Guests, Heading, Link, Name, Page, Problem, Row, Rows, Tabs, Toggle, whoAnswers } from './ui.tsx'
import { WatchView } from './WatchView.tsx'

export function HomeView() {
  const snapshot = useHost('snapshot', host.snapshot)
  if (!snapshot) return <Page>{null}</Page>
  if (snapshot.outdated) return <Page title="アプリを更新してください">{null}</Page>
  if (snapshot.rejected) return <Rejected />
  // Nobody lives here any more. Another window is for that.
  if (!snapshot.signedIn) return <Page>{null}</Page>
  if (!snapshot.state) return <Page title={snapshot.online ? '開いています…' : 'つながるのを待っています…'}>{null}</Page>
  return <House snapshot={snapshot} state={snapshot.state} />
}

const Section = ({ title, children }: { title: string; children: React.ReactNode }) => (
  <section className="space-y-3">
    <h2 className="px-1 font-semibold">{title}</h2>
    {children}
  </section>
)

export function Rejected() {
  const { busy, error, run } = useAction()
  return (
    <Page title="登録が見つかりません">
      <Problem text={error} />
      <div className="text-center">
        <Button big primary disabled={busy} onClick={() => run(host.signOut)}>
          はじめからやり直す
        </Button>
      </div>
    </Page>
  )
}

type Tab = 'home' | 'friends' | 'settings'

export function House({ snapshot, state }: { snapshot: Snapshot; state: State }) {
  const { me } = state
  const [tab, setTab] = useState<Tab>('home')
  const [wardrobe, setWardrobe] = useState<Wardrobe | null>(null)
  const [dressing, setDressing] = useState(false)
  const offers = useHost<Offer[]>('offers', host.offers)
  const [asks, setAsks] = useState(false)
  useEffect(() => void host.wardrobe().then(setWardrobe), [])
  useEffect(() => void host.asksToShare().then(setAsks, () => {}), [])
  if (dressing && wardrobe) return <Dressing wardrobe={wardrobe} me={me} done={() => setDressing(false)} />
  const hasTalks = me.remembers !== undefined && !snapshot.ownHead
  const hasOffers = snapshot.ownHead && offers !== null && offers.some((offer) => offer.job === 'words')
  const isGetting = Boolean(offers?.some((offer) => offer.getting !== null))
  const tabs: { id: Tab; name: string }[] = [
    { id: 'home', name: 'ホーム' },
    { id: 'friends', name: '友達' },
    ...(hasTalks || snapshot.ownHead ? [{ id: 'settings' as const, name: '設定' }] : []),
  ]
  return (
    <Page>
      <Tabs name="家" all={tabs} now={tab} choose={setTab} />
      {!snapshot.saved && (
        <Problem text="登録を保存できませんでした。アプリを閉じると、この子に会えなくなります。" />
      )}
      {snapshot.drawnSimply && <Problem text="3Dの絵を描けないので、仮の絵で出しています。" />}
      {tab === 'home' && (
        <>
          <Heading title={me.mascotName}>{snapshot.online ? whereIs(snapshot, state) : 'つなぎ直しています'}</Heading>
          <div className="flex flex-wrap justify-center gap-2.5">
            <Button primary onClick={() => void host.openDiary()}>
              日記を読む
            </Button>
            {wardrobe && <Button onClick={() => setDressing(true)}>着せ替える</Button>}
          </div>
          {/* There is nobody to tell before. */}
          {asks && state.friends.length > 0 && <MayShare name={me.mascotName} done={() => setAsks(false)} />}
          {state.friends.length > 0 && <Comings state={state} />}
        </>
      )}
      {tab === 'friends' && (
        <>
          {state.friends.map((friend) => (
            <FriendCard key={friend.userId} friend={friend} state={state} />
          ))}
          {/* A code that was used is of no use any more. */}
          <Invites key={state.friends.length} first={!state.friends.length} alone={snapshot.alone} />
          {/* Also before the first friend, so that one knows of it before connecting. */}
          {snapshot.ownHead && <RelayOnly on={snapshot.relayOnly} />}
        </>
      )}
      {tab === 'settings' && (
        <>
          {hasTalks && (
            <Section title="会話">
              <Remembers on={me.remembers!} />
              {me.answersBy && <p className="px-1 text-[13px] text-sub">{whoAnswers(me.answersBy)}</p>}
            </Section>
          )}
          {snapshot.ownHead && (
            <Section title="話し方">
              <Manners name={me.mascotName} />
            </Section>
          )}
          {hasOffers && (
            <Section title="言語モデル">
              <Offers offers={offers.filter((offer) => offer.job === 'words')} isBusy={isGetting} />
            </Section>
          )}
          {hasOffers && (
            <Section title="思い出の探し方">
              <Readers offers={offers.filter((offer) => offer.job === 'meanings')} isBusy={isGetting} />
            </Section>
          )}
          {snapshot.ownHead && (
            <Section title="見てもいいもの">
              <WatchView name={me.mascotName} />
            </Section>
          )}
        </>
      )}
    </Page>
  )
}

/** Who is out, who is here, and whether anyone may come. */
function Comings({ state }: { state: State }) {
  const untold = state.friends.filter((f) => f.receive === 'ask')
  return (
    <div className="space-y-3">
      {untold.length > 0 && <Told friends={untold} />}
      {state.visits
        .filter((v) => v.state !== 'closed')
        .map((visit) => (
          <VisitCard key={visit.id} visit={visit} state={state} />
        ))}
      <Rest until={state.me.restUntil} />
    </div>
  )
}

/** Where it has gone is for the card below, and only when asked. */
function whereIs(snapshot: Snapshot, { me, visits }: State) {
  if (snapshot.here.includes(me.mascotId)) return 'デスクトップにいます'
  return visits.some((v) => v.mascotId === me.mascotId && v.state !== 'closed') ? 'おでかけ中です' : null
}

/** What finds the words. Without one of them, they are taken from a list. `isBusy`: one of all the models is coming already. */
export function Offers({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  const used = offers.find((offer) => offer.inUse)
  return (
    <>
      <p className="px-1 text-sm text-sub">
        {used
          ? `${used.name}が、このPCの中で返事を作っています。`
          : 'インストールすると、このPCの中で返事を作ります。しなくても、決まった言い方で返事をします。'}
        話したことは、モデルを作った会社にも届きません。
      </p>
      <OfferRows offers={offers} isBusy={isBusy} />
    </>
  )
}

/** What finds a memory by what it means. Without it, only the same letters count. */
export function Readers({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  return (
    <>
      <p className="px-1 text-sm text-sub">
        {offers.some((offer) => offer.inUse)
          ? '言い方が違っても、意味の近い思い出を見つけます。'
          : 'いまは、同じ言葉が入った思い出だけを見つけます。インストールすると、言い方が違っても見つけます。'}
        このモデルは、このPCの中だけで動きます。
      </p>
      <OfferRows offers={offers} isBusy={isBusy} />
    </>
  )
}

function OfferRows({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  const { busy, error, run } = useAction()
  const used = offers.find((offer) => offer.inUse)
  return (
    <>
      <Rows>
        {offers.map((offer) => (
          <OfferRow key={offer.id} offer={offer} get={used ? 'こちらに替える' : 'インストール'} primary={!used} waits={isBusy} />
        ))}
      </Rows>
    </>
  )
}

/** One model, with all that the person should know before they get it. */
export function OfferRow({ offer, get, primary, waits }: { offer: Offer; get: string; primary: boolean; waits: boolean }) {
  const { busy, error, run } = useAction()
  return (
    <div className="space-y-3">
      <Row title={offer.name} hint={`${offer.madeBy}・${mb(offer.bytes)}・使う間のメモリ 約${offer.needsMb}MB`}>
        {offer.getting !== null ? (
          <Button onClick={() => run(host.stopOffer)}>やめる</Button>
        ) : offer.inUse ? (
          <Button disabled={busy} onClick={() => run(() => host.removeOffer(offer.id))}>
            削除
          </Button>
        ) : (
          <Button primary={primary} disabled={busy || waits} onClick={() => run(() => host.getOffer(offer.id))}>
            {get}
          </Button>
        )}
      </Row>
      {offer.getting !== null && (
        <div
          role="progressbar"
          aria-label={`${offer.name}をインストールしています`}
          aria-valuenow={Math.floor((offer.getting / offer.bytes) * 100)}
          className="h-2.5 overflow-hidden rounded-full bg-line"
        >
          <div className="h-full rounded-full bg-ink transition-[width]" style={{ width: `${(offer.getting / offer.bytes) * 100}%` }} />
        </div>
      )}
      <p className="text-xs break-words text-sub select-text">
        使うときの条件: {offer.terms} {offer.termsPage}
      </p>
      <Problem text={offer.failed && FAILED[offer.failed]} />
      <Problem text={error} />
    </div>
  )
}

/** Asked once, before anything is told to anyone. */
export function MayShare({ name, done }: { name: string; done: () => void }) {
  const { busy, error, run } = useAction()
  const answer = async (on: boolean) => {
    if (await run(() => host.setShares(on))) done()
  }
  return (
    <Card>
      <p className="text-lg font-bold">「日記のこと、友達に話してもいい？」</p>
      <p className="text-sm text-sub">
        {name}は、見たことや話したことを日記につけます。「いいよ」にすると、友達と、その子に話します。「ないしょ」と言ったことは話しません。日記でいつでも変えられます。
      </p>
      <div className="flex gap-2">
        <Button primary disabled={busy} onClick={() => answer(true)}>
          いいよ
        </Button>
        <Button disabled={busy} onClick={() => answer(false)}>
          だめ
        </Button>
      </div>
      <Problem text={error} />
    </Card>
  )
}

export function VisitCard({ visit, state }: { visit: Visit; state: State }) {
  const { busy, error, run } = useAction()
  const [asked, setAsked] = useState(false)
  const isOwner = visit.ownerId === state.me.userId
  const who = isOwner ? visit.mascotName : `${visit.ownerName}の${visit.mascotName}`
  const act = (action: Parameters<typeof host.act>[2]) => run(() => host.act(visit.mascotId, visit.id, action))

  const text = {
    preparing: isOwner ? 'はでかけるところです' : 'がこちらに向かっています',
    connecting: isOwner ? 'はでかけるところです' : 'がこちらに向かっています',
    active: isOwner ? (asked ? `は${visit.hostName}のところ` : 'はおでかけ中') : 'が来ています',
    returning: 'が帰り道です',
    closed: '',
  }[visit.state]

  return (
    <Card>
      <p className="font-semibold">
        <Name guest={!isOwner}>{who}</Name>
        {text}
        {visit.called && <span className="ml-3 inline-block text-sm text-sub">{visit.called === 'coming' ? '帰るって' : 'まだ遊ぶって'}</span>}
      </p>
      {visit.state === 'active' && (
        <div className="flex flex-wrap gap-2">
          {isOwner && !asked && <Button onClick={() => setAsked(true)}>どこ？</Button>}
          {visit.called !== 'coming' && (
            <Button disabled={busy} onClick={() => act(isOwner ? 'call' : 'dismiss')}>
              {isOwner ? 'そろそろ帰っておいで' : '帰してあげる'}
            </Button>
          )}
        </div>
      )}
      <Problem text={error} />
      {!isOwner && visit.state === 'active' && (
        <Words
          label={`${visit.ownerName}に伝えること`}
          hint={`${visit.mascotName}が帰ったとき、そのまま伝わります`}
          saved={visit.reply}
          save={(note) => host.setReply(visit.mascotId, visit.id, note!)}
        />
      )}
    </Card>
  )
}

/** Whether mascots may come at all today. Their owners are not told. */
export const Rest = ({ until }: { until: number | null }) => (
  <Switch label="今日はおやすみ" hint="明日まで誰も来ません。友達には伝わりません。" on={until !== null && Date.now() < until} change={host.rest} />
)

/** Shown before the first friend, too, because that one may learn the address. */
export const RelayOnly = ({ on }: { on: boolean }) => (
  <Switch
    label="友達にIPアドレスを見せない"
    hint="遊びに行くときは、友達のPCと直接つなぐので、IPアドレスが伝わることがあります。オンにすると、いつも中継を通します。次につなぐときから変わります。"
    on={on}
    change={host.setRelayOnly}
  />
)

/** Whether mascots recall what this person has said to them before. */
export const Remembers = ({ on }: { on: boolean }) => (
  <Switch label="前に話したことを覚えていてもらう" hint="やめても、「前の話」は30日残り、いつでも消せます。" on={on} change={host.remember} />
)

interface SwitchProps {
  label: string
  hint?: string
  on: boolean
  change: (on: boolean) => Promise<void>
}

export const Switch = (props: SwitchProps) => (
  <Rows>
    <SwitchRow {...props} />
  </Rows>
)

export function SwitchRow({ label, hint, on, change }: SwitchProps) {
  const { busy, error, run } = useAction()
  return (
    <div className="space-y-3">
      <Row title={label} hint={hint}>
        <Toggle on={on} aria-label={label} disabled={busy} onClick={() => run(() => change(!on))} />
      </Row>
      <Problem text={error} />
    </div>
  )
}

/** For friends from before mascots came by themselves. None of theirs comes until this is answered. */
export function Told({ friends }: { friends: Friend[] }) {
  const { busy, error, run } = useAction()
  const answer = (receive: ReceiveMode) =>
    run(async () => {
      for (const friend of friends) await host.setReceive(friend.userId, receive)
    })
  return (
    <Card>
      <h3 className="text-lg font-bold">友達の子が、自分で遊びに来るようになります</h3>
      <Guests />
      <div className="flex flex-wrap gap-2">
        <Button primary disabled={busy} onClick={() => answer('auto')}>
          わかった
        </Button>
        <Button disabled={busy} onClick={() => answer('deny')}>
          来ないでほしい
        </Button>
      </div>
      <Problem text={error} />
    </Card>
  )
}

export function FriendCard({ friend, state }: { friend: Friend; state: State }) {
  const [leaves, setLeaves] = useState(false)
  const { busy, error, run } = useAction()
  return (
    <section className="space-y-2">
      <Rows>
        <Row title={<Name guest>{friend.mascotName}</Name>} hint={`${friend.name}の子`} />
        <SwitchRow label="遊びに来てもいい" on={friend.receive === 'auto'} change={(on) => host.setReceive(friend.userId, on ? 'auto' : 'deny')} />
        <Words
          label={`${friend.name}に伝えること`}
          hint={`${state.me.mascotName}が次に行ったとき、そのまま伝わります`}
          saved={friend.note}
          save={(note) => host.setNote(friend.userId, note)}
          canTakeBack
        />
        {leaves && (
          <div className="space-y-3">
            <Row title={`${friend.name}と友達をやめますか？`} hint="友達についての日記も消えます。元に戻せません。相手に通知は行きません。" />
            <div className="flex gap-2">
              <Button disabled={busy} onClick={() => run(() => host.unfriend(friend.userId))}>
                友達をやめる
              </Button>
              <Button onClick={() => setLeaves(false)}>やめない</Button>
            </div>
            <Problem text={error} />
          </div>
        )}
      </Rows>
      {!leaves && (
        <Link className="px-1" onClick={() => setLeaves(true)}>
          友達をやめる…
        </Link>
      )}
    </section>
  )
}

interface WordsProps {
  label: string
  hint: string
  saved: string | null
  save: (note: string | null) => Promise<void>
  canTakeBack?: boolean
}

/** Something that a mascot takes along. When it goes, is up to the mascot. */
function Words({ label, hint, saved, save, canTakeBack }: WordsProps) {
  const [text, setText] = useState(saved ?? '')
  const { busy, error, run } = useAction()
  // It has been told, or was changed elsewhere.
  useEffect(() => setText(saved ?? ''), [saved])
  const note = text.trim() || null
  return (
    <form
      className="space-y-3"
      onSubmit={(e) => {
        e.preventDefault()
        void run(() => save(note))
      }}
    >
      <Field
        label={label}
        hint={hint}
        maxLength={160}
        value={text}
        onChange={(e) => setText(e.target.value)}
      />
      <Problem text={error} />
      <Button type="submit" disabled={busy || note === saved || (!note && !canTakeBack)}>
        {saved && !note && canTakeBack ? 'やめておく' : 'あずける'}
      </Button>
    </form>
  )
}

export function Invites({ first, alone }: { first: boolean; alone?: boolean }) {
  const [code, setCode] = useState<string | null>(null)
  const [mine, setMine] = useState<{ code: string; expiresAt: number } | null>(null)
  const make = useAction()
  const redeem = useAction()
  const given = mine && Date.now() < mine.expiresAt ? mine.code : null
  return (
    <section className="space-y-5">
      <Heading title={first ? '友達を追加する' : '友達を増やす'}>anoneは、友達のおうちに遊びに行くことができます。</Heading>
      {given ? (
        <Card>
          <Field label="友達に渡すコード" hint="1人だけ、24時間使えます" readOnly value={given} onFocus={(e) => e.target.select()} />
        </Card>
      ) : null}
      <div className="flex flex-wrap justify-center gap-2.5">
        {/* Only those whom the server knows can invite someone, and it is a friend who lets them in. */}
        {!given && !alone && (
          <Button primary big disabled={make.busy} onClick={() => make.run(async () => setMine(await host.createInvite()))}>
            友達を招待する
          </Button>
        )}
        {code === null && (
          <Button primary={alone} big onClick={() => setCode('')}>
            招待コードを入力
          </Button>
        )}
      </div>
      <Problem text={make.error} />
      {code !== null && (
        <form
          onSubmit={async (e) => {
            e.preventDefault()
            if (await redeem.run(() => (alone ? host.join(code) : host.redeemInvite(code.trim())))) setCode(null)
          }}
        >
          <Card>
            <Field label="もらった招待コード" autoFocus required maxLength={200} autoComplete="off" value={code} onChange={(e) => setCode(e.target.value)} />
            <Guests />
            <Problem text={redeem.error} />
            <div className="flex gap-2">
              <Button primary type="submit" disabled={redeem.busy}>
                友達になる
              </Button>
              <Button onClick={() => setCode(null)}>やめる</Button>
            </div>
          </Card>
        </form>
      )}
    </section>
  )
}
