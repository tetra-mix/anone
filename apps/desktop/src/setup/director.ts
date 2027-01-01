import type { Look } from '@anone/contracts'
import { ADDS, CODES, DOOR, HOUSES, TELLS } from '../friends.tsx'
import type { Act } from '../host.ts'
import { SAMPLES } from './looks.ts'
import { type Key, along, clamp, during, gently, leap } from './motion.ts'
import { type Actor, PARTS, SCALE, actorsAt, timeIn } from './play.ts'

export type Scene =
  | 'greet'
  | 'part'
  | 'ok'
  | 'manner'
  | 'chatter'
  | 'hello'
  | 'about'
  | 'name'
  | 'person'
  | 'model'
  | 'reader'
  | 'friends'
  | 'tells'
  | 'invite'
  | 'enter'
  | 'houses'
  | 'watch'
  | 'permit'
  | 'yours'

/** Where its feet are, and how wide the square is that it is drawn in. In the measure of the window. */
type Place = [x: number, y: number, side: number]

const PLACES: Record<Exclude<Scene, 'about'>, Place> = {
  greet: [450, 286, 330],
  part: [222, 452, 385],
  ok: [450, 338, 385],
  manner: [222, 440, 385],
  chatter: [222, 440, 385],
  hello: [450, 312, 360],
  name: [450, 300, 330],
  person: [450, 262, 290],
  model: [450, 182, 190],
  reader: [450, 182, 190],
  friends: ADDS,
  tells: TELLS,
  invite: CODES,
  enter: CODES,
  houses: HOUSES,
  watch: [450, 168, 165],
  permit: [450, 182, 190],
  // The one on the desktop comes from there, see FEET in windows.rs.
  yours: [450, 296, 345],
}

type Turn = [yaw: number, pitch: number, lean: number]

/** What each of them is doing in one picture, and what the page draws around them. */
export interface Frame {
  acts: Act[]
  shadows: { x: number; y: number; width: number; height: number; opacity: number }[]
  bubbles: { id: string; x: number; y: number; text: string; since: number; left: number }[]
  film: Film | null
}

/** How much there is to see of each thing in the window of the introduction, and the time in the part. */
export interface Film {
  work: number
  guitar: number
  t: number
}

interface Hop {
  at: number
  height: number
  takes: number
}

const GLIDES = 0.5
const FALLS = 0.5
/** How long it takes from one part of the introduction to the next, and how long the friend takes to leave. */
const CROSSES = 0.7
const LEAVES = 0.7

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
  /** Which part of the introduction it is at. */
  private part: number
  private from: Place
  /** The way it was turned then, and who was there with it. */
  private turned: Turn = [0, 0, 0]
  private left: Actor[] = []
  private at: Place
  private others: Actor[] = []
  private shown = { work: 0, guitar: 0 }
  private born: number
  private last: number
  private hops: Hop[] = []
  private yaw = 0
  private pitch = 0
  private lean = 0
  private wore = -9
  private startled = -9
  private glad = -9
  private blinks: number
  private installs = false
  /** What it says by itself, and since when. */
  private says: { text: string; since: number } | null = null
  /** When it has run off with the code. */
  private ran = -9
  /** Whoever has just become a friend, and since when. */
  private met: { look: Look | null; since: number } | null = null
  /** The faces in the list of the friends. */
  private faces: { id: string; look: Look | null; at: Place; since: number }[] = []
  private typed = false
  private readonly still: boolean

  constructor(scene: Scene, look: Look | null, now: number, still: boolean, part = 0) {
    this.part = part
    this.scene = scene
    this.look = look ?? SAMPLES[0]!
    this.samples = !look
    this.since = now
    // The window comes first.
    this.born = now + 0.45
    this.last = now
    this.blinks = now + 2
    this.still = still
    this.from = this.at = scene === 'about' ? PLACES.hello : PLACES[scene]
  }

  go(scene: Scene, now: number, part = 0) {
    if (scene === this.scene && part === this.part) return
    this.from = this.scene === 'about' ? this.at : this.place(now)
    this.turned = [this.yaw, this.pitch, this.lean]
    this.left = this.others
    this.others = []
    this.scene = scene
    this.part = part
    this.since = now
    this.hops = []
    this.says = null
    this.met = null
    this.faces = []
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

  /** It shows how that sounds. */
  say(text: string, now: number) {
    this.says = { text, since: now }
  }

  /** To the house and back, with the code. */
  run(now: number) {
    this.ran = now
  }

  /** A friend comes out of the house, and both are glad. */
  meet(look: Look | null, now: number) {
    this.met = { look, since: now }
    this.hop(now + 0.75, 30, 0.36)
    this.hop(now + 1.15, 22, 0.32)
    this.glad = now + 0.7
  }

  list(faces: { id: string; look: Look | null; at: Place }[], now: number) {
    this.faces = faces.map((face) => ({ ...face, since: this.faces.find(({ id }) => id === face.id)?.since ?? now }))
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
    this.lean -= this.lean * nearer
    act.yaw = this.yaw
    act.pitch = this.pitch
    act.lean = this.lean

    if (!this.still) {
      for (const hop of this.hops) act.y! -= (leap(now, hop.at, hop.at + hop.takes, hop.height) * side) / 480
      const landed = this.hops.find(({ at, takes }) => before < at + takes && at + takes <= now)
      if (landed) act.lands = landed.height > 40 ? 360 : 235
      this.hops = this.hops.filter(({ at, takes }) => at + takes > now)
      // It comes into the window from above.
      const fall = (now - this.born) / FALLS
      if (fall < 1) {
        if (fall < 0) return { acts: [], shadows: [], bubbles: [], film: this.film(now, before) }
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
    const frame: Frame = { acts: [act], shadows: [], bubbles: [], film: this.film(now, before) }
    this.errand(act, now, before)
    frame.shadows.push(shadow(act, y))
    this.others = []
    this.company(act, now, before, frame)
    this.partWith(t, frame)
    if (this.says) {
      frame.bubbles.push({ id: 'says', x: act.x!, y: act.y! - act.side! * 0.655 - 8, text: this.says.text, since: this.still ? 1 : now - this.says.since, left: 9 })
    }
    return frame
  }

  /** What it does on its way to friends, besides standing there. */
  private errand(act: Act, now: number, before: number) {
    if (this.still) return
    const t = now - this.ran
    if (t < 2.5) {
      act.x! += along(t, [[0, 0], [0.9, 105], [1.5, 105], [2.4, 0]])
      act.y! -= (Math.abs(Math.sin(t * 10.5)) * during(t, [0, 0.9], [1.5, 2.4]) * 16 * act.side!) / 210
      act.yaw = t < 0.9 ? 32 : t < 1.5 ? 20 : -30
      act.smile = during(t, [1.05, 2.4])
      if (now - before > 0 && t >= 1 && before - this.ran < 1) act.plays = 'SlowNod'
      return
    }
    // It would like to go there.
    if (this.scene === 'friends') act.lean = 3.5 * Math.sin((now - this.since) * 2.4)
  }

  /** Who is there besides it: a new friend, the faces in the list, and the glass that it looks through. */
  private company(act: Act, now: number, before: number, frame: Frame) {
    if (this.met) {
      const t = this.still ? 9 : now - this.met.since
      const [x, ground, side] = DOOR
      const up = leap(t, 0.15, 0.7, 52) + leap(t, 0.85, 1.2, 30) + leap(t, 1.25, 1.55, 20)
      const friend: Act = { who: 'friend', look: this.met.look ?? undefined, x, y: ground - up, side: side * along(t, [[0, 0.25], [0.6, 1, 'out']]), yaw: -26 }
      friend.smile = during(t, [0.7, 9])
      friend.blush = 0.4 * friend.smile
      if (before - this.met.since < 0.7 && t >= 0.7) friend.lands = 330
      frame.acts.unshift(friend)
      frame.shadows.push(shadow(friend, ground))
      this.others.push({ act: friend, ground })
    }
    for (const { id, look, at, since } of this.faces) {
      const [x, y, side] = at
      const size = this.still ? 1 : along(now - since, [[0.25, 0], [0.55, 1, 'over']])
      if (size > 0.02) frame.acts.push({ who: `face-${id}`, look: look ?? undefined, x, y, side: side * size, yaw: -10 })
    }
    if (this.scene === 'watch') {
      const t = this.still ? 9 : now - this.since
      const size = along(t, [[0.7, 0], [1.05, 1, 'over']])
      const [unit, moves] = [act.side! / 166, this.still ? 0 : Math.sin(t * 2.2) * 2]
      if (size > 0.02) frame.acts.push({ who: 'glass', thing: 'magnifier', x: act.x! - 27 * unit + moves, y: act.y! - 3 * unit, side: 78 * unit * size, yaw: -14, lean: moves - 12 })
    }
  }

  private hop(at: number, height: number, takes: number) {
    this.hops.push({ at, height, takes })
  }

  private place(now: number): Place {
    if (this.scene === 'about') return this.at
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
      case 'reader':
        return [0, this.installs ? 12 : 0]
      case 'manner':
      case 'chatter':
        return [now - (this.says?.since ?? -9) < 1.6 ? 2 : 16, 0]
      case 'friends':
      case 'invite':
      case 'enter':
        return [this.scene === 'enter' && !this.met && t > 1.4 ? 6 : 26, this.scene === 'enter' && !this.met && t > 1.4 ? 10 : 0]
      case 'tells':
        // It writes, and looks up when the marker has been drawn.
        return [0, along(t, [[0.4, 0], [0.8, 13], [3.1, 13], [3.5, 0]] satisfies Key[])]
      case 'houses':
        return [along(t, [[0.8, 0], [1.2, -9], [2, -9], [2.4, 9], [3.2, 9], [3.6, 0]] satisfies Key[]), t > 0.8 ? 9 : 0]
      case 'watch':
        return [along((t - 1) % 7, [[0.5, -8], [1, 8], [3.5, 8], [4, -8]] satisfies Key[]), t > 0.8 && now - this.glad > 0.9 ? 11 : 0]
      case 'permit':
        return [0, t > 0.5 && now - this.glad > 0.9 ? 11 : 0]
      default:
        return [0, 0]
    }
  }

  /** The part goes round until the person goes on. */
  private play(now: number, before: number): Frame {
    const part = PARTS[this.part]!
    const since = now - this.since
    const t = this.still ? part.rests : timeIn(part, since)
    const p = this.still ? 1 : gently(clamp(since / CROSSES))
    const actors = actorsAt(part, t, this.still ? t : timeIn(part, before - this.since))
    const frame: Frame = { acts: [], shadows: [], bubbles: [], film: this.film(now, before) }
    this.others = []
    for (const { act, ground } of actors) {
      const own = act.who === 'own'
      const placed: Act = { ...act, x: act.x! * SCALE, y: act.y! * SCALE, side: act.side! * SCALE }
      let below = ground === null ? null : ground * SCALE
      if (own) {
        placed.look = this.look
        if (p < 1) {
          // From where it was, in a bow.
          const [x, y, side] = this.from
          const [yaw, pitch, lean] = this.turned
          const from = (a: number, b = 0) => a + (b - a) * p
          below = from(y, below!)
          Object.assign(placed, { x: from(x, placed.x), y: from(y, placed.y) - 104 * p * (1 - p), side: from(side, placed.side) })
          Object.assign(placed, { yaw: from(yaw, act.yaw), pitch: from(pitch, act.pitch), lean: from(lean, act.lean) })
        }
        if (now >= this.blinks) {
          if (!act.smile && !act.surprise && !act.lids) placed.plays ??= 'DoubleBlink'
          this.blinks = now + 2.5 + Math.random() * 3
        }
        this.at = [placed.x!, placed.y!, placed.side!]
        ;[this.yaw, this.pitch, this.lean] = [placed.yaw ?? 0, placed.pitch ?? 0, placed.lean ?? 0]
      } else {
        this.others.push({ act: placed, ground: below })
      }
      frame.acts.push(placed)
      if (below !== null) frame.shadows.push(shadow(placed, below))
    }
    this.partWith(since, frame)
    for (const [who, from, to, text] of part.lines) {
      const act = frame.acts.find((act) => act.who === who)
      if (!act || t < from || t > to + 0.16) continue
      const [come, left] = this.still ? [1, 1] : [t - from, to + 0.16 - t]
      frame.bubbles.push({ id: text, x: act.x!, y: act.y! - act.side! * 0.655 - 8, text, since: come, left })
    }
    return frame
  }

  /** Whoever was in the part before, and is not in this one, hops away. What was held goes at once. */
  private partWith(t: number, { acts, shadows }: Frame) {
    const p = t / LEAVES
    if (this.still || p >= 1) this.left = []
    for (const { act, ground } of this.left) {
      if (acts.some(({ who }) => who === act.who)) continue
      if (ground === null) {
        if (p < 0.3) acts.push({ ...act, side: act.side! * (1 - p / 0.3) })
        continue
      }
      const gone: Act = { who: act.who, look: act.look, side: act.side, x: act.x! + 560 * p, y: ground - leap(p, 0, 1, 108), yaw: 30, lean: 9 * (1 - p) }
      acts.unshift(gone)
      shadows.push(shadow(gone, ground))
    }
  }

  /** What is in the window on the page comes and goes by itself, from wherever it is. */
  private film(now: number, before: number): Film | null {
    const film = this.scene === 'about' ? PARTS[this.part]!.film : undefined
    const nearer = this.still ? 1 : 1 - Math.exp(-Math.min(now - before, 0.25) / 0.14)
    for (const name of ['work', 'guitar'] as const) this.shown[name] += ((film === name ? 1 : 0) - this.shown[name]) * nearer
    if (this.shown.work + this.shown.guitar < 0.005) return null
    const part = PARTS[this.part]!
    return { ...this.shown, t: this.still ? part.rests : timeIn(part, now - this.since) }
  }
}

export function shadow({ x = 0, y = 0, side = 0 }: Act, ground: number) {
  const up = clamp((ground - y) / (side * 0.9))
  const width = side * 0.52 * (1 - up * 0.45)
  return { x: x - width / 2, y: ground - side * 0.045, width, height: side * 0.1, opacity: 1 - up }
}

