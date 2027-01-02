import type { ComponentProps } from 'react'
import { Getting, useUpdate } from './AboutView.tsx'
import { Beside, type Tail, useTail } from './Beside.tsx'
import { type Gift, type Update, host, useAction, useHost } from './host.ts'
import { Problem } from './ui.tsx'

/** Beside the mascot on the desktop, when it has come by something, or when there is a newer version of the app. */
export function GiftView() {
  const gift = useHost('gift', host.gift)
  const update = useUpdate()
  const tail = useTail()
  return <GiftBubble gift={gift} update={update} tail={tail} />
}

export function GiftBubble({ gift, update, tail }: { gift: Gift | null; update: Update | null; tail: Tail | null }) {
  return (
    <Beside tail={tail} onPointerEnter={() => void host.reachForGift()}>
      {/* One after the other. What the person is about to answer stays where it is. */}
      {gift ? <News key={gift.id} gift={gift} /> : update?.tells && <NewVersion update={update} />}
    </Beside>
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

/** That the app can change to a newer version, for whoever does not open the home. */
function NewVersion({ update }: { update: Update }) {
  const { busy, error, run } = useAction()
  return (
    <div role="status" className="space-y-2.5 py-1">
      <div>
        <p className="text-[15px] leading-snug font-semibold">新しい版があります</p>
        <p className="mt-0.5 text-xs text-sub">{update.next}に更新できます。記憶と日記は残ります。</p>
      </div>
      {update.getting === null ? (
        <div className="flex gap-1.5">
          <Small primary disabled={busy} onClick={() => run(host.installUpdate)}>
            更新して開き直す
          </Small>
          <Small disabled={busy} onClick={() => run(host.putOffUpdate)}>
            あとで
          </Small>
        </div>
      ) : (
        <Getting part={update.getting} />
      )}
      <Problem text={error} />
    </div>
  )
}
