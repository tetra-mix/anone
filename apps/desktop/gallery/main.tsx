import './setup.ts'
import { type ComponentProps, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { LeaveServer, Licenses, Newer, Outdated } from '../src/AboutView.tsx'
import type { Tail } from '../src/Beside.tsx'
import { Bubble } from '../src/BubbleView.tsx'
import { DiaryBook } from '../src/DiaryView.tsx'
import { GiftBubble } from '../src/GiftView.tsx'
import { History } from '../src/HistoryView.tsx'
import { FriendCard, Rest, Tells, Told, VisitCard } from '../src/home/cards.tsx'
import { House, Rejected, Remembers } from '../src/HomeView.tsx'
import { Offers, Readers } from '../src/offers.tsx'
import { useInvite } from '../src/friends.tsx'
import type { Menu, Snapshot, Wardrobe } from '../src/host.ts'
import { Chattinesses } from '../src/Chattinesses.tsx'
import { Manners } from '../src/Manners.tsx'
import { MenuBubble } from '../src/MenuView.tsx'
import type { Scene } from '../src/setup/director.ts'
import { Setup } from '../src/setup/SetupView.tsx'
import { Button, Card, Field, Name, Page, Problem } from '../src/ui.tsx'
import { Watch } from '../src/WatchView.tsx'
import drawings from './made/desktop.json'
import front from './made/front.png'
import toLeft from './made/to-left.png'
import toRight from './made/to-right.png'
import wardrobe from './made/wardrobe.json'
import { aki, coming, diary, gift, going, many, newborn, snapshot, state, newer, offers, reader, update, visited, watching } from './sample.ts'
import './style.css'

const WALLS = { light: '#ffffff', dark: '#20242c', photo: 'linear-gradient(160deg, #6f9c8c, #c9b48a 60%, #8a5f55)' }
type Wall = keyof typeof WALLS

const STEPS: Record<string, { scene: Scene; part?: number }> = {
  はじまり: { scene: 'greet' },
  '見た目を1つずつ選ぶ（色）': { scene: 'part', part: 0 },
  '見た目を1つずつ選ぶ（絵）': { scene: 'part', part: 1 },
  'これでいい？': { scene: 'ok' },
  どんなふうに話す: { scene: 'manner' },
  どれくらい話す: { scene: 'chatter' },
  はじめまして: { scene: 'hello' },
  紹介の1つめ: { scene: 'about' },
  紹介の2つめ: { scene: 'about', part: 1 },
  紹介の3つめ: { scene: 'about', part: 2 },
  紹介の4つめ: { scene: 'about', part: 3 },
  名前をつける: { scene: 'name' },
  あなたの名前: { scene: 'person' },
  言語モデル: { scene: 'model' },
  埋め込みモデル: { scene: 'reader' },
  友達を追加する: { scene: 'friends' },
  日記のことを友達に話す: { scene: 'tells' },
  友達を招待する: { scene: 'invite' },
  招待コードを入力: { scene: 'enter' },
  友達のおうち: { scene: 'houses' },
  見てもいいアプリ: { scene: 'watch' },
  Macの許可: { scene: 'permit' },
  デスクトップへ: { scene: 'yours' },
}

const SECTIONS = {
  colors: '色',
  desktop: '机の上',
  birth: 'はじめての日',
  menu: '右クリックのメニュー',
  write: '話しかける',
  history: '前の話',
  diary: '日記',
  home: '家',
  basics: 'ボタンと入力',
}

function Gallery() {
  const [wall, setWall] = useState<Wall>('photo')
  return (
    <main className="mx-auto max-w-6xl space-y-14 px-4 pt-6 pb-20">
      <h1 className="text-2xl font-semibold">anoneのUI部品</h1>
      <nav className="flex flex-wrap gap-x-5 gap-y-1 underline">
        {Object.entries(SECTIONS).map(([id, name]) => (
          <a key={id} href={`#${id}`} className="py-1">
            {name}
          </a>
        ))}
      </nav>

      <Section id="colors">
        <Colors />
      </Section>

      <Section id="desktop" aside={<Choose name="背景" all={{ light: '白い背景', dark: '黒い背景', photo: '写真のような背景' }} now={wall} choose={setWall} />}>
        <Grid>
          <Desk wall={wall} title="ふだん" drawing="own" own={front} />
          <Desk wall={wall} title="自分の子が話す" drawing="own-says" own={toLeft} guest={toRight} />
          <Desk wall={wall} title="友達の子が話す" drawing="guest-says" own={toLeft} guest={toRight} />
          <Desk wall={wall} title="長い返事" drawing="long" own={front} />
          <Desk wall={wall} title="でかける前" drawing="goodbye" own={front} />
          <Desk wall={wall} title="おでかけ中" drawing="away" />
          <Desk wall={wall} title="どこにいるかをきく" drawing="where" />
          <Desk wall={wall} title="帰っておいでと言った" drawing="staying" />
        </Grid>
      </Section>

      <Section id="birth">
        <Grid one>
          {Object.entries(STEPS).map(([title, start]) => (
            <Window key={title} title={title} height={650} width={900}>
              <Setup snapshot={{ ...snapshot, newborn: scene(start.scene) }} wardrobe={wardrobe as Wardrobe} start={start} />
            </Window>
          ))}
        </Grid>
      </Section>

      <Section id="menu">
        <Grid>
          <Choices wall={wall} title="自分の子" snapshot={{ ...snapshot, state: { ...state, visits: [] } }} mascot={state.me.mascotId} />
          <Choices wall={wall} title="更新がある" snapshot={{ ...snapshot, state: { ...state, visits: [] } }} mascot={state.me.mascotId} newer />
          <Choices wall={wall} title="遊びに来ている友達の子" snapshot={visited} mascot={aki.mascotId} />
          <Choices wall={wall} title="おでかけ中。座布団を右クリックしたとき" snapshot={snapshot} mascot={null} />
          <Choices wall={wall} title="まだ友達がいない" snapshot={{ ...snapshot, alone: true, state: { ...state, visits: [], friends: [] } }} mascot={state.me.mascotId} />
        </Grid>
      </Section>

      <Section id="write">
        <Grid>
          <Writing wall={wall} title="はじめて来た友達の子" snapshot={visited} mascotId={aki.mascotId} side="left" />
          <Writing wall={wall} title="自分の子" snapshot={snapshot} mascotId={state.me.mascotId} side="right" />
          <Part title="なにか手に入れた">
            <div className="max-w-90 rounded-xl p-6 outline outline-ink/12" style={{ background: WALLS[wall] }}>
              <GiftBubble gift={gift} update={null} tail={{ side: 'above', at: 130 }} />
            </div>
          </Part>
          <Part title="更新がある">
            <div className="max-w-90 space-y-4 rounded-xl p-6 outline outline-ink/12" style={{ background: WALLS[wall] }}>
              <GiftBubble gift={null} update={newer} tail={{ side: 'above', at: 130 }} />
              <GiftBubble gift={null} update={{ ...newer, getting: 0.4 }} tail={{ side: 'above', at: 130 }} />
            </div>
          </Part>
          <Writing wall={wall} title="つながらないとき" snapshot={{ ...visited, online: false }} mascotId={aki.mascotId} side="above" />
        </Grid>
      </Section>

      <Section id="history">
        <Grid>
          <Window title="自分の子" height={440}>
            <History snapshot={snapshot} mascotId={state.me.mascotId} />
          </Window>
          <Window title="友達の子" height={440}>
            <History snapshot={visited} mascotId={aki.mascotId} />
          </Window>
          <Window title="まだ話していない" height={440}>
            <History snapshot={{ ...snapshot, turns: {} }} mascotId={state.me.mascotId} />
          </Window>
        </Grid>
      </Section>

      <Section id="diary">
        <div className="space-y-6 overflow-x-auto">
          <Part title="開いたところ。文を押すと、できることが出る">
            <Spread>
              <DiaryBook diary={diary} state={state} />
            </Spread>
          </Part>
          <Part title="前のページ">
            <Spread>
              <DiaryBook diary={diary} state={state} openAt={0} />
            </Spread>
          </Part>
          <Part title="まだ何もない">
            <Spread>
              <DiaryBook diary={{ lines: [] }} state={state} openAt={0} />
            </Spread>
          </Part>
          <Part title="開けない">
            <Spread>
              <DiaryBook diary={undefined} error="日記を開けませんでした" state={state} />
            </Spread>
          </Part>
        </div>
      </Section>

      <Section id="home">
        <Grid one>
          <Window title="家。着せ替えもここから" height={650} width={900}>
            <Home snapshot={snapshot} state={{ ...state, visits: [] }} />
          </Window>
          <Window title="友達" height={650} width={900}>
            <Home snapshot={snapshot} state={{ ...state, visits: [] }} start="friends" />
          </Window>
          <Window title="友達が多い" height={650} width={900}>
            <Home snapshot={snapshot} state={{ ...state, visits: [], friends: many }} start="friends" />
          </Window>
          <Window title="友達（行き先を自分で選ぶ）" height={650} width={900}>
            <Home snapshot={{ ...snapshot, goesByItself: false }} state={{ ...state, visits: [] }} start="friends" />
          </Window>
          <Window title="設定" height={650} width={900}>
            <Home snapshot={snapshot} state={{ ...state, visits: [] }} start="settings" />
          </Window>
          <Window title="まだ友達がいない" height={650} width={900}>
            <Home snapshot={{ ...snapshot, alone: true }} state={{ ...state, visits: [], friends: [] }} start="friends" />
          </Window>
        </Grid>
        <Grid wide>
          <Window title="言語モデル" height={430}>
            <Page>
              <Offers offers={offers} isBusy />
            </Page>
          </Window>
          <Window title="記憶の検索" height={250}>
            <Page>
              <Readers offers={[reader]} isBusy={false} />
            </Page>
          </Window>
          <Window title="画面の読み取り" height={900}>
            <Page>
              <Watch name={state.me.mascotName} watching={watching} offers={[{ ...reader, inUse: true }]} />
            </Page>
          </Window>
          <Window title="話し方を選ぶ" height={560}>
            <Page>
              <Manners name={state.me.mascotName} />
            </Page>
          </Window>
          <Window title="話しかける頻度を選ぶ" height={290}>
            <Page>
              <Chattinesses name={state.me.mascotName} />
            </Page>
          </Window>
          <Window title="はじめての友達ができたとき" height={200}>
            <Tells name={state.me.mascotName} done={() => {}} />
          </Window>
          <Window title="登録が見つからない" height={220}>
            <Rejected />
          </Window>
          <Window title="アプリが古い" height={220}>
            <Page title="アプリを更新してください">
              <Outdated update={newer} />
            </Page>
          </Window>
          <Window title="ライセンス" height={430}>
            <Licenses close={() => {}} />
          </Window>
        </Grid>
        <Grid>
          <Part title="来ている">
            <VisitCard visit={coming} state={state} />
          </Part>
          <Part title="行っている">
            <VisitCard visit={going} state={state} />
          </Part>
          <Part title="帰っておいでと言った">
            <VisitCard visit={{ ...going, called: 'staying' }} state={state} />
          </Part>
          <Part title="帰り道">
            <VisitCard visit={{ ...going, state: 'returning' }} state={state} />
          </Part>
          <Part title="友達">
            <FriendCard friend={aki} state={{ ...state, visits: [] }} />
          </Part>
          <Part title="更新があるとき">
            <Newer update={newer} />
          </Part>
          <Part title="更新を受け取る間">
            <Newer update={{ ...newer, getting: 0.4 }} />
          </Part>
          <Part title="友達用の登録を消す">
            <LeaveServer name={state.me.mascotName} />
          </Part>
          <Part title="誰にも来てほしくない日">
            <Rest until={state.serverTime + 3_600_000} />
          </Part>
          <Part title="会話を覚えること">
            <Remembers on />
          </Part>
          <Part title="前からの友達について、はじめに一度だけ">
            <Told friends={[aki]} />
          </Part>
        </Grid>
      </Section>

      <Section id="basics">
        <Grid>
          <Part title="ボタン">
            <div className="flex flex-wrap gap-2">
              <Button primary>わかった</Button>
              <Button>来ないでほしい</Button>
              <Button primary disabled>
                押せない
              </Button>
              <Button disabled>押せない</Button>
            </div>
          </Part>
          <Part title="入力欄">
            <Field label="あなたの名前" hint="友達に見えます" defaultValue="レン" />
            <Field label="招待コード" />
          </Part>
          <Part title="困ったとき">
            <Problem text="このコードは使えません" />
          </Part>
          <Part title="名札">
            <div className="flex flex-wrap gap-2">
              <Name>ポポ</Name>
              <Name guest>アキのミモ</Name>
            </div>
          </Part>
          <Part title="カード">
            <Card>
              <p>まとまりをひとつ入れる枠</p>
            </Card>
          </Part>
        </Grid>
      </Section>
    </main>
  )
}

/** Nobody has a friend before the page where one is made. */
const scene = (name: Scene) => (name === 'houses' ? { ...newborn, registered: true, friends: [aki] } : newborn)

function Home(props: Pick<ComponentProps<typeof House>, 'snapshot' | 'state' | 'start'>) {
  const [page, setPage] = useState<ComponentProps<typeof House>['page']>(null)
  const [isFirst, setFirst] = useState(true)
  return <House {...props} page={page} setPage={setPage} invites={useInvite()} later={{ isFirst, close: () => setFirst(false) }} update={update} />
}

interface ChooseProps<T extends string> {
  name: string
  all: Record<T, string>
  now: T
  choose: (next: T) => void
}

const Choose = <T extends string>({ name, all, now, choose }: ChooseProps<T>) => (
  <div role="group" aria-label={name} className="flex flex-wrap gap-1.5">
    {(Object.entries(all) as [T, string][]).map(([key, label]) => (
      <Button key={key} aria-pressed={now === key} primary={now === key} onClick={() => choose(key)}>
        {label}
      </Button>
    ))}
  </div>
)

const Section = ({ id, aside, children }: { id: keyof typeof SECTIONS; aside?: React.ReactNode; children: React.ReactNode }) => (
  <section id={id} className="space-y-5">
    <div className="flex flex-wrap items-center justify-between gap-3">
      <h2 className="text-xl font-semibold">{SECTIONS[id]}</h2>
      {aside}
    </div>
    {children}
  </section>
)

const Grid = ({ wide, one, children }: { wide?: boolean; one?: boolean; children: React.ReactNode }) => (
  <div className={`grid items-start gap-6 ${one ? '' : wide ? 'lg:grid-cols-2' : 'sm:grid-cols-2 lg:grid-cols-3'}`}>{children}</div>
)

const Part = ({ title, children }: { title: string; children: React.ReactNode }) => (
  <div className="min-w-0 space-y-2">
    <h3 className="text-sm">{title}</h3>
    {children}
  </div>
)

/** The size of the window of the diary. */
const Spread = ({ children }: { children: React.ReactNode }) => <div className="h-[660px] w-[920px] overflow-hidden rounded-xl">{children}</div>

const Window = ({ title, height, width, children }: { title: string; height: number; width?: number; children: React.ReactNode }) => (
  <Part title={title}>
    <div className="overflow-hidden rounded-xl shadow-[0_0_0_1px_#0003,0_6px_20px_#0002]" style={{ height, width }}>
      {children}
    </div>
  </Part>
)

interface DeskProps {
  title: string
  wall: Wall
  drawing: keyof typeof drawings
  own?: string
  guest?: string
}

/** The window of the mascots. The heads are where artist.rs puts them. */
const Desk = ({ title, wall, drawing, own, guest }: DeskProps) => (
  <Part title={title}>
    <svg viewBox="0 0 330 280" role="img" aria-label={title} className="block w-full rounded-xl outline outline-ink/12" style={{ background: WALLS[wall] }}>
      {guest && <image href={guest} x="0" y="96" width="166" height="166" />}
      {own && <image href={own} x="164" y="96" width="166" height="166" />}
      <g dangerouslySetInnerHTML={{ __html: drawings[drawing] }} />
    </svg>
  </Part>
)

interface WritingProps {
  title: string
  wall: Wall
  snapshot: Snapshot
  mascotId: string
  side: Tail['side']
}

const Writing = ({ title, wall, snapshot, mascotId, side }: WritingProps) => (
  <Part title={title}>
    <div className="rounded-xl p-6 outline outline-ink/12" style={{ background: WALLS[wall] }}>
      <Bubble snapshot={snapshot} mascotId={mascotId} tail={{ side, at: 130 }} />
    </div>
  </Part>
)

const Choices = ({ title, wall, snapshot, mascot, newer = false }: { title: string; wall: Wall; snapshot: Snapshot; mascot: Menu['mascot']; newer?: boolean }) => (
  <Part title={title}>
    <div className="rounded-xl p-6 outline outline-ink/12" style={{ background: WALLS[wall] }}>
      <div className="w-[300px]">
        <MenuBubble snapshot={snapshot} menu={{ mascot, roams: 'sometimes', watches: true, quiet: null }} update={newer ? { ...update, next: '0.2.0', tells: true } : update} tail={{ side: 'right', at: 0 }} />
      </div>
    </div>
  </Part>
)

const COLORS = {
  paper: '地',
  ink: '文字と濃い面',
  own: '自分の子',
  guest: '友達の子',
  gift: '知らせ',
  panel: 'まとまり',
}

function Colors() {
  const values = getComputedStyle(document.documentElement)
  return (
    <ul className="grid grid-cols-2 gap-3 sm:grid-cols-6">
      {Object.entries(COLORS).map(([name, use]) => (
        <li key={name}>
          <div className="h-20 rounded-xl inset-ring inset-ring-ink/15" style={{ background: `var(--color-${name})` }} />
          <p className="mt-1.5 font-medium">{use}</p>
          <p className="text-sm">{values.getPropertyValue(`--color-${name}`)}</p>
        </li>
      ))}
    </ul>
  )
}

createRoot(document.getElementById('root')!).render(<Gallery />)
