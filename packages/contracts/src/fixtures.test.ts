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

test.each(Object.entries(schemas))('%s.json matches its schema', (name, schema) => {
  const value = JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
  expect(schema.parse(value)).toEqual(value)
})
