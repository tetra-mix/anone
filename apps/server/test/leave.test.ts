import type { Invite } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { expect, test, vi } from 'vitest'
import { doorOf, homeOf, mascotOf } from '../src/env.ts'
import { Person, arrive, call, dismiss, join, pass } from './person.ts'

/** Everything that is still kept under the two IDs, as text. */
async function left(who: Person): Promise<string> {
  const read = (_: unknown, ctx: DurableObjectState) => {
    const tables = ctx.storage.sql
      .exec<{ name: string }>("select name from sqlite_master where type = 'table' and name not like '\\_cf%' escape '\\' and name not like 'sqlite%'")
      .toArray()
    const rows = tables.map(({ name }) => ctx.storage.sql.exec(`select * from ${name}`).toArray())
    return JSON.stringify([rows.flat(), [...ctx.storage.kv.list()]])
  }
  const all = [await runInDurableObject(homeOf(env, who.id), read), await runInDurableObject(mascotOf(env, who.mascot), read)]
  return all.join()
}
const NOTHING = '[[],[]],[[],[]]'
const isGone = (who: Person) => vi.waitFor(async () => expect(await left(who)).toBe(NOTHING), { timeout: 5_000 })

test('whoever leaves is forgotten, and no token works any more', async () => {
  const { aki, ren } = await Person.pair()
  const { epoch } = await aki.claim()
  await aki.say(aki.mascot, epoch, 'ひみつの話')
  await ren.ok('PUT', `/v1/friends/${aki.id}/note`, { note: 'アキへ' })
  await aki.ok<Invite>('POST', '/v1/invites')
  expect(await left(aki)).toContain('ひみつの話')

  await aki.ok('DELETE', '/v1/me')
  for (const [method, path] of [['GET', '/v1/state'], ['DELETE', '/v1/me']] as const) expect(await aki.refused(method, path)).toBe('UNAUTHORIZED')
  await isGone(aki)
  const codes = await runInDurableObject(doorOf(env), (_, ctx) => ctx.storage.sql.exec('select home_id from codes').toArray())
  expect(codes).not.toContainEqual({ home_id: aki.id })
  const { friends, visits } = await ren.state()
  expect([friends, visits]).toEqual([[], []])
  expect(await left(ren)).not.toContain(aki.id)
})

test('the same mascot can come back, as someone new', async () => {
  const { aki, ren } = await Person.pair()
  await aki.ok('DELETE', '/v1/me')
  await isGone(aki)
  const response = await join({ name: 'アキ', mascotId: aki.mascot, code: (await ren.ok<Invite>('POST', '/v1/invites')).code })
  expect(response.status).toBe(201)
  expect((await ren.state()).friends.map((friend) => friend.mascotId)).toEqual([aki.mascot])
})

test('a mascot that is out goes as well, and its host is told', async () => {
  const { aki, ren } = await Person.pair()
  const { visit, lease } = await arrive(aki, ren)
  await aki.ok('DELETE', '/v1/me')
  await isGone(aki)
  expect(await ren.visit(visit.id)).toMatchObject({ state: 'closed' })
  expect((await ren.call('POST', `/v1/mascots/${aki.mascot}/lease/renew`, { epoch: lease.epoch })).ok).toBe(false)
})

test('whoever leaves while it sets out leaves no room taken', async () => {
  const { aki, ren } = await Person.pair()
  await aki.claim()
  await runInDurableObject(homeOf(env, ren.id), (home) => {
    const receive = home.receive.bind(home)
    home.receive = (async (...args: Parameters<typeof receive>) => {
      const there = receive(...args)
      await mascotOf(env, aki.mascot).leave(aki.id)
      return there
    }) as unknown as typeof home.receive
  })
  await runInDurableObject(mascotOf(env, aki.mascot), async (mascot, ctx) => {
    ctx.storage.kv.put('plans', { wish: 0, seen: 0, spoken: 0 })
    await mascot.alarm()
  })
  expect(await left(ren)).not.toContain('visitId')
})

test('a guest goes home from someone who has left', async () => {
  const { aki, ren } = await Person.pair()
  const { visit } = await arrive(aki, ren)
  await ren.ok('DELETE', '/v1/me')
  await isGone(ren)
  await pass(aki.mascot, 61_000)
  expect(await aki.visit(visit.id)).toMatchObject({ state: 'closed' })
  await aki.claim()
})

test('goes on until every friend knows', async () => {
  const { aki, ren } = await Person.pair()
  await runInDurableObject(homeOf(env, ren.id), (home) => void (home.forget = () => { throw new Error('it is not there') }))
  await aki.ok('DELETE', '/v1/me')
  await vi.waitFor(() =>
    runInDurableObject(homeOf(env, aki.id), (_, ctx) => expect(ctx.storage.sql.exec('select tries from farewells').one().tries).toBe(1)),
  )
  // Only whom to tell is left.
  expect(await left(aki)).not.toContain('アキ","mascotId')
  expect((await call('GET', '/v1/state', undefined, { authorization: `Bearer ${aki.account.token}` })).status).toBe(401)
  await runInDurableObject(homeOf(env, ren.id), (home) => void delete (home as Partial<typeof home>).forget)
  await runInDurableObject(homeOf(env, aki.id), async (home) => {
    home.now = () => Date.now() + 60_000
    await home.alarm()
  })
  expect(await left(aki)).toBe(NOTHING)
  expect((await ren.state()).friends).toEqual([])
})

test('what is known of a visit ends after a month, also when nothing else happens', async () => {
  const { aki, ren } = await Person.pair()
  const { visit } = await arrive(aki, ren)
  await dismiss(ren, visit)
  const trips = () => runInDurableObject(mascotOf(env, aki.mascot), (_, ctx) => ctx.storage.sql.exec('select id from trips').toArray().length)
  expect(await trips()).toBe(1)
  await runInDurableObject(mascotOf(env, aki.mascot), async (mascot) => {
    await mascot.thinkElsewhere(true)
    const now = Date.now() + 30 * 24 * 3_600_000 + 1_000
    mascot.now = () => now
    await mascot.alarm()
  })
  expect(await trips()).toBe(0)
})
