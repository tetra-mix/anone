// The introduction, which whoever was just made acts out with a friend, on a little desktop inside the window. All of it is in
// the measure of that desktop, which is 1920 by 1080.
import type { Act } from '../host.ts'
import { FRIEND } from './looks.ts'
import { type Key, along, clamp, during, leap } from './motion.ts'

/** How large that desktop is in the window. */
export const SCALE = 900 / 1920
/** In seconds. At the end everyone stays as they are. */
export const LENGTH = 20.2
const GROUND = 950
/** The top of the window on that desktop. */
const LEDGE = 290

export const CAPTIONS: [from: number, to: number, text: string][] = [
  [2.7, 5.2, '仕事は、あまり得意ではありません。'],
  [5.6, 9.6, 'でも、あなたの日常を眺めて、気になったものを覚えます。'],
  [10.4, 15.6, '友達のanoneと、ときどきおしゃべり。'],
  [16.6, 99, 'その小さな会話から、あなたも誰かのことを、少し知るかもしれません。'],
]
export const LINES: [who: string, from: number, to: number, text: string][] = [
  ['own', 7.0, 8.8, 'ギター？'],
  ['own', 11.4, 13.0, 'ギターの動画、みてた'],
  ['friend', 12.9, 15.3, 'うちの人も、すきだよ'],
  ['own', 14.1, 15.8, 'ほんと？'],
  ['own', 17.4, 99, 'ミオも、ギターすきだって'],
]
/** What happens at one moment. */
const CUES: [who: string, at: number, what: Partial<Act>][] = [
  ['own', 0.15, { lands: 380 }],
  ['own', 1.4, { lands: 330 }],
  ['own', 3.85, { lands: 640 }],
  ['own', 4.25, { plays: 'DoubleBlink' }],
  ['own', 8.95, { plays: 'SlowNod' }],
  ['friend', 11.05, { lands: 420 }],
  ['own', 11.3, { plays: 'DoubleBlink' }],
  ['friend', 11.9, { plays: 'DoubleBlink' }],
  ['friend', 13.05, { plays: 'PerkLittleHop' }],
  ['own', 14.2, { plays: 'PerkLittleHop' }],
  ['friend', 14.85, { plays: 'EyeSmile' }],
  ['own', 15.2, { plays: 'EyeSmile' }],
  ['friend', 15.62, { crouches: true }],
  ['own', 17.25, { plays: 'DoubleBlink' }],
  ['own', 18.9, { plays: 'SlowNod' }],
]

/** One of them, and the ground below. */
export interface Actor {
  act: Act
  ground: number | null
}

const steps = (t: number, ...spans: [number, number][]) => {
  const span = spans.find(([from, to]) => from < t && t < to)
  return span ? Math.abs(Math.sin((t - span[0]) * 9.5)) * clamp((span[1] - t) * 5) * clamp((t - span[0]) * 6) : 0
}

const faceAt = (t: number, ...spans: [number, number, string][]) => spans.find(([from, to]) => from <= t && t < to)?.[2]

/** The one that was made: it climbs on a window, nods off and falls, has a look at what is in the window, and has a talk. */
function own(t: number): Actor {
  const side = along(t, [[9.8, 360], [10.7, 480], [16.2, 480], [17.1, 600]])
  const x = along(t, [[0.85, 1470], [1.4, 1110, 'evenly'], [3.35, 1110], [3.85, 1375, 'out'], [5.65, 1375], [6.25, 1318], [9.8, 1318], [10.8, 705], [16, 705], [17, 960]])
  let y = along(t, [[0.85, GROUND], [1.4, LEDGE, 'evenly'], [3.35, LEDGE], [3.85, GROUND, 'in']])
  y -= leap(t, 0.85, 1.4, 150) + leap(t, 3.35, 3.85, 50) + (steps(t, [5.65, 6.25], [9.8, 10.8], [16, 17]) * 16 * side) / 300
  const yaw: Key[] = [[0.2, 8], [0.6, -22], [1.4, -14], [1.8, 0], [5.2, 0], [5.6, -30], [9.2, -30], [9.5, -20], [9.8, -28], [10.8, 26], [15.9, 26], [16.2, 24], [16.9, 0]]
  return {
    act: {
      who: 'own',
      x,
      y,
      side,
      yaw: along(t, yaw),
      pitch: along(t, [[0.2, 0], [0.65, -10], [1.5, 0], [2, 0], [2.4, 11], [2.65, 5], [3.05, 13], [3.4, 0], [5.3, 0], [5.7, -7], [9.8, 0]]),
      lean: along(t, [[1.9, 0], [2.45, 7], [2.7, 2], [3.1, 13], [3.35, 26], [3.5, 26], [3.85, 0], [5.6, 0], [6.2, -7], [8.8, -7], [9.2, 0], [9.8, 0], [10.1, -9], [10.7, 0], [16, 0], [16.3, 8], [16.9, 0]]),
      lids: along(t, [[1.9, 0], [2.4, 0.75], [2.6, 0.45], [3, 1], [3.4, 1], [3.45, 0]]),
      surprise: during(t, [3.45, 4.2], [13.65, 14.15]),
      smile: during(t, [4.65, 5.25], [14.8, 15.8], [17.8, 99]),
      blush: 0.45 * during(t, [4.4, 5.3], [17.8, 99]),
      face: faceAt(t, [1.55, 1.9, 'proud'], [7.8, 8.9, 'sparkle'], [14.15, 14.8, 'sparkle']),
      stretch: along(t, [[0.62, 1], [0.8, 0.8], [0.85, 1.12], [1.35, 1]]),
    },
    ground: t > 1.1 && t < 3.5 && x < 1200 ? LEDGE : GROUND,
  }
}

function friend(t: number): Actor | null {
  if (t < 10.1 || t > 16.8) return null
  return {
    act: {
      who: 'friend',
      look: FRIEND,
      x: along(t, [[10.2, 2200], [11.05, 1215, 'evenly'], [15.85, 1215], [16.65, 2200, 'evenly']]),
      y: GROUND - leap(t, 10.2, 11.05, 230) - leap(t, 15.85, 16.65, 230),
      side: 480,
      yaw: along(t, [[15.6, -28], [15.9, 30]]),
      lean: along(t, [[10.8, -9], [11.1, 0], [15.85, 0], [16.1, 9]]),
      smile: during(t, [13.2, 14], [14.8, 16.8]),
      face: faceAt(t, [11.9, 12.8, 'sparkle']),
    },
    ground: GROUND,
  }
}

/** The glass that it holds before its eye. */
function glass(t: number, { x = 0, y = 0, side = 0 }: Act): Actor | null {
  const size = along(t, [[6.25, 0], [6.55, 1, 'over'], [8.85, 1], [9.05, 0]])
  if (size < 0.02) return null
  const [unit, sway] = [side / 166, Math.sin(t * 2.6) * 2]
  return { act: { who: 'glass', thing: 'magnifier', x: x - 27 * unit + sway, y: y - 3 * unit, side: 78 * unit * size, yaw: -14, lean: sway - 12 }, ground: null }
}

/** Who is there at `t`, from the back to the front, and what has happened to them since `before`. */
export function actorsAt(t: number, before: number): Actor[] {
  const at = Math.min(t, LENGTH)
  const me = own(at)
  const all = [friend(at), me, glass(at, me.act)].filter((actor) => actor !== null)
  for (const [who, when, what] of CUES) {
    const actor = when > before && when <= t ? all.find(({ act }) => act.who === who) : undefined
    if (actor) Object.assign(actor.act, what)
  }
  return all
}
