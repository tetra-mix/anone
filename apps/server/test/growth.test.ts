import type { Deeds, Nature } from '@anone/contracts'
import { describe, expect, test } from 'vitest'
import { type Diary, begin, dayOf, emptyDiary, fondnessOf, grow, hear, newborn, nothing } from '../src/growth.ts'

const none = nothing()

/** Days of a mascot, each with what happens in it. null: nobody opened the app. */
function live(days: (Partial<Deeds> | null)[], nature = newborn()): Nature {
  let diary: Diary = emptyDiary()
  days.forEach((deeds, day) => {
    if (!deeds) return
    ;({ diary, nature } = grow(begin(diary, day, day, 'aki'), nature, day))
    diary = hear(diary, day, day, 'aki', { ...none, ...deeds }, true)!
  })
  return grow(diary, nature, days.length).nature
}
const times = <T,>(count: number, value: T) => Array.from({ length: count }, () => value)
const petted = { strokes: 10 }

describe('growing', () => {
  test('different weeks make different mascots', () => {
    expect(live(times(7, petted)).shifts).toMatchObject({ agreeableness: 10, neuroticism: -10 })
    expect(live(times(7, { bothers: 9 })).shifts).toMatchObject({ agreeableness: 0, neuroticism: 10 })
    expect(live(times(7, { plays: 1 })).shifts).toMatchObject({ extraversion: 10, neuroticism: 0 })
    expect(live(times(7, {}))).toEqual(newborn())
  })

  test('nobody goes further than fifteen', () => {
    const { shifts, habits } = live(times(60, { ...petted, plays: 9, moves: 9, talks: 9, bothers: 0 }))
    expect(Object.values(shifts).map(Math.abs)).toEqual([15, 0, 15, 15, 0])
    expect(habits).toHaveLength(3)
  })

  test('two days are not enough, and three are for a habit', () => {
    expect(live(times(2, petted))).toEqual(newborn())
    expect(live(times(3, petted)).habits).toEqual(['look_up'])
    expect(live([petted, {}, {}, petted, {}, {}, petted])).toEqual(newborn())
    expect(live([petted, petted, {}, petted]).shifts.agreeableness).toBe(2)
  })

  test('to be away for days changes nothing', () => {
    const before = live(times(7, petted))
    expect(live(times(3, null), before)).toEqual(before)
    expect(live([petted, petted, null, null, null, petted]).shifts.agreeableness).toBe(2)
  })

  test('to stroke it until it has enough is still to stroke it', () => {
    expect(live(times(7, { strokes: 9, bothers: 9 })).shifts).toMatchObject({ agreeableness: 10, neuroticism: 0 })
  })

  test('a day that is over is looked at once', () => {
    let diary = emptyDiary()
    for (const day of [0, 1, 2]) diary = hear(begin(diary, day, day, 'aki'), day, day, 'aki', { ...none, ...petted }, true)!
    const first = grow(diary, newborn(), 3)
    expect(first.nature.shifts.agreeableness).toBe(2)
    expect(grow(first.diary, first.nature, 4).nature).toBe(first.nature)
    expect(grow(diary, newborn(), 2).nature).toEqual(newborn())
  })
})

test('a day begins at four in the morning in Japan', () => {
  const at = (time: string) => dayOf(Date.parse(`2026-12-25T${time}+09:00`))
  expect(at('03:59')).toBe(at('00:00'))
  expect(at('04:00')).toBe(at('03:59') + 1)
  expect(at('23:59')).toBe(at('04:00'))
})

test('it is close to an owner who has time for it, and that comes back', () => {
  const after = (cares: number[]) => {
    let diary = emptyDiary()
    cares.forEach((strokes, day) => {
      diary = hear(begin(diary, day, day, 'aki'), day, day, 'aki', { ...none, strokes }, true)!
    })
    return fondnessOf(diary)
  }
  expect(after([0])).toBe('plain')
  expect(after([5, 5, 5])).toBe('close')
  expect(after([0, 0, 0, 0])).toBe('apart')
  expect(after([0, 0, 0, 0, 5])).toBe('plain')
  expect(after([0, 0, 0, 0, 5, 5, 5])).toBe('close')
  const byHost = hear(begin(emptyDiary(), 0, 0, 'ren'), 0, 0, 'ren', { ...none, strokes: 50 }, false)!
  expect(byHost.days[0]!.counts).toMatchObject({ strokes: 50, care: 0 })
})
