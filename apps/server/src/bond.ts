import type { Bond, Deeds } from '@anone/contracts'
import { newborn } from './growth.ts'
import type { Dice } from './outing.ts'
import { type Traits, traitsOf } from './traits.ts'

const DAY_MS = 24 * 3_600_000

/** What one mascot has been through with another. Both keep the same. */
export interface Ties {
  mascotId: string
  /** Whose mascot that is. It is forgotten together with the friendship. */
  ownerId: string
  /** What came on top of how they took to each other at first. */
  grown: number
  /** Until when they do not want to see each other. It always ends. */
  crossUntil: number | null
  /** The last visits that this has in it. */
  visits: string[]
}

/** What a visit has changed between the two. */
export interface Outcome {
  visitId: string
  grown: number
  crossUntil: number | null
  /** They were together, so that an old quarrel is over. */
  met: boolean
}

const CLOSE = 65
const DISTANT = 35
const MOST = 40
const MADE_UP = 5

export const strangers = (mascotId: string, ownerId: string): Ties => ({ mascotId, ownerId, grown: 0, crossUntil: null, visits: [] })

/** How two take to each other: the friendly to everyone, the alike to each other, and the rest is a matter of taste. */
export function affinity(one: string, other: string): number {
  const [a, b] = [one, other].sort().map((id) => traitsOf(id, newborn())) as [Traits, Traits]
  const kind = (a.agreeableness + b.agreeableness) / 2 - 50
  const touchy = (a.neuroticism + b.neuroticism) / 2 - 50
  const apart = Math.abs(a.extraversion - b.extraversion) + Math.abs(a.openness - b.openness)
  return Math.max(5, Math.min(95, 60 + 0.5 * kind - 0.4 * touchy - 0.35 * apart + 40 * (taste(one, other) - 0.5)))
}

/** From 0 to 1, and the same from both sides. */
function taste(one: string, other: string): number {
  let mixed = 0x811c9dc5
  for (const letter of [one, other].sort().join()) mixed = Math.imul(mixed ^ letter.charCodeAt(0), 0x01000193)
  mixed = Math.imul(mixed ^ (mixed >>> 15), 0x2c1b3c6d)
  return ((mixed ^ (mixed >>> 13)) >>> 0) / 2 ** 32
}

export const closeness = (self: string, ties: Ties) => Math.max(0, Math.min(100, affinity(self, ties.mascotId) + ties.grown))

export const areCross = (ties: Ties, now: number) => ties.crossUntil !== null && now < ties.crossUntil

/** As far as it is to be seen when they meet. */
export function bondOf(self: string, ties: Ties): Bond {
  if (ties.crossUntil !== null) return 'made_up'
  const close = closeness(self, ties)
  return close >= CLOSE ? 'close' : close < DISTANT ? 'distant' : 'plain'
}

/** Playing and talking bring them closer, and a quarrel ends after one to three days. */
export function outcomeOf(visitId: string, deeds: Deeds, now: number, dice: Dice, pace: number): Outcome {
  const met = deeds.plays + deeds.chats > 0
  const grown = Math.min(8, 3 * Math.min(deeds.plays, 2) + Math.min(deeds.chats, 3))
  const crossUntil = deeds.quarrels ? Math.round(now + ((1 + 2 * dice()) * DAY_MS) / pace) : null
  return { visitId, met, grown: crossUntil ? 0 : grown, crossUntil }
}

/** The same visit twice changes nothing. */
export function lived(ties: Ties, { visitId, met, grown, crossUntil }: Outcome): Ties {
  if (ties.visits.includes(visitId)) return ties
  const visits = [...ties.visits, visitId].slice(-5)
  if (crossUntil !== null) return { ...ties, visits, crossUntil }
  const isOver = met && ties.crossUntil !== null
  return {
    ...ties,
    visits,
    grown: Math.min(MOST, ties.grown + grown + (isOver ? MADE_UP : 0)),
    crossUntil: isOver ? null : ties.crossUntil,
  }
}
