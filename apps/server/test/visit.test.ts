import { describe, expect, test } from 'vitest'
import { newborn } from '../src/growth.ts'
import { HOST_GRACE_MS, type Input, PREPARE_MS, type Trip, WAIT_MS, nextTick, step, viewFor } from '../src/visit.ts'

const NOW = 1_000_000
const LOOK = { version: 2, characterId: 'human-v1', parts: { hair: 'hair-bob@1' }, morphs: {}, materials: {} } as const
const trip = (over: Partial<Trip> = {}): Trip => ({
  id: 'v',
  mascotId: 'm',
  mascotName: 'ミモ',
  look: null,
  nature: newborn(),
  ownerId: 'a',
  ownerName: 'アキ',
  hostId: 'b',
  hostName: 'レン',
  startedBy: 'owner',
  state: 'requested',
  ownerOk: true,
  hostOk: false,
  minutes: 30,
  note: null,
  deadline: NOW + WAIT_MS,
  reason: null,
  pin: null,
  version: 1,
  hostReady: false,
  sourceHidden: false,
  startedAt: null,
  ...over,
})
const inState = {
  requested: trip(),
  preparing: trip({ state: 'preparing', hostOk: true, deadline: NOW + PREPARE_MS }),
  active: trip({ state: 'active', hostOk: true, startedAt: NOW, deadline: NOW + 30 * 60_000 }),
  returning: trip({ state: 'returning', hostOk: true, startedAt: NOW, reason: 'recalled' }),
  closed: trip({ state: 'closed', reason: 'recalled' }),
}
const world = { now: NOW, leaseUntil: NOW + 60_000 }

const inputs: Input[] = [
  { type: 'begin' },
  { type: 'unfriend' },
  { type: 'tick' },
  { type: 'change', to: { look: LOOK } },
  ...(['owner', 'host'] as const).flatMap((by): Input[] => [
    { type: 'accept', by },
    { type: 'decline', by },
    { type: 'cancel', by },
    { type: 'ready', by },
    { type: 'dismiss', by },
    { type: 'hidden', by },
    { type: 'recall', by },
    { type: 'give', by, pin: 'star' },
  ]),
]

// [state, input] -> what happens. Everything that is not here is refused or changes nothing.
const allowed: Record<string, string> = {
  'requested change': 'requested',
  'preparing change': 'preparing',
  'active change': 'active',
  'returning change': 'returning',
  'requested accept host': 'requested',
  'requested decline host': 'closed',
  'requested cancel owner': 'closed',
  'requested unfriend': 'closed',
  'preparing cancel owner': 'closed',
  'preparing cancel host': 'closed',
  'preparing ready host': 'preparing',
  'preparing hidden owner': 'preparing',
  'preparing unfriend': 'closed',
  'active recall owner': 'returning',
  'active dismiss host': 'returning',
  'active give host': 'active',
  'active unfriend': 'returning',
  'returning unfriend': 'returning',
  'returning hidden host': 'closed',
}

describe('every state with every input', () => {
  for (const [state, before] of Object.entries(inState))
    for (const input of inputs) {
      const name = [state, input.type, 'by' in input ? input.by : ''].join(' ').trim()
      test(name, () => {
        const after = step(before, input, world)
        const expected = allowed[name]
        if (expected) {
          expect(after?.state).toBe(expected)
          expect(after?.version).toBe(before.version + 1)
        } else if (after) expect(after).toBe(before)
      })
    }
})

test('the mascot moves only when the host is ready and it is gone from home', () => {
  const ready = step(inState.preparing, { type: 'ready', by: 'host' }, world)!
  expect(ready.state).toBe('preparing')
  expect(step(ready, { type: 'hidden', by: 'owner' }, world)?.state).toBe('active')
  expect(step(ready, { type: 'tick' }, { now: world.leaseUntil, leaseUntil: world.leaseUntil })?.state).toBe('active')
})

test('time brings every state to an end', () => {
  const at = (before: Trip, now: number, leaseUntil = 0) => step(before, { type: 'tick' }, { now, leaseUntil })
  expect(at(inState.requested, NOW + WAIT_MS)).toMatchObject({ state: 'closed', reason: 'expired' })
  expect(at(inState.preparing, NOW + PREPARE_MS)).toMatchObject({ state: 'closed', reason: 'prepare_failed' })
  const end = inState.active.deadline
  expect(at(inState.active, end, end + 1)).toMatchObject({ state: 'returning', reason: 'time_up' })
  expect(at(inState.active, end)).toMatchObject({ state: 'closed', reason: 'time_up' })
  expect(at(inState.active, NOW + HOST_GRACE_MS)).toMatchObject({ state: 'closed', reason: 'host_offline' })
  expect(at(inState.returning, NOW, NOW)).toMatchObject({ state: 'closed', reason: 'recalled' })
})

test('a tick at the time nextTick names always changes something', () => {
  for (const before of Object.values(inState)) {
    const due = nextTick(before, world.leaseUntil)
    if (due === null) continue
    expect(step(before, { type: 'tick' }, { now: due, leaseUntil: world.leaseUntil })).not.toBe(before)
  }
})

test('a visit has one pin, and the owner does not see it before the mascot is back', () => {
  const given = step(inState.active, { type: 'give', by: 'host', pin: 'star' }, world)!
  expect(step(given, { type: 'give', by: 'host', pin: 'star' }, world)).toBe(given)
  expect(step(given, { type: 'give', by: 'host', pin: 'leaf' }, world)).toBeNull()
  expect(viewFor('host', given).pin).toBe('star')
  expect(viewFor('owner', given).pin).toBeNull()
  expect(viewFor('owner', { ...given, state: 'closed' }).pin).toBe('star')
})
