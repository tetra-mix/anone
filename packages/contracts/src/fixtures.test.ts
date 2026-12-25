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
  request_visit: contracts.requestVisit,
}

test.each(Object.entries(schemas))('%s.json matches its schema', (name, schema) => {
  const value = JSON.parse(readFileSync(new URL(`../fixtures/${name}.json`, import.meta.url), 'utf8'))
  expect(schema.parse(value)).toEqual(value)
})
