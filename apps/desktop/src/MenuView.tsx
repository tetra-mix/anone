import { Getting, useUpdate } from './AboutView.tsx'
import { Beside, type Tail, useTail } from './Beside.tsx'
import { type Choice, type Menu, type Snapshot, type Update, host, useAction, useHost } from './host.ts'
import { Name, Problem, Toggle, useEscape } from './ui.tsx'

const close = () => void host.close()

/** What a right click on a mascot brings up, or on what the own one has left here. That of a guest has only what is done with this guest. */
export function MenuView() {
  const snapshot = useHost('snapshot', host.snapshot)
  const menu = useHost('menu', host.menu)
  const update = useUpdate()
  const tail = useTail()
  useEscape(close)
  return <MenuBubble snapshot={snapshot} menu={menu} update={update} tail={tail} />
}

const ROAMS = { roams_never: '動かない', roams_sometimes: 'ときどき', roams_often: 'よく動く' }
const QUIET = { may_talk: 'オフ', quiet_hour: '1時間', quiet_today: '今日だけ' }

export function MenuBubble({ snapshot, menu, update, tail }: { snapshot: Snapshot | null; menu: Menu | null; update: Update | null; tail: Tail | null }) {
  const state = snapshot?.state
  const visits = state?.visits.filter((visit) => visit.state === 'active') ?? []
  const guest = visits.find((visit) => visit.hostId === state?.me.userId)
  const away = visits.find((visit) => visit.ownerId === state?.me.userId)
  const isGuest = Boolean(guest && guest.mascotId === menu?.mascot)
  const rests = Boolean(state?.me.restUntil && Date.now() < state.me.restUntil)

  // Whatever leads somewhere else is the end of the menu. A switch is not.
  const go = (id: Choice) => () => void host.choose(id).then(host.close)
  const set = (id: Choice) => () => void host.choose(id)

  return (
    <Beside tail={tail}>
      {state && menu && (
        <div ref={focus} tabIndex={-1} role="group" aria-label="メニュー" className="outline-0! -mr-1 -ml-2 space-y-2.5 py-1" onKeyDown={walk}>
          <p className="flex items-baseline gap-2 px-1 text-[15px] font-bold">
            <span className="min-w-0 truncate">
              <Name guest={isGuest}>{isGuest && guest ? `${guest.ownerName}の${guest.mascotName}` : state.me.mascotName}</Name>
            </span>
            {!menu.mascot && <span className="shrink-0 text-xs font-medium text-sub">おでかけ中</span>}
          </p>

          <div className="flex gap-2">
            {menu.mascot && (
              <Tile icon="M5 5h14a2 2 0 0 1 2 2v8a2 2 0 0 1-2 2h-7l-4.5 3.5V17H5a2 2 0 0 1-2-2V7a2 2 0 0 1 2-2Z" onClick={go(isGuest ? 'talk_to_guest' : 'talk_to_own')}>
                話す
              </Tile>
            )}
            {!isGuest && (
              <>
                <Tile icon="M12 6.5C10 5 7 4.5 3.5 4.5v13C7 17.5 10 18 12 19.5c2-1.5 5-2 8.5-2v-13C17 4.5 14 5 12 6.5Zm0 0v13" onClick={go('diary')}>
                  日記
                </Tile>
                <Tile icon="M3.5 11 12 4l8.5 7M6 9.5V19a1 1 0 0 0 1 1h10a1 1 0 0 0 1-1V9.5M10 20v-5h4v5" onClick={go('home')}>
                  家
                </Tile>
              </>
            )}
          </div>

          {!isGuest && away && away.called !== 'coming' && <Wide onClick={go('call')}>そろそろ帰っておいで</Wide>}
          {guest && <Wide onClick={go('dismiss')}>{guest.mascotName}を帰してあげる</Wide>}

          {!isGuest && (
            <>
              <div data-panel className="divide-y divide-line rounded-2xl bg-panel px-3">
                <Choose label="話しかけない" all={QUIET} now={menu.quiet ? `quiet_${menu.quiet}` : 'may_talk'} choose={host.choose} />
                <Choose label="動き" all={ROAMS} now={`roams_${menu.roams}`} choose={host.choose} />
                {menu.watches !== null && <Setting label="アプリの画面を見る" on={menu.watches} onClick={set('watch')} />}
                {/* Before there is a friend, nobody comes anyway. */}
                {(state.friends.length > 0 || rests) && <Setting label="友達が来ないようにする" hint="朝4時まで、誰も遊びに来ません" on={rests} onClick={set('rest')} />}
              </div>

              {update?.next && <ToUpdate update={update} />}

              <div className="flex justify-between">
                <Small onClick={go('hide')}>画面から隠す</Small>
                <Small onClick={go('quit')}>終了</Small>
              </div>
            </>
          )}
        </div>
      )}
    </Beside>
  )
}

/** So that the keys are heard before anything in it has been chosen. */
const focus = (menu: HTMLElement | null) => menu?.focus({ preventScroll: true })

/** The arrow keys go from one thing to the next, as in the menus of the system. */
function walk(e: React.KeyboardEvent<HTMLElement>) {
  const step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key]
  if (!step) return
  e.preventDefault()
  const all = [...e.currentTarget.querySelectorAll('button')]
  const now = all.indexOf(document.activeElement as HTMLButtonElement)
  all.at(now < 0 ? (step > 0 ? 0 : -1) : (now + step) % all.length)?.focus()
}

const Tile = ({ icon, children, onClick }: { icon: string; children: string; onClick: () => void }) => (
  <button
    type="button"
    className="flex min-h-[68px] flex-1 flex-col items-center justify-center gap-1 rounded-2xl bg-quiet text-[13px] font-semibold transition hover:bg-ink hover:text-paper active:scale-96 motion-reduce:transition-none"
    onClick={onClick}
  >
    <svg aria-hidden width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d={icon} />
    </svg>
    {children}
  </button>
)

const Wide = ({ children, primary, ...props }: { children: React.ReactNode; primary?: boolean; disabled?: boolean; onClick: () => void }) => (
  <button
    type="button"
    className={`block min-h-10 w-full truncate rounded-full px-4 text-[13px] font-semibold transition active:scale-98 disabled:opacity-45 motion-reduce:transition-none ${primary ? 'bg-ink text-paper hover:bg-ink/85' : 'bg-quiet hover:bg-line'}`}
    {...props}
  >
    {children}
  </button>
)

/** The app ends with it, so the menu stays until then and shows how far it is. */
function ToUpdate({ update }: { update: Update }) {
  const { busy, error, run } = useAction()
  return (
    <>
      {update.getting === null ? (
        <Wide primary disabled={busy} onClick={() => run(host.installUpdate)}>
          v{update.next} に更新して開き直す
        </Wide>
      ) : (
        <div className="flex min-h-10 flex-col justify-center px-1">
          <Getting part={update.getting} />
        </div>
      )}
      <Problem text={error} />
    </>
  )
}

const Choose = <T extends Choice>({ label, all, now, choose }: { label: string; all: Record<T, string>; now: T; choose: (id: T) => Promise<void> }) => (
  <div role="group" aria-label={label} className="flex min-h-11 items-center justify-between gap-2">
    <span className="text-[13px] font-semibold whitespace-nowrap">{label}</span>
    <div className="flex rounded-full bg-line p-0.5">
      {(Object.entries(all) as [T, string][]).map(([id, name]) => (
        <button
          key={id}
          type="button"
          aria-pressed={now === id}
          className="min-h-7 rounded-full px-2 text-xs font-semibold whitespace-nowrap transition-colors aria-pressed:bg-ink aria-pressed:text-paper motion-reduce:transition-none"
          onClick={() => void choose(id)}
        >
          {name}
        </button>
      ))}
    </div>
  </div>
)

const Setting = ({ label, hint, on, onClick }: { label: string; hint?: string; on: boolean; onClick: () => void }) => (
  <div className="flex min-h-11 items-center justify-between gap-2">
    <p className="text-[13px] leading-tight font-semibold">
      {label}
      {hint && <span className="mt-0.5 block text-[11px] font-medium text-sub">{hint}</span>}
    </p>
    <div className="origin-right scale-75">
      <Toggle on={on} aria-label={label} onClick={onClick} />
    </div>
  </div>
)

const Small = (props: { children: string; onClick: () => void }) => (
  <button type="button" className="min-h-7 rounded-full px-2 text-xs font-medium text-sub transition-colors hover:text-ink" {...props} />
)
