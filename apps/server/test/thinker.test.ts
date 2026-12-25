import { expect, test } from 'vitest'
import { newborn } from '../src/growth.ts'
import { moodAfter } from '../src/mood.ts'
import { type Idea, RuleThinker, type ThinkInput, check } from '../src/thinker.ts'
import { traitsOf } from '../src/traits.ts'

const mood = { energy: 64, curiosity: 40, company: 71, space: 5 }
const input: ThinkInput = {
  region: 'self',
  daytime: 'morning',
  character: { traits: traitsOf(crypto.randomUUID(), newborn()), habits: [] },
  mood,
  peers: [{ id: 'p1', bond: 'close', settlesInMinutes: null }],
  events: [{ id: 'e1', kind: 'visit', peer: 'p1', daysAgo: 1, had: ['played', 'petted'] }],
  goals: [],
  allowed: ['rest', 'explore', 'visit', 'play', 'talk', 'revisit'],
}
const idea: Idea = { kind: 'visit', peer: 'p1', because: ['e1'], afterMinutes: 420, lifetimeMinutes: 120 }
const goal = { id: 'g1', kind: 'visit' as const, peer: 'p1', inMinutes: 30, untilMinutes: 200 }

test('an answer counts as a whole or not at all', () => {
  const create = (change: object, more: object = {}) => check({ op: 'create', idea: { ...idea, ...change }, ...more }, input)
  expect(create({})).toEqual({ op: 'create', idea })
  expect(create({ peer: 'p2' })).toBeNull()
  expect(create({ peer: null })).toBeNull()
  expect(create({ because: [] })).toBeNull()
  expect(create({ because: ['e1', 'e9'] })).toBeNull()
  expect(create({ kind: 'dance' })).toBeNull()
  expect(create({ kind: 'rest' })).toBeNull()
  expect(create({ kind: 'rest', peer: null, because: [] })).not.toBeNull()
  expect(create({ afterMinutes: -1 })).toBeNull()
  expect(create({ afterMinutes: 1.5 })).toBeNull()
  expect(create({ lifetimeMinutes: 9999 })).toBeNull()
  expect(create({ say: 'hello' })).toBeNull()
  expect(create({}, { url: 'https://example.com' })).toBeNull()
  expect(check('{"op":"idle"}', input)).toBeNull()
  expect(check(null, input)).toBeNull()
  expect(check({ op: 'create', idea }, { ...input, allowed: ['rest'] })).toBeNull()
})

test('it changes only what it has in mind, and has no more than three things in mind', () => {
  const busy = { ...input, goals: [goal] }
  expect(check({ op: 'create', idea }, busy)).toBeNull()
  expect(check({ op: 'replace', goal: 'g1', idea }, busy)).not.toBeNull()
  expect(check({ op: 'drop', goal: 'g2' }, busy)).toBeNull()
  expect(check({ op: 'defer', goal: 'g1', afterMinutes: 60 }, busy)).not.toBeNull()
  expect(check({ op: 'defer', goal: 'g1', afterMinutes: 200 }, busy)).toBeNull()
  const rest = { ...idea, kind: 'rest', peer: null }
  expect(check({ op: 'create', idea: rest }, { ...input, goals: [1, 2, 3].map((n) => ({ ...goal, id: `g${n}` })) })).toBeNull()
})

/** What comes to its mind in many tries, each of them something that counts. */
async function ideas(change: Partial<ThinkInput>): Promise<Idea[]> {
  const all = { ...input, ...change }
  const answers = await Promise.all(Array.from({ length: 200 }, () => new RuleThinker(Math.random).think(all)))
  for (const answer of answers) expect(check(answer, all)).toEqual(answer)
  return answers.flatMap((answer) => (answer.op === 'create' ? [answer.idea] : []))
}

test('the day after a nice visit it would like to go there again', async () => {
  const again = await ideas({})
  expect(again.length).toBeGreaterThan(10)
  expect(again.length).toBeLessThan(120)
  expect(new Set(again.map(({ kind, peer }) => kind + peer))).toEqual(new Set(['visitp1']))
  expect(await ideas({ daytime: 'night' })).toEqual([])
  expect(await ideas({ events: [{ ...input.events[0]!, daysAgo: 0 }] })).toEqual([])
  expect(await ideas({ events: [{ ...input.events[0]!, had: ['host_out'] }] })).toEqual([])
  expect(await ideas({ events: [] })).toEqual([])
})

test('when a quarrel is about to be over, it goes to make up, and not before', async () => {
  const quarrel = (settlesInMinutes: number): Partial<ThinkInput> => ({
    peers: [{ id: 'p1', bond: 'cross', settlesInMinutes }],
    events: [{ ...input.events[0]!, had: ['quarrelled'] }],
  })
  expect(await ideas(quarrel(2000))).toEqual([])
  const soon = await ideas(quarrel(300))
  expect(soon).toHaveLength(200)
  for (const { kind, afterMinutes } of soon) expect([kind, afterMinutes > 300]).toEqual(['visit', true])
})

test('it would like to play again with the one it is going to see', async () => {
  const [again] = await ideas({ goals: [goal] })
  expect(again).toMatchObject({ kind: 'play', peer: 'p1', afterMinutes: 0, lifetimeMinutes: 260 })
})

test('after a full day it goes to rest early', async () => {
  const full = (had: ThinkInput['events'][number]['had']) => [{ id: 'e1', kind: 'day' as const, peer: null, daysAgo: 0, had }]
  const evening = { daytime: 'evening' as const, mood: { ...mood, energy: 30 } }
  expect((await ideas({ ...evening, events: full(['played', 'went_out']) }))[0]).toMatchObject({ kind: 'rest', because: ['e1'] })
  expect(await ideas({ ...evening, events: full(['petted']) })).toEqual([])
  expect(await ideas({ events: full(['played', 'went_out']) })).toEqual([])
})

test('a mood wears off while nobody is there', () => {
  const felt = { mood: { energy: 15, curiosity: 90, company: 0, space: 60 }, epoch: 1, at: 0 }
  expect(moodAfter(felt, 0, 1)).toEqual(felt.mood)
  expect(moodAfter(felt, 3_600_000, 1).energy).toBeGreaterThan(40)
  expect(moodAfter(felt, 3_600_000, 1).energy).toBeLessThan(55)
  expect(moodAfter(felt, 86_400_000, 1)).toEqual(moodAfter(undefined, 0, 1))
})
