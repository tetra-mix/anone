import type { Traits } from './traits.ts'

const MINUTE = 60_000
const HOUR = 60 * MINUTE

export const MAX_OUTINGS_PER_DAY = 2
/** From the end of a visit until it could go to the same home again. */
export const SAME_HOME_MS = HOUR

/** From 0 to 1. */
export type Dice = () => number

/** How long it is content at home. For a sociable one that is 1.5 hours or so, and for one that likes to be alone 5.5. */
export const waitMs = ({ sociability }: Traits, dice: Dice) =>
  Math.max(1, 5.6 - 0.068 * (sociability - 20)) * (0.5 + dice()) * HOUR

export const soonMs = (dice: Dice) => (10 + 30 * dice()) * MINUTE

/** From a quarter of an hour to an hour. */
export const stayFor = ({ sociability }: Traits, dice: Dice) => (15 + 45 * (0.5 * dice() + 0.005 * sociability)) * MINUTE

/** Its owner would like to have it back. Most come, and after a while nearly everyone does. */
export function answerCall({ agreeableness }: Traits, stayedMs: number, dice: Dice) {
  const comes = 100 * dice() < 35 + 0.5 * agreeableness + (stayedMs / MINUTE)
  return { answer: comes ? ('coming' as const) : ('staying' as const), inMs: (1 + 2 * dice()) * MINUTE }
}
