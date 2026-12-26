import type { Pastime } from '@anone/contracts'
import { PASTIMES } from '@anone/contracts'
import type { Dice } from './outing.ts'

/** How often a mascot has done what. */
export type Done = Partial<Record<Pastime, number>>

/** Something that a mascot is taken with right now. */
export interface Craze {
  what: Pastime
  /** From 0 to 100. At 0 it has had enough of it. */
  warmth: number
  /** For how many days it has gone on. */
  days: number
}

/** What a mascot likes to do. That comes and goes, and is not what it was born with. */
export interface Likings {
  /** The oldest first. */
  crazes: Craze[]
  /** What it has had enough of, and for how many days it still does not take it up again. */
  tired: Done
  /** The last visits from which it could have caught something. */
  visits: string[]
}

const MOST = 2
const BEGINS = 40
/** What each time adds, up to so many in a day. */
const WARMS = 8
const WARMS_TIMES = 4
/** What a day takes, and how much more it takes with each day that it has gone on. So everything ends, however often it is done. */
const COOLS = 10
const WEARS = 2
const TIRED_DAYS = 10
/** How likely it is to pick something up from the other one: when they did it together, and when it only saw that. */
const TOGETHER = 0.5
const SEEN = 0.2

export const unattached = (): Likings => ({ crazes: [], tired: {}, visits: [] })

export const into = ({ crazes }: Likings): Pastime[] => crazes.map(({ what }) => what)

const canTakeUp = ({ crazes, tired }: Likings, what: Pastime) =>
  crazes.length < MOST && !tired[what] && !crazes.some((craze) => craze.what === what)

const takeUp = (likings: Likings, what: Pastime): Likings => ({
  ...likings,
  crazes: [...likings.crazes, { what, warmth: BEGINS, days: 0 }],
})

/** A day is over on which someone saw it. The open take things up more easily, and are done with them sooner. */
export function afterDay(likings: Likings, done: Done, openness: number, dice: Dice): Likings {
  const crazes = likings.crazes.map(({ what, warmth, days }) => {
    const cools = (COOLS + WEARS * days) * (0.7 + 0.006 * openness)
    const next = warmth + WARMS * Math.min(done[what] ?? 0, WARMS_TIMES) - cools
    return { what, warmth: Math.min(100, next), days: days + 1 }
  })
  const tired: Done = {}
  for (const what of PASTIMES) {
    const left = (likings.tired[what] ?? 0) - 1
    if (left > 0) tired[what] = left
  }
  for (const { what, warmth } of crazes) if (warmth <= 0) tired[what] = TIRED_DAYS
  const next = { ...likings, crazes: crazes.filter(({ warmth }) => warmth > 0), tired }

  const chance = (0.15 + 0.004 * openness) / (1 + 2 * next.crazes.length)
  const open = PASTIMES.filter((what) => canTakeUp(next, what))
  if (!open.length || dice() >= chance) return next
  // Mostly something that it has done that day, but it may be anything.
  const weigh = (what: Pastime) => 1 + 2 * Math.min(done[what] ?? 0, WARMS_TIMES)
  let left = dice() * open.reduce((sum, what) => sum + weigh(what), 0)
  return takeUp(next, open.find((what) => (left -= weigh(what)) < 0) ?? open.at(-1)!)
}

/** They have been together, and what the other one is taken with may be catching. The same visit twice changes nothing. */
export function afterVisit(likings: Likings, visitId: string, others: Pastime[], together: Done, dice: Dice): Likings {
  if (likings.visits.includes(visitId)) return likings
  const next = { ...likings, visits: [...likings.visits, visitId].slice(-5) }
  const caught = others.find((what) => canTakeUp(next, what) && dice() < (together[what] ? TOGETHER : SEEN))
  return caught ? takeUp(next, caught) : next
}
