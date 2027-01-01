import type { ComponentProps } from 'react'
import { type Tail, useFittingWindow } from './BubbleView.tsx'
import { type Gift, host, useAction, useHost } from './host.ts'
import { Problem } from './ui.tsx'

const never = () => new Promise<never>(() => {})

/** Beside the mascot on the desktop, when it has come by something. */
export function GiftView() {
  const gift = useHost('gift', host.gift)
  const tail = useHost<Tail>('tail', never)
  return <GiftBubble gift={gift} tail={tail} />
}

export function GiftBubble({ gift, tail }: { gift: Gift | null; tail: Tail | null }) {
  const box = useFittingWindow()
  return (
    <div ref={box} onPointerEnter={() => void host.reachForGift()} className={`bubble bubble-${tail?.side ?? 'right'}`} style={{ '--at': `${tail?.at ?? 0}px` } as React.CSSProperties}>
      {gift && <News key={gift.id} gift={gift} />}
    </div>
  )
}

/** Both have to fit beside the picture, in a window of 300. */
const Small = ({ primary, ...props }: ComponentProps<'button'> & { primary?: boolean }) => (
  <button
    type="button"
    className={`min-h-9 rounded-full px-3.5 text-sm font-semibold whitespace-nowrap transition active:scale-96 disabled:opacity-45 motion-reduce:transition-none ${primary ? 'bg-ink text-paper hover:bg-ink/85' : 'bg-quiet hover:bg-line'}`}
    {...props}
  />
)

/** What it says of it, with a picture, and whether the person would like to see it on the mascot. */
export function News({ gift }: { gift: Gift }) {
  const { busy, error, run } = useAction()
  const answer = (tries: boolean) => () => run(() => host.answerGift(gift.id, tries))
  return (
    <div role="status" className="flex items-center gap-3 py-1">
      <img src={`${import.meta.env.BASE_URL}parts/${gift.id}.png`} alt="" width={72} height={72} className="shrink-0 rounded-2xl bg-field" />
      <div className="min-w-0 space-y-2.5">
        <p className="text-[15px] leading-snug font-semibold break-words">{gift.says}</p>
        <div className="flex gap-1.5">
          <Small primary disabled={busy} onClick={answer(true)}>
            つけてみる
          </Small>
          <Small disabled={busy} onClick={answer(false)}>
            あとで
          </Small>
        </div>
        <Problem text={error} />
      </div>
    </div>
  )
}
