import type { Deeds, TaleKind } from '@anone/contracts'
import { expect, test } from 'vitest'
import { affinity, areCross, bondOf, closeness, lived, outcomeOf, strangers } from '../src/bond.ts'
import { newborn, nothing } from '../src/growth.ts'
import { gossip, happened, talesOf } from '../src/tale.ts'
import { type Traits, traitsOf } from '../src/traits.ts'
import type { Trip } from '../src/visit.ts'

const DAY = 24 * 3_600_000
const middle = () => 0.5
const deeds = (over: Partial<Deeds>): Deeds => ({ ...nothing(), ...over })
const id = () => crypto.randomUUID()

test('some take to each other and some do not, and both see it alike', () => {
  const bonds = Array.from({ length: 500 }, () => {
    const [a, b] = [id(), id()]
    expect(affinity(a, b)).toBe(affinity(b, a))
    return bondOf(a, strangers(b, 'x'))
  })
  for (const [bond, least] of [['close', 25], ['plain', 100], ['distant', 50]] as const)
    expect(bonds.filter((b) => b === bond).length, bond).toBeGreaterThan(least)
})

test('playing brings them closer, and just being there does not', () => {
  const self = id()
  let ties = strangers(id(), 'x')
  const first = closeness(self, ties)
  ties = lived(ties, outcomeOf('v0', deeds({ strokes: 9, talks: 9 }), 0, middle, 1))
  expect(ties.grown).toBe(0)
  const outcome = outcomeOf('v1', deeds({ plays: 1, chats: 2 }), 0, middle, 1)
  ties = lived(lived(ties, outcome), outcome)
  expect(ties.grown, 'the same visit counts once').toBe(5)
  for (let i = 2; i < 60; i++) ties = lived(ties, outcomeOf(`v${i}`, deeds({ plays: 9, chats: 9 }), 0, middle, 1))
  expect(closeness(self, ties)).toBe(Math.min(100, first + 40))
})

test('a quarrel always ends', () => {
  const self = id()
  for (const dice of [() => 0, middle, () => 0.999]) {
    const ties = lived(strangers(id(), 'x'), outcomeOf('v1', deeds({ quarrels: 1, chats: 2 }), 0, dice, 1))
    expect([areCross(ties, DAY - 1), areCross(ties, 3 * DAY)]).toEqual([true, false])
    expect(bondOf(self, ties)).toBe('made_up')
    // The other one was out, so they have not seen each other.
    const missed = lived(ties, outcomeOf('v2', deeds({}), 4 * DAY, dice, 1))
    expect(bondOf(self, missed)).toBe('made_up')
    const over = lived(missed, outcomeOf('v3', deeds({ chats: 1 }), 5 * DAY, dice, 1))
    expect([over.crossUntil, over.grown]).toEqual([null, 6])
  }
})

const trip = (over: Partial<Trip>) =>
  ({ id: 'v', hostName: 'レン', hostMascotName: 'ポポ', bond: 'plain', reply: null, pin: null, startedAt: Date.UTC(2026, 0, 1, 3), ...over }) as Trip
const like = (extraversion: number, conscientiousness: number): Traits => ({ ...traitsOf(id(), newborn()), extraversion, conscientiousness })

test('nothing is told that has not happened', () => {
  expect(happened(trip({}), nothing(), false)).toEqual([])
  expect(happened(trip({ pin: 'star' }), deeds({ plays: 1, naps: 1, busy: 1 }), false)).toEqual(['pin', 'played', 'busy', 'host_slept'])
  expect(happened(trip({}), deeds({}), true)).toEqual(['host_out'])
  expect(happened(trip({ startedAt: Date.UTC(2026, 0, 1, 15) }), nothing(), false), 'midnight in Japan').toEqual(['late'])
  expect(happened(trip({ bond: 'made_up' }), deeds({ chats: 1 }), false)).toEqual(['made_up'])
  expect(happened(trip({ bond: 'made_up' }), deeds({ chats: 1, quarrels: 1 }), false)).toEqual(['quarrelled'])
})

test('how much it tells is up to its nature', () => {
  const all: TaleKind[] = ['pin', 'played', 'busy', 'host_slept']
  const tell = (traits: Traits, reply: string | null = null) =>
    Array.from({ length: 200 }, () => talesOf(trip({ reply }), all, traits, 1000, Math.random, 1))
  const [chatty, silent] = [like(90, 10), like(10, 90)]
  expect([gossip(chatty), gossip(silent)]).toEqual([90, 10])
  expect(tell(chatty).every((tales) => tales.length === 3 && !tales[0]!.asked)).toBe(true)
  expect(tell(chatty).some((tales) => tales.some((tale) => tale.at > DAY))).toBe(true)
  expect(tell(silent).every((tales) => tales.length === 0)).toBe(true)
  const some = tell(like(40, 60)).flat()
  expect(some.some((tale) => tale.asked)).toBe(true)
  // Nobody hears of the host from one that does not talk much.
  expect(some.every((tale) => tale.kind !== 'busy' && tale.kind !== 'host_slept')).toBe(true)
  // A message is given to it to be told.
  expect(tell(silent, 'またね').every((tales) => tales.length === 1 && tales[0]!.kind === 'message' && tales[0]!.text === 'またね')).toBe(true)
})
