import { describe, expect, test } from 'vitest'
import { newborn } from '../src/growth.ts'
import { CONNECT_MS, HOST_GRACE_MS, type Input, type Line, PREPARE_MS, RELINK_MS, type Trip, nextTick, step, viewFor } from '../src/visit.ts'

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
  hostMascotId: 'n',
  hostMascotName: 'ポポ',
  bond: 'plain',
  reply: null,
  epochs: [],
  state: 'preparing',
  note: null,
  deadline: NOW + PREPARE_MS,
  called: null,
  reason: null,
  pin: null,
  version: 1,
  hostReady: false,
  sourceHidden: false,
  startedAt: null,
  stayMs: 30 * 60_000,
  calledAt: null,
  endedAt: null,
  ...over,
})
const inState = {
  preparing: trip(),
  active: trip({ state: 'active', startedAt: NOW, deadline: NOW + 30 * 60_000 }),
  returning: trip({ state: 'returning', startedAt: NOW, reason: 'went_home' }),
  closed: trip({ state: 'closed', reason: 'went_home' }),
}
const line = (over: Partial<Line> = {}): Line => ({ epoch: 3, nonce: 'n1', up: { owner: false, host: false }, lostAt: null, ...over })
const both = { owner: true, host: true }
const linked = {
  connecting: trip({ state: 'connecting', deadline: NOW + CONNECT_MS, line: line() }),
  leaving: trip({ state: 'connecting', deadline: NOW + CONNECT_MS, line: line({ up: both }) }),
  there: { ...inState.active, line: line({ up: both }) },
  cut: { ...inState.active, line: line({ nonce: 'n1', lostAt: NOW - 1_000 }) },
  back: { ...inState.returning, line: line({ up: both }) },
}
const world = { now: NOW, leaseUntil: NOW + 60_000 }

const inputs: Input[] = [
  { type: 'unfriend' },
  { type: 'tick' },
  { type: 'change', to: { look: LOOK } },
  ...(['owner', 'host'] as const).flatMap((by): Input[] => [
    { type: 'ready', by },
    { type: 'dismiss', by },
    { type: 'hidden', by },
    { type: 'leave', by },
    { type: 'connected', by, nonce: 'n1' },
    { type: 'lost', by, nonce: 'n1', next: 'n2' },
    { type: 'call', by, answer: 'coming', inMs: 60_000 },
    { type: 'give', by, pin: 'star' },
  ]),
]

// [state, input] -> what happens. Everything that is not here is refused or changes nothing.
const allowed: Record<string, string> = {
  'preparing change': 'preparing',
  'active change': 'active',
  'returning change': 'returning',
  'preparing ready host': 'preparing',
  'preparing hidden owner': 'preparing',
  'preparing unfriend': 'closed',
  'active call owner': 'active',
  'active dismiss host': 'returning',
  'active give host': 'active',
  'active unfriend': 'returning',
  'returning unfriend': 'returning',
  'returning hidden host': 'closed',

  'connecting change': 'connecting',
  'connecting connected owner': 'connecting',
  'connecting connected host': 'connecting',
  'connecting lost owner': 'closed',
  'connecting lost host': 'closed',
  'connecting leave owner': 'closed',
  'connecting unfriend': 'closed',
  'leaving change': 'connecting',
  'leaving hidden owner': 'active',
  'leaving lost owner': 'closed',
  'leaving lost host': 'closed',
  'leaving leave owner': 'closed',
  'leaving unfriend': 'closed',
  'there change': 'active',
  'there call owner': 'active',
  'there dismiss host': 'returning',
  'there give host': 'active',
  'there unfriend': 'returning',
  'there leave owner': 'returning',
  'there lost owner': 'active',
  'there lost host': 'active',
  'cut change': 'active',
  'cut call owner': 'active',
  'cut dismiss host': 'returning',
  'cut give host': 'active',
  'cut unfriend': 'returning',
  'cut leave owner': 'returning',
  'cut connected owner': 'active',
  'cut connected host': 'active',
  'cut lost owner': 'active',
  'cut lost host': 'active',
  'back change': 'returning',
  'back hidden host': 'closed',
  'back unfriend': 'returning',
}

describe('every state with every input', () => {
  for (const [state, before] of Object.entries({ ...inState, ...linked }))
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
  expect(at(inState.preparing, NOW + PREPARE_MS)).toMatchObject({ state: 'closed', reason: 'prepare_failed' })
  const end = inState.active.deadline
  expect(at(inState.active, end, end + 1)).toMatchObject({ state: 'returning', reason: 'went_home' })
  expect(at(inState.active, end)).toMatchObject({ state: 'closed', reason: 'went_home' })
  expect(at(inState.active, NOW + HOST_GRACE_MS)).toMatchObject({ state: 'closed', reason: 'host_offline' })
  expect(at(inState.returning, NOW, NOW)).toMatchObject({ state: 'closed', reason: 'went_home' })
})

test('a tick at the time nextTick names always changes something', () => {
  for (const before of Object.values({ ...inState, ...linked })) {
    const due = nextTick(before, world.leaseUntil)
    if (due === null) continue
    expect(step(before, { type: 'tick' }, { now: due, leaseUntil: world.leaseUntil })).not.toBe(before)
  }
})

test('it leaves only when both PCs have found each other', () => {
  const say = (before: Trip, input: Input) => step(before, input, world)!
  const one = say(linked.connecting, { type: 'connected', by: 'owner', nonce: 'n1' })
  expect(step(one, { type: 'hidden', by: 'owner' }, world), 'the host is not there yet').toBeNull()
  // Nobody shows it any more, but that is no reason to arrive without a head.
  expect(step(one, { type: 'tick' }, { now: NOW, leaseUntil: 0 })).toBe(one)
  const two = say(one, { type: 'connected', by: 'host', nonce: 'n1' })
  expect(say(two, { type: 'hidden', by: 'owner' })).toMatchObject({ state: 'active', startedAt: NOW })
  const late = { now: NOW + CONNECT_MS, leaseUntil: NOW + 60_000 }
  expect(step(one, { type: 'tick' }, late)).toMatchObject({ state: 'closed', reason: 'prepare_failed' })
})

test('a broken link has one chance, and only the latest connection counts', () => {
  const cut = step(linked.there, { type: 'lost', by: 'host', nonce: 'n1', next: 'n2' }, world)!
  expect(cut.line).toEqual({ epoch: 3, nonce: 'n2', up: { owner: false, host: false }, lostAt: NOW })
  for (const type of ['connected', 'lost'] as const)
    expect(step(cut, { type, by: 'owner', nonce: 'n1', next: 'n9' }, world), 'it means the old one').toBe(cut)
  // To fail once more does not give it more time.
  const again = step(cut, { type: 'lost', by: 'owner', nonce: 'n2', next: 'n3' }, { ...world, now: NOW + 9_000 })!
  expect(again.line).toMatchObject({ nonce: 'n3', lostAt: NOW })
  const at = (now: number) => step(again, { type: 'tick' }, { now, leaseUntil: NOW + 60_000 })!
  expect(at(NOW + RELINK_MS - 1).state).toBe('active')
  expect(at(NOW + RELINK_MS).state).toBe('returning')
  const back = (['owner', 'host'] as const).reduce((t, by) => step(t, { type: 'connected', by, nonce: 'n3' }, world)!, again)
  expect(step(back, { type: 'tick' }, { now: NOW + RELINK_MS, leaseUntil: NOW + 60_000 })!.state).toBe('active')
})

test('both learn how to find each other, and only for as long as they have to', () => {
  const ice = [{ urls: ['stun:x'] }]
  for (const party of ['owner', 'host'] as const) {
    expect(viewFor(party, linked.leaving, false, ice).link).toEqual({ epoch: 3, nonce: 'n1', up: true, ice })
    expect(viewFor(party, linked.back, false, ice)).not.toHaveProperty('link')
    expect(viewFor(party, inState.active, false, ice)).not.toHaveProperty('link')
    expect(viewFor(party, linked.there, false, ice)).not.toHaveProperty('line')
  }
})

test('a visit has one pin, and the owner does not see it before the mascot is back', () => {
  const given = step(inState.active, { type: 'give', by: 'host', pin: 'star' }, world)!
  expect(step(given, { type: 'give', by: 'host', pin: 'star' }, world)).toBe(given)
  expect(step(given, { type: 'give', by: 'host', pin: 'leaf' }, world)).toBeNull()
  expect(viewFor('host', given, false).pin).toBe('star')
  expect(viewFor('owner', given, false).pin).toBeNull()
  expect(viewFor('owner', { ...given, state: 'closed' }, false).pin).toBe('star')
  expect(viewFor('owner', { ...given, state: 'closed', reason: 'dismissed' }, false).reason).toBe('went_home')
})
