// How one makes friends, and where the mascot goes to see them. The first day and the home show the same pages; each has its own way
// to put the mascots on them, and its own things to press below.
import { type RefObject, useEffect, useRef, useState } from 'react'
import { host, useAction } from './host.ts'
import type { FacePlace } from './setup/faces.ts'
import { Big, Heading, Middle, Text, Up } from './setup/pieces.tsx'
import { SwitchRow } from './Switch.tsx'
import { Button, Problem, Rows } from './ui.tsx'

/** Where the feet of the own mascot are on these pages, and how wide the square is that it is drawn in. */
type Place = [x: number, y: number, side: number]
export const ADDS: Place = [350, 268, 250]
export const TELLS: Place = [450, 190, 190]
export const CODES: Place = [365, 222, 210]
export const HOUSES: Place = [450, 178, 170]
/** Where a friend comes out of the house. */
export const DOOR: Place = [545, 222, 190]

/** The house of a friend, which the mascot would like to see. */
function FriendsHouse({ center, bottom, width }: { center: number; bottom: number; width: number }) {
  return (
    <svg
      aria-hidden
      viewBox="0 0 120 110"
      className="setup-up pointer-events-none absolute"
      style={{ left: center - width / 2, top: bottom - width * 0.92, width, height: width * 0.92 }}
    >
      <path fill="#ff9e86" d="M60 6 6 52h12v52h84V52h12z" />
      <path className="fill-paper" d="M46 104V70a14 14 0 0 1 28 0v34z" />
    </svg>
  )
}

export const AddFriend = ({ invite, enter }: { invite: () => void; enter: () => void }) => (
  <>
    <FriendsHouse center={555} bottom={268} width={150} />
    <Middle top={304}>
      <Heading size={38}>友達を追加する</Heading>
      <Text size={18}>anoneは友達のおうちに遊びに行くことができます。</Text>
      <div className="mt-7 flex gap-3">
        <Big onClick={invite}>友達を招待する</Big>
        <Big soft onClick={enter}>
          招待コードを入力
        </Big>
      </div>
    </Middle>
  </>
)

const ASK_EVERY = 30_000

/** Which friends have their app open, for as long as someone `looks`. null: that is not known. */
export function useOnline(looks: boolean): string[] | null {
  const [online, setOnline] = useState<string[] | null>(null)
  useEffect(() => {
    if (!looks) return
    let live = true
    const ask = async () => {
      if (document.hidden) return
      const now = await host.friendsOnline().catch(() => null)
      if (live) setOnline(now)
    }
    void ask()
    const timer = setInterval(() => void ask(), ASK_EVERY)
    document.addEventListener('visibilitychange', ask)
    return () => {
      live = false
      clearInterval(timer)
      document.removeEventListener('visibilitychange', ask)
      // By the next time it is old.
      setOnline(null)
    }
  }, [looks])
  return online
}

export const Presence = ({ isOnline }: { isOnline: boolean }) => (
  <span className="inline-flex items-center gap-1.5">
    <span aria-hidden className={`size-2 rounded-full ${isOnline ? 'bg-online' : 'bg-edge'}`} />
    {isOnline ? 'オンライン' : 'オフライン'}
  </span>
)

/** What everyone reads once before the first friend. */
export const TellsFriends = () => (
  <Middle top={212}>
    <Heading size={34}>日記のことを、友達に話します</Heading>
    <Text size={16}>
      見たことや話したことを日記につけて、友達とその子に話します。
      <br />
      話してほしくない文は、日記で押して「友達に話さない」を選べます。
    </Text>
    <div className="setup-page mt-5.5 w-118 rounded-2xl px-7.5 py-3 text-left text-[17px] leading-[2.1] font-medium">
      <p>
        <span className="setup-line">ギターの動画を、ずっと見ていた。</span>
      </p>
      <p className="flex justify-between">
        <span className="setup-line">
          <span className="setup-mark">きょうは、ちょっと疲れたらしい。</span>
        </span>
        <span className="setup-kept text-sm leading-[2.5] font-semibold text-sub">友達に話さない</span>
      </p>
      <p>
        <span className="setup-line">夜は、映画の話をした。</span>
      </p>
    </div>
  </Middle>
)

type Invite = Awaited<ReturnType<typeof host.createInvite>>

/** The code for a friend. It is the same one for as long as it can be used. */
export function useInvite() {
  const [invite, setInvite] = useState<Invite | null>(null)
  const { busy, error, run } = useAction()
  const given = invite && Date.now() < invite.expiresAt ? invite : null
  const makes = useRef(false)
  const make = async () => {
    if (given || makes.current) return
    makes.current = true
    await run(async () => setInvite(await host.createInvite()))
    makes.current = false
  }
  return { invite: given, busy, error, make, renew: () => setInvite(null) }
}

export function InviteCode({ invites: { invite, error, make }, copied }: { invites: ReturnType<typeof useInvite>; copied: () => void }) {
  useEffect(() => void make(), [])
  const [isCopied, setCopied] = useState(false)
  const field = useRef<HTMLInputElement>(null)
  const copy = async () => {
    // Not every web view lets a page write there by itself.
    await navigator.clipboard.writeText(invite!.code).catch(() => {
      field.current!.select()
      if (!document.execCommand('copy')) throw new Error('it stays selected, to be copied by hand')
    })
    setCopied(true)
    copied()
  }
  return (
    <>
      <FriendsHouse center={545} bottom={222} width={118} />
      <Middle top={246}>
        <Heading size={36}>友達を招待する</Heading>
        <Text size={16}>このコードを友達に送ってください。1人だけ、24時間使えます。</Text>
        <div className="mt-5 flex items-center gap-2.5">
          <input
            ref={field}
            readOnly
            aria-label="招待コード"
            value={invite?.code ?? 'コードを作っています…'}
            onFocus={(e) => e.target.select()}
            className={`h-13.5 w-65 rounded-[18px] bg-field px-5 text-center font-medium select-text ${invite ? 'text-[26px] tracking-[0.06em]' : 'text-[17px]'}`}
          />
          <Big className="min-w-37.5" disabled={!invite} onClick={() => void copy().catch(() => {})}>
            <span aria-live="polite">{isCopied ? 'コピーしました' : 'コピー'}</span>
          </Big>
        </div>
        <Sudden />
        <div className="mt-3">
          <Problem text={error} />
        </div>
      </Middle>
    </>
  )
}

/** `befriended`: the code was right, and there is a new friend. */
export function EnterCode({ redeem, befriended }: { redeem: (code: string) => Promise<void>; befriended: () => void }) {
  const [code, setCode] = useState('')
  const [isDone, setDone] = useState(false)
  const { busy, error, run } = useAction()
  return (
    <>
      <FriendsHouse center={545} bottom={222} width={118} />
      <Middle top={246}>
        <Heading size={36}>招待コードを入力</Heading>
        <Text size={16}>友達から届いたコードを入れてください。</Text>
        <form
          className="mt-4.5 flex gap-2.5"
          onSubmit={async (e) => {
            e.preventDefault()
            if (!(await run(() => redeem(code.trim())))) return
            setDone(true)
            befriended()
          }}
        >
          <input
            autoFocus
            required
            aria-label="招待コード"
            placeholder="友達から届いたコード"
            maxLength={200}
            autoComplete="off"
            value={code}
            onChange={(e) => setCode(e.target.value)}
            // The codes of the first release are longer, and there it matters which letters are small.
            className={`h-13.5 w-65 rounded-[18px] bg-field px-5 text-center font-medium select-text placeholder:text-sub ${code && code.trim().length < 12 ? 'text-[26px] tracking-[0.06em] uppercase' : 'text-[17px]'}`}
          />
          <Big type="submit" className="min-w-37.5" disabled={busy || isDone || !code.trim()}>
            友達になる
          </Big>
        </form>
        <Sudden />
        <div className="mt-3">
          <Problem text={error} />
        </div>
      </Middle>
    </>
  )
}

/** What one should know before the first friend comes. */
const Sudden = () => <p className="mt-4 text-[13px] text-sub">友達の子は、突然遊びに来ます。</p>

/** A friend's home, as the list shows it. */
export interface FriendsHome {
  id: string
  person: string
  mascot: string
  /** Their app is open. Not there: that is not known. */
  isOnline?: boolean
}

interface HousesProps {
  homes: FriendsHome[]
  /** The mascot also goes when it feels like it. Its person can send it either way. None: that is not for this PC to say. */
  byItself: boolean | null
  /** Or else what it does there already. */
  canGo: (id: string) => boolean | string
  go: (id: string) => Promise<void>
  /** That it is out, when nobody can be sent anywhere. */
  isOut?: string
  open?: (id: string) => void
  scroller: RefObject<HTMLDivElement | null>
  /** How far above the lower edge it all ends. The list is as long as there is room, and the rest of it can be scrolled to. */
  bottom: number
  more?: React.ReactNode
}

export function Houses({ homes, byItself, canGo, go, isOut, open, scroller, bottom, more }: HousesProps) {
  const { busy, error, code, run } = useAction()
  const whoDecides = byItself ? '行き先を、あなたが選ぶこともできます。' : '行き先は、あなたが決めます。'
  const note = byItself === null ? '' : (isOut ?? whoDecides)
  return (
    <>
      <div className="absolute inset-x-15 flex flex-col items-center text-center" style={{ top: 194, bottom }}>
        <Up>
          <Heading size={36}>{byItself === false ? 'どこへ遊びに行く？' : '友達のおうち'}</Heading>
        </Up>
        <Up i={1}>
          <div className="mt-4 w-150 text-left">
            {byItself !== null && (
              <Rows>
                <SwitchRow label="自分で遊びに行く" hint="気が向いたら、行き先を決めて出かけます。" on={byItself} change={host.setGoesByItself} />
              </Rows>
            )}
          </div>
        </Up>
        <div ref={scroller} className="setup-up mt-3 min-h-0 w-150 overflow-y-auto rounded-[20px] text-left" style={{ '--i': 2 } as React.CSSProperties}>
          <Rows>
            {homes.map(({ id, person, mascot, isOnline }) => {
              const goes = canGo(id)
              return (
                <div key={id} className="flex items-center gap-4 py-2!">
                  <span data-face={id} className="size-13 shrink-0" />
                  <div className="min-w-0 grow">
                    <p className="truncate text-[17px] font-semibold">
                      {open ? (
                        <button type="button" className="hover:underline" title={`${mascot}を見る`} onClick={() => open(id)}>
                          {person}のおうち
                        </button>
                      ) : (
                        `${person}のおうち`
                      )}
                    </p>
                    <p className="truncate text-sm text-sub">
                      {isOnline !== undefined && (
                        <span className="mr-3">
                          <Presence isOnline={isOnline} />
                        </span>
                      )}
                      {mascot}
                    </p>
                  </div>
                  {byItself !== null && (
                    <Button primary disabled={busy || goes !== true || isOnline === false} onClick={() => run(() => go(id))}>
                      {typeof goes === 'string' ? goes : '遊びに行く'}
                    </Button>
                  )}
                </div>
              )
            })}
          </Rows>
        </div>
        <Up i={3}>
          <div className={`mt-3 flex w-150 items-center gap-4 ${more ? 'justify-between' : 'justify-center'}`}>
            <p className="text-sub">{note}</p>
            {more}
          </div>
        </Up>
        <div className="mt-2">
          {/* Why, it is not told either. */}
          <Problem text={code === 'UNAVAILABLE' ? 'いまは遊びに行けません。あとでもう一度どうぞ' : error} />
        </div>
      </div>
    </>
  )
}

/** Where it is in the window once it has come to rest. Unlike its rectangle, this leaves out how far an animation has moved it. */
function restOf(element: HTMLElement) {
  let [left, top] = [0, 0]
  for (let at: Element | null = element; at instanceof HTMLElement; at = at.offsetParent) {
    left += at.offsetLeft
    top += at.offsetTop
  }
  return { left, top }
}

/** Where the faces in a list are to be drawn. The page only leaves room for them. Those that are scrolled away are not among them,
 * and of those at an edge only the part in the list is to be seen. */
export function useFaces(scroller: RefObject<HTMLDivElement | null>, key: unknown): FacePlace[] {
  const [faces, setFaces] = useState<FacePlace[]>([])
  useEffect(() => {
    const list = scroller.current
    if (!list) return setFaces([])
    const look = () => {
      const upper = restOf(list).top
      const lower = upper + list.offsetHeight
      const next = [...list.querySelectorAll<HTMLElement>('[data-face]')].flatMap((element): FacePlace[] => {
        const rest = restOf(element)
        const top = rest.top - list.scrollTop
        const { offsetWidth: width, offsetHeight: height } = element
        const isSeen = top + height > upper && top < lower
        return isSeen ? [{ id: element.dataset.face!, at: [rest.left + width / 2, top + height - 2, 74], within: [upper, lower] }] : []
      })
      setFaces((before) => (JSON.stringify(before) === JSON.stringify(next) ? before : next))
    }
    look()
    // The list moves when it or anything beside it gets another size, and its rows when what is in it does.
    const sizes = new ResizeObserver(look)
    for (const element of [...list.parentElement!.children, ...list.children]) sizes.observe(element)
    list.addEventListener('scroll', look)
    return () => {
      sizes.disconnect()
      list.removeEventListener('scroll', look)
    }
  }, [scroller, key])
  return faces
}
