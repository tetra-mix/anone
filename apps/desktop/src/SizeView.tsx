import { host } from './host.ts'
import { Card, Link } from './ui.tsx'

/** From the smallest to the largest, in percent. See size.rs in crates/stage. */
const [SMALLEST, LARGEST, STEP] = [60, 160, 5]
/** How wide the square is on the desktop that a mascot is drawn in, see artist.rs there. */
const SIDE = 166

/** How wide it is in the window of the home when it is as large there as on the desktop. */
export const sideOf = (size: number) => SIDE * size

/** How large the mascots are on the desktop. `isSeen`: someone at the left of it shows that meanwhile. */
export function SizeView({ size, isSeen, change }: { size: number; isSeen: boolean; change: (size: number) => void }) {
  const percent = Math.round(size * 100)
  const set = (percent: number) => {
    change(percent / 100)
    void host.setMascotSize(percent / 100)
  }
  return (
    <>
      <Card>
        <div className="flex items-center gap-3.5">
          <span aria-hidden className="text-[13px] text-sub">小</span>
          <input
            type="range"
            aria-label="デスクトップでの大きさ"
            aria-valuetext={`${percent}%`}
            className="h-8 min-w-0 grow cursor-pointer"
            min={SMALLEST}
            max={LARGEST}
            step={STEP}
            value={percent}
            onChange={(e) => set(e.target.valueAsNumber)}
          />
          <span aria-hidden className="text-[13px] text-sub">大</span>
          <output className="w-12 text-right font-semibold tabular-nums">{percent}%</output>
        </div>
      </Card>
      <div className="flex min-h-8 items-center justify-between gap-4 px-1">
        <p className="text-[13px] text-sub">{isSeen ? '左に見えているのが、デスクトップでの大きさです。' : 'デスクトップでの大きさです。'}</p>
        {percent !== 100 && (
          <Link className="shrink-0" onClick={() => set(100)}>
            元に戻す
          </Link>
        )}
      </div>
    </>
  )
}
