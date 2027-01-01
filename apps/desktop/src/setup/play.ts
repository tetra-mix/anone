// The introduction, which whoever was just made acts out, partly with a friend. Each scene begins when the person asks for it,
// and then goes round until they ask for the next. All of it is in the measure of a picture that is 1920 wide.
import type { Act } from '../host.ts'
import { FRIEND } from './looks.ts'
import { along, clamp, during, leap } from './motion.ts'

/** How large that picture is in the window. */
export const SCALE = 900 / 1920
export const GROUND = 950
/** The top of the window that it works and looks at, see `.setup-film`. */
const LEDGE = 290

/** One of them, and the ground below. */
export interface Actor {
  act: Act
  ground: number | null
}

interface Part {
  text: string
  /** It begins at 0, and goes round between these two. They look the same. */
  round: [from: number, to: number]
  /** The moment to show to those who do not want things to move. */
  rests: number
  /** What there is in the window on the page. */
  film?: 'work' | 'guitar'
  actors(t: number): (Actor | null)[]
  lines: [who: string, from: number, to: number, text: string][]
  /** What happens at one moment. */
  cues: [who: string, at: number, what: Partial<Act>][]
}

const steps = (t: number, ...spans: [number, number][]) => {
  const span = spans.find(([from, to]) => from < t && t < to)
  return span ? Math.abs(Math.sin((t - span[0]) * 9.5)) * clamp((span[1] - t) * 5) * clamp((t - span[0]) * 6) : 0
}
/** From side to side, from `from` to `to`. */
const sway = (t: number, from: number, to: number, speed: number) => Math.sin((t - from) * speed) * clamp((t - from) * 3) * clamp((to - t) * 3)
const faceAt = (t: number, ...spans: [number, number, string][]) => spans.find(([from, to]) => from <= t && t < to)?.[2]

/** It climbs on the window and types, nods off on the keys, falls, and is sorry. */
function worker(t: number): Actor {
  const x = along(t, [[1.15, 1400], [1.75, 1060, 'evenly'], [6.3, 1060], [6.85, 1400, 'out']])
  let y = along(t, [[1.15, GROUND], [1.75, LEDGE, 'evenly'], [6.3, LEDGE], [6.85, GROUND, 'in']])
  y -= leap(t, 1.15, 1.75, 170) + leap(t, 6.3, 6.85, 60) + Math.abs(sway(t, 2.5, 4.5, 11)) * 9
  return {
    act: {
      who: 'own',
      x,
      y,
      side: 380,
      yaw: along(t, [[0.7, -20], [1.75, -16], [2.1, 0], [2.4, -14], [4.6, -14], [5, 0], [7.9, 0], [8.2, 14], [8.6, 14], [8.9, 0], [9.2, 0], [9.6, -20]]),
      pitch: along(t, [[0.7, -6], [1.15, -10], [1.75, 0], [2.2, 0], [2.5, 12], [4.6, 12], [4.9, 5], [5.3, 13], [5.45, 7], [5.8, 15], [6.3, 0], [7.2, 0], [7.5, 9], [8.6, 9], [9.1, 0], [9.6, -6]]),
      lean: along(t, [[1.9, 0], [4.6, 0], [5.3, 8], [5.5, 3], [5.9, 14], [6.15, 28], [6.35, 28], [6.85, 0], [7.4, 0], [7.8, -7], [8.7, -7], [9.1, 0]]) + 4 * sway(t, 2.5, 4.5, 5.5),
      lids: along(t, [[4.5, 0], [5.2, 0.75], [5.4, 0.4], [5.8, 1], [6.25, 1], [6.3, 0]]),
      surprise: during(t, [6.3, 7.25]),
      smile: during(t, [7.8, 8.9]),
      blush: 0.5 * during(t, [7.3, 9]),
      face: faceAt(t, [1.9, 2.4, 'proud']),
      stretch: along(t, [[0.85, 1], [1.05, 0.8], [1.15, 1.13], [1.7, 1], [9.6, 1]]),
    },
    ground: t > 1.5 && t < 6.45 ? LEDGE : GROUND,
  }
}

/** It looks at what someone watches, through its glass, and is taken by it. */
function watcher(t: number): Actor {
  const dances = sway(t, 6.3, 8.9, 6.6)
  return {
    act: {
      who: 'own',
      x: 1330 + 22 * dances,
      y: GROUND - 26 * Math.abs(dances) - steps(t, [0.1, 0.7]) * 18,
      side: 400,
      yaw: along(t, [[0.7, -30], [4, -30], [4.35, 0], [5.9, 0], [6.2, -26], [8.9, -26], [9.2, -30]]),
      pitch: along(t, [[0.7, -7], [2.6, -7], [2.9, -12], [3.9, -7], [4.3, 0], [5.9, 0], [6.2, -7]]),
      lean: along(t, [[0.7, 0], [1.3, -8], [3.7, -8], [4.1, 0]]) + 9 * dances,
      smile: during(t, [4.5, 5.9], [6.9, 8.8]),
      blush: 0.45 * during(t, [4.5, 8.8]),
      face: faceAt(t, [2.5, 3.9, 'sparkle']),
    },
    ground: GROUND,
  }
}

/** The glass that it holds before its eye. */
function glass(t: number, { x = 0, y = 0, side = 0 }: Act): Actor | null {
  const size = along(t, [[0.9, 0], [1.25, 1, 'over'], [3.75, 1], [3.95, 0]])
  if (size < 0.02) return null
  const [unit, moves] = [side / 166, Math.sin(t * 2.6) * 2]
  return { act: { who: 'glass', thing: 'magnifier', x: x - 27 * unit + moves, y: y - 3 * unit, side: 78 * unit * size, yaw: -14, lean: moves - 12 }, ground: null }
}

/** Its side of the talk. */
function talker(t: number): Actor {
  const laughs = Math.abs(sway(t, 7.1, 8.3, 7.5))
  return {
    act: {
      who: 'own',
      x: 690,
      y: GROUND - 24 * laughs,
      side: 520,
      yaw: along(t, [[0.7, 24], [8.6, 24], [9, 10], [9.6, 10], [10, 24]]),
      pitch: along(t, [[2, 0], [2.3, -4], [3.7, 0]]),
      lean: along(t, [[1.9, 0], [2.3, 5], [3.7, 5], [4, 0], [5.3, 0], [5.6, 7], [6.9, 7], [7.1, 0]]),
      surprise: during(t, [4.75, 5.25]),
      smile: during(t, [6.9, 8.6]),
      blush: 0.45 * during(t, [6.2, 8.8]),
      face: faceAt(t, [5.25, 6.6, 'sparkle']),
    },
    ground: GROUND,
  }
}

function friend(t: number): Actor | null {
  if (t < 0.4) return null
  const laughs = Math.abs(sway(t, 7.3, 8.5, 7.5))
  return {
    act: {
      who: 'friend',
      look: FRIEND,
      x: along(t, [[0.4, 2200], [1.25, 1230, 'evenly']]),
      y: GROUND - leap(t, 0.4, 1.25, 230) - 24 * laughs,
      side: 520,
      yaw: along(t, [[2, -24], [8.8, -24], [9.1, -6], [9.7, -6], [10.1, -24]]),
      lean: along(t, [[0.9, -9], [1.3, 0], [3.9, 0], [4.2, -6], [5.8, -6], [6.1, 0]]),
      pitch: along(t, [[2.3, 0], [2.6, 7], [2.8, 0], [3, 7], [3.2, 0]]),
      smile: during(t, [4, 5], [6.4, 8.8]),
      blush: 0.4 * during(t, [6.4, 8.8]),
      face: faceAt(t, [2.5, 3.9, 'sparkle']),
    },
    ground: GROUND,
  }
}

/** It is back with the person, and has something to tell. */
function teller(t: number): Actor {
  return {
    act: {
      who: 'own',
      x: 960,
      y: GROUND - leap(t, 1.05, 1.4, 46) - leap(t, 5.2, 5.55, 60) - leap(t, 5.6, 5.9, 34),
      side: 740,
      yaw: along(t, [[1, 0], [1.9, 0], [2.2, -9], [3.1, -9], [3.5, 9], [4.4, 9], [4.8, 0], [6.6, 0], [7, 26], [7.9, 26], [8.3, 0]]),
      pitch: along(t, [[2, 0], [2.3, 4], [2.8, 0], [3.3, 4], [3.8, 0], [6.6, 0], [7, -5], [7.9, -5], [8.3, 0]]),
      lean: along(t, [[1.9, 0], [2.3, -5], [3.1, -5], [3.5, 5], [4.4, 5], [4.8, 0]]),
      smile: during(t, [1.3, 2], [4.6, 6.5]),
      blush: 0.45 * during(t, [1.3, 6.5]),
      face: faceAt(t, [2.3, 4.4, 'sparkle']),
    },
    ground: GROUND,
  }
}

export const PARTS: Part[] = [
  {
    text: '仕事は、あまり得意ではありません。',
    round: [0.7, 9.7],
    rests: 8.3,
    film: 'work',
    actors: (t) => [worker(t)],
    lines: [
      ['own', 7.7, 9.0, 'えへへ'],
    ],
    cues: [
      ['own', 1.75, { lands: 330 }],
      ['own', 6.85, { lands: 660 }],
      ['own', 7.35, { plays: 'DoubleBlink' }],
    ],
  },
  {
    text: 'でも、あなたの日常を眺めて、気になったものを覚えます。',
    round: [0.8, 9.3],
    rests: 2.4,
    film: 'guitar',
    actors: (t) => {
      const me = watcher(t)
      return [me, glass(t, me.act)]
    },
    lines: [
      ['own', 1.7, 3.6, 'ギター？'],
      ['own', 4.5, 6.0, 'おぼえた！'],
    ],
    cues: [
      ['own', 2.5, { plays: 'PerkLittleHop' }],
      ['own', 4.6, { plays: 'SlowNod' }],
    ],
  },
  {
    text: '友達のanoneと、ときどきおしゃべり。',
    round: [1.6, 10.4],
    rests: 4.6,
    actors: (t) => [friend(t), talker(t)],
    lines: [
      ['own', 2.0, 3.8, 'ギターの動画、みてた'],
      ['friend', 3.9, 6.2, 'うちの人も、すきだよ'],
      ['own', 5.3, 7.0, 'ほんと？'],
    ],
    cues: [
      ['friend', 1.25, { lands: 420 }],
      ['own', 1.5, { plays: 'DoubleBlink' }],
      ['friend', 2.4, { plays: 'DoubleBlink' }],
      ['friend', 4.1, { plays: 'PerkLittleHop' }],
      ['own', 5.35, { plays: 'PerkLittleHop' }],
      ['friend', 6.5, { plays: 'EyeSmile' }],
      ['own', 7.0, { plays: 'EyeSmile' }],
      ['friend', 9.3, { plays: 'DoubleBlink' }],
      ['own', 9.5, { plays: 'DoubleBlink' }],
    ],
  },
  {
    text: 'その小さな会話から、あなたも誰かのことを、少し知るかもしれません。',
    round: [0.9, 8.6],
    rests: 1.8,
    actors: (t) => [teller(t)],
    lines: [['own', 1.3, 6.2, 'ミオも、ギターすきだって']],
    cues: [
      ['own', 1.4, { lands: 330 }],
      ['own', 4.7, { plays: 'SlowNod' }],
      ['own', 5.55, { lands: 360 }],
      ['own', 5.9, { lands: 260 }],
      ['own', 8.2, { plays: 'DoubleBlink' }],
    ],
  },
]

/** The talk, which those who have no friends yet see again in the house. */
export const TALK = PARTS[2]!

/** What `since` seconds after the beginning is in the time of the part, which goes round. */
export function timeIn({ round: [from, to] }: Part, since: number): number {
  return since < to ? since : from + ((since - from) % (to - from))
}

/** Who is there at `t`, from the back to the front, and what has happened to them since `before`. */
export function actorsAt(part: Part, t: number, before: number): Actor[] {
  const all = part.actors(t).filter((actor) => actor !== null)
  const was = before > t ? part.round[0] : before
  for (const [who, at, what] of part.cues) {
    const actor = at > was && at <= t ? all.find(({ act }) => act.who === who) : undefined
    if (actor) Object.assign(actor.act, what)
  }
  return all
}
