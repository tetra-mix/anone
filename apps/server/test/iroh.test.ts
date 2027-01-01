import type { Visit, Ways } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { describe, expect, test } from 'vitest'
import { mascotOf } from '../src/env.ts'
import { RELINK_MS } from '../src/visit.ts'
import { Person, newId, pass } from './person.ts'

const RELAYS = ['https://one.example.com', 'https://two.example.com']
const irohEnv = { ...env, IROH_RELAYS: RELAYS.join(' '), IROH_RELAY_TOKEN: 'the-token' }
const KEYS = { aki: 'a1'.repeat(32), ren: 'b2'.repeat(32), new: 'c3'.repeat(32) }

async function pair(keys: { aki: string | null; ren: string | null } = KEYS, settings: object = irohEnv) {
  const { aki, ren } = await Person.pair()
  await again(aki, keys.aki)
  await again(ren, keys.ren)
  for (const one of [aki, ren]) await runInDurableObject(mascotOf(env, one.mascot), (mascot) => void Object.assign(mascot, { env: settings }))
  await aki.claim()
  return { aki, ren }
}

/** The app starts again, and may have another key. */
async function again(who: Person, key = who.key) {
  await who.disconnect()
  who.key = key
  await who.connect(true)
}

const goes = (who: Person, to: Person) => who.ok<Visit>('POST', '/v1/visits', { hostId: to.id })
const path = (visit: Visit, what: string) => `/v1/mascots/${visit.mascotId}/visits/${visit.id}/${what}`
const ways = (visit: Visit, nonce = visit.link!.nonce) => ['POST', path(visit, 'ways'), { nonce }] as const
const report = (who: Person, visit: Visit, action: 'connected' | 'lost') =>
  who.ok<Visit>('POST', path(visit, 'actions'), { action, nonce: visit.link!.nonce })

async function there() {
  const { aki, ren } = await pair()
  const leaves = await goes(aki, ren)
  await report(ren, leaves, 'connected')
  await report(aki, leaves, 'connected')
  return { aki, ren, visit: await aki.act(leaves, 'hidden') }
}

describe('a visit by iroh', () => {
  test('tells each of the two the key of the other, and nobody else', async () => {
    const { aki, ren } = await pair()
    const visit = await goes(aki, ren)
    expect(visit.link).toMatchObject({ way: 'iroh' })
    expect((await ren.visit(visit.id))!.link).toMatchObject({ way: 'iroh' })
    const known = { relays: RELAYS, token: 'the-token' }
    expect(await aki.ok<Ways>(...ways(visit))).toEqual({ ice: [], iroh: { peer: KEYS.ren, ...known } })
    expect(await ren.ok<Ways>(...ways(visit))).toEqual({ ice: [], iroh: { peer: KEYS.aki, ...known } })

    const mio = await Person.join('ミオ')
    expect(await mio.refused(...ways(visit))).toBe('NOT_FOUND')
    expect(await aki.refused(...ways(visit, newId()))).toBe('CONFLICT')
    const states = JSON.stringify([await aki.state(), await ren.state()])
    for (const secret of [KEYS.aki, KEYS.ren, 'the-token']) expect(states).not.toContain(secret)
    const offer = { nonce: visit.link!.nonce, kind: 'offer', sdp: 'v=0' }
    expect(await aki.refused('POST', path(visit, 'signal'), offer), 'it does not change to the other way').toBe('INVALID')
  })

  test.each([
    ['the one who goes', { ...KEYS, aki: null }, irohEnv],
    ['the one who is visited', { ...KEYS, ren: null }, irohEnv],
    ['the server', KEYS, env],
    ['someone who has sent no key but something else', { ...KEYS, ren: 'nonsense' }, irohEnv],
  ])('is none when %s does not know it', async (_, keys, settings) => {
    const { aki, ren } = await pair(keys, settings)
    const visit = await goes(aki, ren)
    expect(visit.link).not.toHaveProperty('way')
    expect(await aki.ok<Ways>(...ways(visit))).not.toHaveProperty('iroh')
    await aki.ok('POST', path(visit, 'signal'), { nonce: visit.link!.nonce, kind: 'offer', sdp: 'v=0' })
  })

  test('goes on with the same key after the app was closed for a moment', async () => {
    const { aki, ren, visit } = await there()
    await aki.disconnect()
    expect(await ren.refused(...ways(visit)), 'nobody is there').toBe('UNAVAILABLE')
    await again(aki)
    const now = (await ren.visit(visit.id))!
    expect(now).toMatchObject({ state: 'active', link: { nonce: visit.link!.nonce, up: true } })
  })

  test('a new key cuts off whoever has the old one', async () => {
    const { aki, ren, visit } = await there()
    await again(aki, KEYS.new)
    const now = (await ren.visit(visit.id))!
    expect(now).toMatchObject({ state: 'active', link: { way: 'iroh', up: false, epoch: visit.link!.epoch } })
    expect(now.link!.nonce).not.toBe(visit.link!.nonce)
    expect(await ren.refused(...ways(visit)), 'the old connection').toBe('CONFLICT')
    expect((await ren.ok<Ways>(...ways(now))).iroh!.peer).toBe(KEYS.new)
    await report(aki, now, 'connected')
    await report(ren, now, 'connected')
    await pass(aki.mascot, RELINK_MS)
    expect((await ren.visit(visit.id))!.state).toBe('active')

    // And the same when it is the PC where the guest is.
    await again(ren, KEYS.ren.replace('b2', 'd4'))
    expect((await aki.visit(visit.id))!.link).toMatchObject({ up: false })
  })

  test('ends with the friendship', async () => {
    const { aki, ren, visit } = await there()
    await ren.ok('DELETE', `/v1/friends/${aki.id}`)
    expect(await aki.refused(...ways(visit))).toBe('CONFLICT')
  })
})
