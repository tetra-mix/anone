import type { Deeds, Fondness, Habit, Nature } from '@anone/contracts'
import { PASTIMES } from '@anone/contracts'
import type { Done } from './pastimes.ts'

export type Shift = keyof Nature['shifts']
/** `care` is what its owner alone did for it. */
export type Kind = 'strokes' | 'bothers' | 'plays' | 'talks' | 'moves' | 'outings' | 'care'
type Counts = Record<Kind, number>

/** From 4 in the morning in Japan, so that an evening does not end at midnight. */
const DAY_MS = 24 * 3_600_000
const DAY_STARTS_MS = 5 * 3_600_000
export const dayOf = (now: number) => Math.floor((now + DAY_STARTS_MS) / DAY_MS)
export const startOf = (day: number) => day * DAY_MS - DAY_STARTS_MS

/** How often something has to happen for the day to count. */
const ENOUGH: Counts = { strokes: 3, bothers: 4, plays: 1, talks: 3, moves: 1, outings: 1, care: 3 }
/** It has to be so on this many of the last days, not counting those on which nobody saw the mascot. */
const DAYS = 3
const OF_DAYS = 4

const STEP = 2
/** The furthest that a mascot gets from what it was born as. */
const FURTHEST = 15
const MOST_HABITS = 3
/** Leases of which more may still be heard. */
const STAYS = 20

const TRACES: Record<Kind, { shifts: Partial<Record<Shift, 1 | -1>>; habit?: Habit }> = {
  strokes: { shifts: { agreeableness: 1, neuroticism: -1 }, habit: 'look_up' },
  bothers: { shifts: { neuroticism: 1 }, habit: 'freeze' },
  plays: { shifts: { extraversion: 1 }, habit: 'look_after' },
  talks: { shifts: {}, habit: 'linger' },
  moves: { shifts: {}, habit: 'look_round' },
  outings: { shifts: { openness: 1 } },
  care: { shifts: {} },
}
const KINDS = Object.keys(TRACES) as Kind[]

export const newborn = (): Nature => ({
  shifts: { extraversion: 0, openness: 0, agreeableness: 0, neuroticism: 0, conscientiousness: 0 },
  habits: [],
})

/** What a mascot lived through: only how often in a day, and only for the last days. */
export interface Diary {
  /** The oldest first. A day on which nobody saw the mascot is not here. */
  days: { day: number; counts: Counts; pastimes?: Done; done: boolean }[]
  /** Who had the mascot with which lease, and what was heard of it. */
  stays: { epoch: number; userId: string; deeds: Deeds }[]
}

/** All that is only counted. */
export type Tally = Omit<Deeds, 'pastimes'>
export const nothing = (): Tally => ({
  strokes: 0,
  bothers: 0,
  plays: 0,
  chats: 0,
  quarrels: 0,
  talks: 0,
  moves: 0,
  naps: 0,
  busy: 0,
})
const uneventful = (): Counts => ({ strokes: 0, bothers: 0, plays: 0, talks: 0, moves: 0, outings: 0, care: 0 })
export const emptyDiary = (): Diary => ({ days: [], stays: [] })

const onDay = (diary: Diary, day: number): Diary =>
  diary.days.at(-1)?.day === day
    ? diary
    : { ...diary, days: [...diary.days, { day, counts: uneventful(), done: false }].slice(-OF_DAYS - 1) }

export const sum = (some: Done = {}, more: Done = {}): Done => join(some, more, (a, b) => a + b)

const join = (one: Done, other: Done, how: (a: number, b: number) => number): Done =>
  Object.fromEntries(PASTIMES.map((what) => [what, how(one[what] ?? 0, other[what] ?? 0)]).filter(([, times]) => times))

const count = (diary: Diary, day: number, more: Partial<Counts>, fun: Done = {}): Diary => {
  const { days, stays } = onDay(diary, day)
  const today = days.at(-1)!
  const counts = { ...today.counts }
  for (const kind of KINDS) counts[kind] += more[kind] ?? 0
  return { days: [...days.slice(0, -1), { ...today, counts, pastimes: sum(today.pastimes, fun) }], stays }
}

/** Someone shows the mascot from now on. */
export const begin = (diary: Diary, day: number, epoch: number, userId: string): Diary => {
  const { days, stays } = onDay(diary, day)
  return { days, stays: [...stays, { epoch, userId, deeds: nothing() }].slice(-STAYS) }
}

export const goOut = (diary: Diary, day: number): Diary => count(diary, day, { outings: 1 })

/** `deeds` is all since the lease began, so the same again adds nothing. null: that lease was not theirs, or is long over. */
export function hear(diary: Diary, day: number, epoch: number, userId: string, deeds: Deeds, isOwner: boolean): Diary | null {
  const stay = diary.stays.find((s) => s.epoch === epoch && s.userId === userId)
  if (!stay) return null
  const more = nothing()
  const all = nothing()
  for (const kind of Object.keys(more) as (keyof Tally)[]) {
    all[kind] = Math.max(stay.deeds[kind], deeds[kind])
    more[kind] = all[kind] - stay.deeds[kind]
  }
  const care = isOwner ? more.strokes + more.talks : 0
  const known = stay.deeds.pastimes ?? {}
  const pastimes = join(known, deeds.pastimes ?? {}, Math.max)
  const { days } = count(diary, day, { ...more, care }, join(pastimes, known, (a, b) => a - b))
  return { days, stays: diary.stays.map((s) => (s === stay ? { ...s, deeds: { ...all, pastimes } } : s)) }
}

/** Looks back at the days that are over, each of them once. Only what goes on for days changes a mascot, and time does not. */
export function grow(diary: Diary, nature: Nature, today: number): { diary: Diary; nature: Nature } {
  let next = nature
  const days = diary.days.map((day, i) => {
    if (day.done || day.day >= today) return day
    const last = diary.days.slice(Math.max(0, i + 1 - OF_DAYS), i + 1)
    const goesOn = KINDS.filter((kind) => {
      const isSo = (d: (typeof last)[number]) => d.counts[kind] >= ENOUGH[kind]
      return isSo(day) && last.filter(isSo).length >= DAYS
    })
    next = changed(next, goesOn)
    return { ...day, done: true }
  })
  return { diary: { ...diary, days }, nature: next }
}

/** Who has had time for it lately is close to it, and that comes back as fast as it went. Days without the PC do not count. */
export function fondnessOf(diary: Diary): Fondness {
  const last = diary.days.slice(-OF_DAYS)
  const cared = last.filter((d) => d.counts.care >= ENOUGH.care).length
  if (cared >= DAYS) return 'close'
  return last.length === OF_DAYS && cared === 0 ? 'apart' : 'plain'
}

function changed(nature: Nature, kinds: Kind[]): Nature {
  if (!kinds.length) return nature
  const ways = { ...newborn().shifts }
  const habits = [...nature.habits]
  for (const kind of kinds) {
    const { shifts, habit } = TRACES[kind]
    for (const [shift, way] of Object.entries(shifts)) ways[shift as Shift] += way
    if (habit && !habits.includes(habit) && habits.length < MOST_HABITS) habits.push(habit)
  }
  const shifts = { ...nature.shifts }
  for (const shift of Object.keys(ways) as Shift[])
    shifts[shift] = Math.max(-FURTHEST, Math.min(FURTHEST, shifts[shift] + STEP * Math.sign(ways[shift])))
  return { shifts, habits }
}
