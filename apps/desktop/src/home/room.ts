import type { Look } from '@anone/contracts'
import type { Act } from '../host.ts'
import { type Frame, shadow } from '../setup/director.ts'
import { type Face, Faces } from '../setup/faces.ts'
import { clamp, during, gently, leap } from '../setup/motion.ts'
import type { Leads } from '../setup/Theater.tsx'

/** Where its feet are, and how wide the square is that it is drawn in. In the measure of the window. */
export type Place = [x: number, y: number, side: number]

/** Who is to be in the window, and where. */
export interface Cast {
  id: string
  look: Look | null
  at: Place
  /** Where it turns to, to the right. */
  yaw: number
  /** It comes down from above, and not in a leap from the right. */
  falls?: boolean
  /** It looks at the pointer. */
  attends?: boolean
  /** It is as large as on the desktop. When that changes, the person does it, and it follows at once. */
  isLifeSize?: boolean
}

const GLIDES = 0.5
const FALLS = 0.5
const LEAPS = 0.85
const RIGHT = 1080
/** For so long after a move a body still swings, in seconds. */
const SWINGS = 1
/** What is less than that cannot be seen. In the measure of the window, and in degrees. */
const CLOSE = 0.1

/** How long a bubble is there to be read, in seconds. As on the desktop, see speech.rs. */
export const reading = (text: string) => 1.4 + 0.11 * [...text].length
const LINGERS = 4
/** About as much as there is room for above a head. */
const MOST = 48

/** What fits into one bubble after the other. It is cut after a sentence, if there is one that ends in time. */
export function bubblesOf(text: string): string[] {
  const bubbles: string[] = []
  for (const sentence of text.match(/[^。！？!?\n]+[。！？!?]*|[。！？!?]+/g) ?? []) {
    const last = bubbles.at(-1)
    if (last !== undefined && [...last, ...sentence].length <= MOST) {
      bubbles[bubbles.length - 1] = last + sentence
      continue
    }
    const letters = [...sentence]
    for (let i = 0; i < letters.length; i += MOST) bubbles.push(letters.slice(i, i + MOST).join(''))
  }
  return bubbles
}

interface Says {
  turn: string
  bubbles: string[]
  done: boolean
  at: number
  since: number
}

class Member {
  from: Place
  since: number
  hops: { at: number; height: number; takes: number }[] = []
  yaw: number
  pitch = 0
  glad = -9
  wore = -9
  startled = -9
  spins = -9
  blinks: number
  says: Says | null = null
  leaves: number | null = null
  /** It holds on to this as long as it says nothing else. */
  kept: { text: string; since: number } | null = null

  constructor(
    public cast: Cast,
    readonly born: number,
  ) {
    this.from = cast.at
    this.since = born - 9
    this.yaw = cast.yaw
    this.blinks = born + 2
  }

  place(now: number, still: boolean): Place {
    const p = still ? 1 : gently(clamp((now - this.since) / GLIDES))
    return this.from.map((from, i) => from + (this.cast.at[i]! - from) * p) as Place
  }

  /** The bubble that is there now, and for how long it has been. */
  bubble(now: number): { text: string; since: number; left: number } | null {
    const { says } = this
    if (!says) return this.kept && { text: this.kept.text, since: now - this.kept.since, left: 9 }
    const text = says.bubbles[says.at]
    if (text === undefined) return { text: '…', since: now - says.since, left: 9 }
    const isLast = says.at + 1 >= says.bubbles.length
    const left = says.since + reading(text) + (isLast ? LINGERS : 0) - now
    if (isLast && !says.done) return { text, since: now - says.since, left: 9 }
    if (left <= 0) {
      if (isLast) this.says = null
      else Object.assign(says, { at: says.at + 1, since: now })
      return this.bubble(now)
    }
    return { text, since: now - says.since, left: isLast ? left : 9 }
  }
}

/** Leads those who are at home through the window. Times are in seconds. */
export class Room implements Leads {
  waits = false
  private moved = -9
  private acts: Act[] = []
  private members = new Map<string, Member>()
  private last = 0
  private pointer: [x: number, y: number] | null = null
  private readonly faces = new Faces()

  constructor(private readonly still: boolean) {}

  get rests() {
    return this.last - this.moved >= SWINGS
  }

  /** From now on these are here. Whoever is not among them goes, and whoever is new comes. */
  set(cast: Cast[], now: number) {
    for (const [id, member] of this.members) {
      if (!cast.some((one) => one.id === id)) member.leaves ??= now
    }
    for (const one of cast) {
      const member = this.members.get(one.id)
      if (!member || member.leaves !== null) {
        this.members.set(one.id, new Member(one, now + 0.1))
      } else {
        const follows = one.isLifeSize && member.cast.isLifeSize
        if (!follows && one.at.some((value, i) => value !== member.cast.at[i])) [member.from, member.since] = [member.place(now, this.still), now]
        member.cast = one
      }
    }
  }

  /** The friends in a list. */
  list(faces: Face[], now: number) {
    this.faces.set(faces, now)
  }

  /** The same turn again goes on where it was. */
  say(id: string, says: { turn: string; text: string; done: boolean } | null, now: number) {
    const member = this.members.get(id)
    if (!member || !says) return
    const before = member.says?.turn === says.turn ? member.says : null
    const bubbles = bubblesOf(says.text)
    const since = before && (before.bubbles.length > 0 || !bubbles.length) ? before.since : now
    member.says = { turn: says.turn, bubbles, done: says.done, at: before?.at ?? 0, since }
  }

  keep(id: string, text: string) {
    const member = this.members.get(id)
    if (!member) return
    member.kept = text ? { text, since: member.kept?.since ?? this.last } : null
  }

  wore(id: string, now: number, startles = false) {
    const member = this.members.get(id)
    if (!member) return
    member.wore = now
    member.hops.push({ at: now, height: 15, takes: 0.3 })
    if (startles) member.startled = now
  }

  cheer(id: string, now: number) {
    const member = this.members.get(id)
    if (!member) return
    member.glad = now
    member.hops.push({ at: now, height: 22, takes: 0.34 })
  }

  /** Shows itself from both sides. */
  spin(id: string, now: number) {
    const member = this.members.get(id)
    if (member) member.spins = now
  }

  look(pointer: [x: number, y: number] | null) {
    this.pointer = pointer
  }

  frame(now: number): Frame {
    const before = this.last || now
    this.last = now
    const frame: Frame = { acts: [], shadows: [], bubbles: [], film: null }
    for (const [id, member] of this.members) {
      const isShown = this.show(id, member, now, before, frame)
      if (!isShown) this.members.delete(id)
    }
    frame.acts.push(...this.faces.acts(now, this.still))
    frame.cuts = this.faces.cuts()
    // The own one is in front.
    frame.acts.sort((a, b) => Number(a.who === 'own') - Number(b.who === 'own'))
    const pops = frame.bubbles.some(({ since, left }) => since < 0.6 || left < 0.3)
    if (pops || frame.acts.length !== this.acts.length || frame.acts.some((act, i) => hasMoved(act, this.acts[i]!))) this.moved = now
    this.acts = frame.acts
    return frame
  }

  /** False when it is gone. */
  private show(id: string, member: Member, now: number, before: number, frame: Frame): boolean {
    const { cast, born, leaves } = member
    let [x, y, side] = member.place(now, this.still)
    const ground = y
    const act: Act = { who: cast.falls ? 'own' : id, look: cast.look ?? undefined, side }
    act.smile = during(now - member.glad, [0, 0.9])
    act.blush = 0.4 * act.smile
    act.surprise = during(now - member.startled, [0, 0.55])
    if (leaves !== null) {
      const p = (now - leaves) / LEAPS
      if (p >= 1 || this.still) return false
      if (before <= leaves) act.crouches = true
      y -= leap(now, leaves, leaves + LEAPS, side * 0.48)
      x += (RIGHT + side - x) * p
      act.lean = 9 * clamp(p * 5)
    } else if (!this.still) {
      for (const hop of member.hops) y -= (leap(now, hop.at, hop.at + hop.takes, hop.height) * side) / 480
      const landed = member.hops.find(({ at, takes }) => before < at + takes && at + takes <= now)
      if (landed) act.lands = 235
      member.hops = member.hops.filter(({ at, takes }) => at + takes > now)
      const takes = cast.falls ? FALLS : LEAPS
      const p = (now - born) / takes
      if (p < 0) return true
      if (p < 1) {
        if (cast.falls) {
          y -= (1 - p * p) * (ground + 40)
          act.surprise = 1
        } else {
          x += (RIGHT + side - x) * (1 - p)
          y -= leap(now, born, born + takes, side * 0.48)
          act.lean = -9 * clamp((1 - p) * 5)
        }
      }
      if (before < born + takes && born + takes <= now) act.lands = cast.falls ? 560 : 420
    }
    ;[act.x, act.y] = [x, y]

    const [yaw, pitch] = this.turns(member, now, x, y)
    const nearer = 1 - Math.exp(-Math.min(now - before, 0.25) / 0.1)
    member.yaw += (yaw - member.yaw) * nearer
    member.pitch += (pitch - member.pitch) * nearer
    ;[act.yaw, act.pitch] = [member.yaw, member.pitch]
    if (now >= member.blinks) {
      if (!act.smile && !act.surprise) act.plays = 'DoubleBlink'
      member.blinks = now + 2.5 + Math.random() * 3
    }
    frame.acts.push(act)
    frame.shadows.push(shadow(act, ground))
    const bubble = now > born + 0.6 && leaves === null ? member.bubble(now) : null
    if (bubble) frame.bubbles.push({ id, x, y: y - side * 0.655 - 8, ...bubble })
    return true
  }

  private turns({ cast, wore, spins }: Member, now: number, x: number, y: number): [yaw: number, pitch: number] {
    const t = now - spins
    if (t < 2.4) return [t < 0.4 ? 0 : t < 1.1 ? -40 : t < 1.9 ? 40 : 0, 0]
    // For a moment at the person, to show what it has on.
    if (now - wore < 0.56) return [2, 0]
    if (!cast.attends || !this.pointer) return [cast.yaw, 0]
    const [toX, toY] = [this.pointer[0] - x, this.pointer[1] - (y - cast.at[2] * 0.35)]
    return [clamp(toX / 14, -28, 28), clamp(toY / 24, -10, 12)]
  }
}

function hasMoved(act: Act, before: Act): boolean {
  const moves = ['x', 'y', 'side', 'yaw', 'pitch', 'lean', 'smile', 'surprise'] as const
  return act.who !== before.who || act.lands !== undefined || moves.some((key) => Math.abs((act[key] ?? 0) - (before[key] ?? 0)) > CLOSE)
}
