import known from '../../../packages/contracts/fixtures/traits.json'
import type { Nature } from '@anone/contracts'
import { expect, test } from 'vitest'
import { newborn } from '../src/growth.ts'
import { answerCall, stayFor, waitMs } from '../src/outing.ts'
import { type Traits, traitsOf } from '../src/traits.ts'

const HOUR = 3_600_000
const many = Array.from({ length: 300 }, () => traitsOf(crypto.randomUUID(), newborn()))
const middle = (numbers: number[]) => numbers.sort((a, b) => a - b)[Math.floor(numbers.length / 2)]!
const over = (traits: Partial<Traits>, what: (t: Traits) => number) =>
  middle(Array.from({ length: 400 }, () => what({ ...many[0]!, ...traits })))

test('it is the same mascot as in the app', () => {
  expect(known.length).toBeGreaterThan(5)
  for (const { id, nature, five, sociability } of known) {
    const t = traitsOf(id, nature as Nature)
    expect([t.extraversion, t.openness, t.agreeableness, t.neuroticism, t.conscientiousness]).toEqual(five)
    expect(t.sociability).toBeCloseTo(sociability, 3)
  }
})

test('a sociable one goes out sooner and stays longer', () => {
  const waits = [20, 50, 80].map((sociability) => over({ sociability }, (t) => waitMs(t, Math.random)) / HOUR)
  expect(waits[0]).toBeGreaterThan(4.5)
  expect(waits[1]).toBeGreaterThan(2.8)
  expect(waits[1]).toBeLessThan(4.4)
  expect(waits[2]).toBeLessThan(2)
  const stays = [20, 80].map((sociability) => over({ sociability }, (t) => stayFor(t, Math.random)))
  expect(stays[1]).toBeGreaterThan(stays[0]! * 1.3)
  for (const traits of many) {
    expect(stayFor(traits, Math.random)).toBeGreaterThanOrEqual(0.25 * HOUR)
    expect(stayFor(traits, Math.random)).toBeLessThanOrEqual(HOUR)
  }
})

test('most come when they are called, and not everyone', () => {
  const come = (agreeableness: number, stayed: number) =>
    Array.from({ length: 1000 }, () => answerCall({ ...many[0]!, agreeableness }, stayed, Math.random)).filter((a) => a.answer === 'coming')
      .length / 1000
  expect(come(20, 0)).toBeLessThan(0.55)
  expect(come(80, 0)).toBeGreaterThan(0.65)
  expect(come(50, 45 * 60_000)).toBe(1)
})
