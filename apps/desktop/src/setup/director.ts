import type { Look } from '@anone/contracts'
import type { Act } from '../host.ts'
import { SAMPLES } from './looks.ts'
import { type Key, along, clamp, during, gently, leap } from './motion.ts'
import { LINES, SCALE, actorsAt } from './play.ts'

export type Scene = 'greet' | 'part' | 'ok' | 'hello' | 'about' | 'name' | 'person' | 'model' | 'yours'

/** Where its feet are, and how wide the square is that it is drawn in. In the measure of the window. */
type Place = [x: number, y: number, side: number]

const PLACES: Record<Exclude<Scene, 'about'>, Place> = {
  greet: [450, 286, 330],
  part: [222, 452, 385],
  ok: [450, 338, 385],
  hello: [450, 312, 360],
  name: [450, 300, 330],
  person: [450, 262, 290],
  model: [450, 182, 190],
  // The one on the desktop comes from there, see FEET in windows.rs.
  yours: [450, 296, 345],
}

/** What each of them is doing in one picture, and what the page draws around them. */
export interface Frame {
  acts: Act[]
  shadows: { x: number; y: number; width: number; height: number; opacity: number }[]
  bubbles: { id: string; x: number; y: number; text: string; since: number; left: number }[]
  /** How long the introduction has been going on. */
  play: number | null
}

interface Hop {
  at: number
  height: number
  takes: number
}

const GLIDES = 0.5
const FALLS = 0.5

/** Leads the one that is being made through the window. Times are in seconds. */
export class Director {
  scene: Scene
  /** The last picture stays. */
  waits = false
  private since: number
  private look: Look
  /** Whether nobody has chosen anything yet, so it shows what there is. */
  private samples: boolean
  private sample = 0
  private from: Place
  private born: number
  private last: number
  private hops: Hop[] = []
  private yaw = 0
  private pitch = 0
  private wore = -9
  private startled = -9
  private glad = -9
  private blinks: number
  private installs = false
  private typed = false
  private readonly still: boolean

  constructor(scene: Scene, look: Look | null, now: number, still: boolean) {
    this.scene = scene
    this.look = look ?? SAMPLES[0]!
    this.samples = !look
    this.since = now
    // The window comes first.
    this.born = now + 0.45
    this.last = now
    this.blinks = now + 2
    this.still = still
    this.from = scene === 'about' ? PLACES.hello : PLACES[scene]
  }

  go(scene: Scene, now: number) {
    if (scene === this.scene) return
    this.from = this.place(now)
    this.scene = scene
    this.since = now
    this.hops = []
    if (scene === 'hello' || scene === 'yours') {
      this.hops.push({ at: now + 0.55, height: 46, takes: 0.42 }, { at: now + 1.02, height: 26, takes: 0.34 })
    }
  }

  /** It has changed into that. */
  wear(look: Look, now: number, isNew = true) {
    this.look = look
    this.samples = false
    if (!isNew) return
    this.wore = now
    this.hop(now, 15, 0.3)
  }

  startle(now: number) {
    this.startled = now
  }

  cheer(now: number) {
    this.glad = now
    this.hop(now + 0.1, 22, 0.34)
  }

  /** Whether it watches the model come in, and whether there is something in the field already. */
  attend({ installs = false, typed = false }) {
    this.installs = installs
    this.typed = typed
  }

  frame(now: number): Frame {
    const before = this.last
    this.last = now
    const t = now - this.since
    if (this.scene === 'about') return this.play(now, before)
    if (this.samples && now > this.born + 1) this.show(now)

    const [x, y, side] = this.place(now)
    const act: Act = { who: 'own', look: this.look, x, y, side, blush: 0 }
    const happy = this.scene === 'hello' || this.scene === 'yours'
    act.smile = Math.max(during(now - this.glad, [0, 0.9]), happy ? during(t, [0.45, 2.4]) : 0, this.scene === 'ok' ? during(t, [2.7, 3.6]) : 0)
    act.blush = 0.4 * act.smile
    act.surprise = during(now - this.startled, [0, 0.55])

    const [yaw, pitch] = this.looks(now, t)
    const nearer = 1 - Math.exp(-Math.min(now - before, 0.25) / 0.1)
    this.yaw += (yaw - this.yaw) * nearer
    this.pitch += (pitch - this.pitch) * nearer
    act.yaw = this.yaw
    act.pitch = this.pitch

    if (!this.still) {
      for (const hop of this.hops) act.y! -= (leap(now, hop.at, hop.at + hop.takes, hop.height) * side) / 480
      const landed = this.hops.find(({ at, takes }) => before < at + takes && at + takes <= now)
      if (landed) act.lands = landed.height > 40 ? 360 : 235
      this.hops = this.hops.filter(({ at, takes }) => at + takes > now)
      // It comes into the window from above.
      const fall = (now - this.born) / FALLS
      if (fall < 1) {
        if (fall < 0) return { acts: [], shadows: [], bubbles: [], play: null }
        act.y! -= (1 - fall * fall) * 480
        act.surprise = 1
      }
      const ground = this.born + FALLS
      if (before < ground && ground <= now) act.lands = 560
    }
    if (now >= this.blinks) {
      if (!act.smile && !act.surprise) act.plays = 'DoubleBlink'
      this.blinks = now + 2.5 + Math.random() * 3
    }
    return { acts: [act], shadows: [shadow(act, y)], bubbles: [], play: null }
  }

  private hop(at: number, height: number, takes: number) {
    this.hops.push({ at, height, takes })
  }

  private place(now: number): Place {
    if (this.scene === 'about') {
      const { act } = actorsAt(Math.max(0.15, now - this.since), 99).find(({ act }) => act.who === 'own')!
      return [act.x! * SCALE, act.y! * SCALE, act.side! * SCALE]
    }
    const p = this.still ? 1 : gently(clamp((now - this.since) / GLIDES))
    const to = PLACES[this.scene]
    return this.from.map((from, i) => from + (to[i]! - from) * p) as Place
  }

  /** Changes into one sample after the other, until the person begins. */
  private show(now: number) {
    const next = Math.floor((now - this.born - 1) / (this.sample < SAMPLES.length ? 0.68 : 1.6))
    if (next <= this.sample && this.sample > 0) return
    this.sample = this.sample >= SAMPLES.length ? this.sample + 1 : Math.max(next, 1)
    this.look = SAMPLES[this.sample % SAMPLES.length]!
    this.hop(now, 15, 0.3)
  }

  /** Where it turns to, to the right and down. */
  private looks(now: number, t: number): [yaw: number, pitch: number] {
    switch (this.scene) {
      case 'greet':
        return [this.samples && this.sample ? (this.sample % 2 ? -13 : 13) : 0, 0]
      case 'part':
        // At what there is to choose, and for a moment at the person, to show what it has on.
        return [now - this.wore < 0.56 ? 2 : 20, 0]
      case 'ok':
        return [along(t, [[0.5, 0], [0.95, -40], [2, 40], [2.55, 0]] satisfies Key[]), 0]
      case 'name':
      case 'person':
        return [0, t > 0.5 && !this.typed ? 10 : 0]
      case 'model':
        return [0, this.installs ? 12 : 0]
      default:
        return [0, 0]
    }
  }

  private play(now: number, before: number): Frame {
    const t = now - this.since
    const p = gently(clamp(t / 0.7))
    const actors = actorsAt(Math.max(0.15, t), before - this.since)
    const acts: Act[] = []
    const shadows: Frame['shadows'] = []
    for (const { act, ground } of actors) {
      const own = act.who === 'own'
      let [x, y, side] = [act.x! * SCALE, act.y! * SCALE, act.side! * SCALE]
      let below = ground === null ? null : ground * SCALE
      if (own && p < 1) {
        // From where it was, in a bow.
        const [fromX, fromY, fromSide] = this.from
        below = fromY + (below! - fromY) * p
        ;[x, y, side] = [fromX + (x - fromX) * p, fromY + (y - fromY) * p - 104 * p * (1 - p), fromSide + (side - fromSide) * p]
      }
      const placed: Act = { ...act, x, y, side, ...(own ? { look: this.look } : {}) }
      acts.push(placed)
      if (below !== null) shadows.push(shadow(placed, below))
    }
    const mine = acts.find((act) => act.who === 'own')!
    ;[this.yaw, this.pitch] = [mine.yaw ?? 0, mine.pitch ?? 0]
    const bubbles = LINES.flatMap(([who, from, to, text]) => {
      const act = acts.find((act) => act.who === who)
      if (!act || t < from || t > to + 0.16) return []
      return [{ id: text, x: act.x!, y: act.y! - act.side! * 0.655 - 8, text, since: t - from, left: to + 0.16 - t }]
    })
    return { acts, shadows, bubbles, play: t }
  }
}

export function shadow({ x = 0, y = 0, side = 0 }: Act, ground: number) {
  const up = clamp((ground - y) / (side * 0.9))
  const width = side * 0.52 * (1 - up * 0.45)
  return { x: x - width / 2, y: ground - side * 0.045, width, height: side * 0.1, opacity: 1 - up }
}

