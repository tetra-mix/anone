import type { Visit, Ways } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { afterEach, beforeEach, describe, expect, test, vi } from 'vitest'
import { mascotOf } from '../src/env.ts'
import { iceOf } from '../src/ice.ts'
import { CONNECT_MS } from '../src/visit.ts'
import { Person, newId, pass } from './person.ts'

const MINUTE = 60_000
const stun = { urls: ['stun:stun.cloudflare.com:3478'] }
/** As Cloudflare answers. */
const answer = (n: number) => ({
  iceServers: [
    { urls: ['stun:stun.cloudflare.com:3478', 'stun:stun.cloudflare.com:443'] },
    { urls: ['turn:turn.cloudflare.com:3478?transport=udp', 'turns:turn.cloudflare.com:443?transport=tcp'], username: `name${n}`, credential: `word${n}` },
  ],
})
const relay = (n: number) => answer(n).iceServers[1]
const key = { ...env, TURN_KEY_ID: 'the-key', TURN_KEY_SECRET: 'the-secret' }

const noted = vi.fn()
const asked = vi.fn<(url: string, init: RequestInit) => Promise<Response>>()
beforeEach(() => {
  let n = 0
  asked.mockImplementation(async () => Response.json(answer(++n), { status: 201 }))
  vi.stubGlobal('fetch', asked)
  vi.stubGlobal('console', { ...console, error: noted })
})
afterEach(() => {
  asked.mockReset()
  vi.unstubAllGlobals()
  noted.mockReset()
})
const ttls = () => asked.mock.calls.map(([, init]) => JSON.parse(init.body as string).ttl as number)

describe('what helps two PCs to find each other', () => {
  test('is only their own addresses without a key', async () => {
    expect(await iceOf(env, MINUTE)).toEqual({ ice: [stun], isWhole: true })
    expect(asked).not.toHaveBeenCalled()
  })

  test('has a relay with one, for as long as it is needed and no longer than there can be', async () => {
    expect(await iceOf(key, 30 * MINUTE)).toEqual({ ice: [stun, relay(1)], isWhole: true })
    const [url, init] = asked.mock.calls[0]!
    expect(url).toBe('https://rtc.live.cloudflare.com/v1/turn/keys/the-key/credentials/generate-ice-servers')
    expect(new Headers(init.headers).get('authorization')).toBe('Bearer the-secret')
    await iceOf(key, 1)
    await iceOf(key, 1e12)
    expect(ttls()).toEqual([1_800, 60, 172_800])
  })

  test.each([
    ['refuses', async () => new Response('the-secret', { status: 500 })],
    ['is away', async () => Promise.reject(new Error('lost'))],
    ['says nonsense', async () => new Response('?')],
    ['has none', async () => Response.json({ iceServers: [stun] })],
  ])('does without when Cloudflare %s', async (_, how) => {
    asked.mockImplementation(how)
    expect(await iceOf(key, MINUTE)).toEqual({ ice: [stun], isWhole: false })
    expect(noted).toHaveBeenCalledOnce()
    expect(JSON.stringify(noted.mock.calls)).not.toContain('the-secret')
  })
})

describe('a relay for a visit', () => {
  const ways = (visit: Visit, nonce = visit.link!.nonce) => ['POST', `/v1/mascots/${visit.mascotId}/visits/${visit.id}/ways`, { nonce }] as const

  async function leaves() {
    const { aki, ren } = await Person.pair()
    for (const one of [aki, ren]) {
      await one.disconnect()
      await one.connect(true)
    }
    await aki.claim()
    await runInDurableObject(mascotOf(env, aki.mascot), (mascot) => void Object.assign(mascot, { env: key }))
    return { aki, ren, visit: await aki.ok<Visit>('POST', '/v1/visits', { hostId: ren.id }) }
  }

  test('each of the two gets one of their own, and the same again', async () => {
    const { aki, ren, visit } = await leaves()
    const mine = await aki.ok<Ways>(...ways(visit))
    expect(mine.ice).toEqual([stun, relay(1)])
    expect((await ren.ok<Ways>(...ways(visit))).ice).toEqual([stun, relay(2)])
    expect(await aki.ok<Ways>(...ways(visit))).toEqual(mine)
    expect(asked).toHaveBeenCalledTimes(2)
    // At least the shortest stay, and at most a good deal of a day.
    for (const ttl of ttls()) {
      expect(ttl).toBeGreaterThan(25 * 60)
      expect(ttl).toBeLessThan(12 * 3_600)
    }
    expect(JSON.stringify(await aki.state()), 'nobody else gets to see it').not.toContain('word1')
    await runInDurableObject(mascotOf(env, aki.mascot), (_, ctx) => {
      const trips = ctx.storage.sql.exec('select * from trips').toArray()
      expect(JSON.stringify([trips, [...ctx.storage.kv.list()]])).not.toMatch(/word\d/)
    })
  })

  test('nobody else gets one, and nobody when it is over', async () => {
    const { aki, visit } = await leaves()
    const mio = await Person.join('ミオ')
    expect(await mio.refused(...ways(visit))).toBe('NOT_FOUND')
    expect(await aki.refused(...ways(visit, newId()))).toBe('CONFLICT')
    await pass(aki.mascot, CONNECT_MS)
    expect(await aki.refused(...ways(visit))).toBe('CONFLICT')
    expect(asked).not.toHaveBeenCalled()
  })

  test('is asked for once more when there was none', async () => {
    const { aki, visit } = await leaves()
    asked.mockImplementationOnce(async () => new Response(null, { status: 500 }))
    expect((await aki.ok<Ways>(...ways(visit))).ice).toEqual([stun])
    expect((await aki.ok<Ways>(...ways(visit))).ice).toEqual([stun, relay(1)])
  })
})
