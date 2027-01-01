import { readFileSync } from 'node:fs'
import { expect, test } from 'vitest'
import * as contracts from './index.ts'

// anone-core reads the same files, so a change that only one side knows fails on the other.
const schemas = {
  state: contracts.state,
  event: contracts.event,
  event_turn: contracts.event,
  turns: contracts.turns,
  send_turn: contracts.sendTurn,
  account: contracts.account,
  invite: contracts.invite,
  lease: contracts.lease,
  error: contracts.apiError,
  new_account: contracts.createAccount,
  lived: contracts.lived,
}
/** Only between apps and servers that both know of links. They are not published yet. */
const unpublished = { visit_link: contracts.visit, visit_iroh: contracts.visit, ways: contracts.ways, ways_iroh: contracts.ways, signal: contracts.signal, event_signal: contracts.event }

test('a look names official parts, and nothing else', () => {
  const look = { version: 2, characterId: 'human-v1', parts: { hair: 'hair-bob@1', nose: null }, morphs: {}, materials: {} }
  const accepts = (change: object) => contracts.look.safeParse({ ...look, ...change }).success
  expect(accepts({})).toBe(true)
  expect(accepts({ parts: { hair: 'https://example.com/hair.glb' } })).toBe(false)
  expect(accepts({ parts: { hair: '../hair@1' } })).toBe(false)
  expect(accepts({ parts: { hair: 'hair-bob' } })).toBe(false)
  expect(accepts({ materials: { hair: { color: 'url(x)' } } })).toBe(false)
  expect(accepts({ morphs: { faceWidth: 9 } })).toBe(false)
  expect(accepts({ morphs: Object.fromEntries(Array.from({ length: 65 }, (_, i) => [`m${i}`, 0])) })).toBe(false)
  expect(accepts({ accessories: { headwear: { asset: 'beanie', materials: { Main: { color: '#d8504d' } } } } })).toBe(true)
  expect(accepts({ accessories: { headwear: { asset: 'https://example.com/hat.glb' } } })).toBe(false)
  expect(accepts({ accessories: { headwear: { asset: 'beanie', transform: { scale: [9, 9, 9] } } } })).toBe(false)
})

test.each(Object.entries({ ...schemas, ...unpublished }))('%s.json matches its schema', (name, schema) => {
  const value = JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
  expect(schema.parse(value)).toEqual(value)
})

const read = (path: string) => JSON.parse(readFileSync(new URL(`../fixtures/${path}.json`, import.meta.url), 'utf8'))

/** Pins are gone. An app from before reads that there are none. */
const EMPTIED = ['state.memories[0]', 'state.visits[0].pin']

/** Everything that `old` has is still there, as the same kind of thing. */
function expectStillThere(now: unknown, old: unknown, path: string) {
  if (old === null || EMPTIED.includes(path)) return
  if (Array.isArray(old)) {
    if (old.length) expectStillThere((now as unknown[])[0], old[0], `${path}[0]`)
  } else if (typeof old === 'object') {
    for (const [key, value] of Object.entries(old!)) expectStillThere((now as Record<string, unknown>)?.[key], value, `${path}.${key}`)
  } else expect(typeof now, path).toBe(typeof old)
}

// An app is not updated together with the server. If this fails, PROTOCOL has to go up, and the published files are to be made new.
test.each(Object.entries(schemas))('%s: the versions out there still understand each other', (name, schema) => {
  const published = read(`published/${name}`)
  expect(schema.parse(published)).toEqual(published)
  expectStillThere(read(name), published, name)
})
