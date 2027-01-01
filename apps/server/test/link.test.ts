import type { Event, Link, Signal, Visit } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { describe, expect, test, vi } from 'vitest'
import { homeOf, mascotOf } from '../src/env.ts'
import { CONNECT_MS, RELINK_MS } from '../src/visit.ts'
import { Person, arrive, newId, pass, setOut } from './person.ts'

/** Both apps think for their mascots themselves. */
async function pair() {
  const { aki, ren } = await Person.pair()
  for (const one of [aki, ren]) {
    await one.disconnect()
    await one.connect(true)
  }
  await aki.claim()
  return { aki, ren }
}

const goes = (aki: Person, ren: Person) => aki.ok<Visit>('POST', '/v1/visits', { hostId: ren.id })
const report = (who: Person, visit: Visit, action: 'connected' | 'lost', link: Link | undefined = visit.link) =>
  who.ok<Visit>('POST', `/v1/mascots/${visit.mascotId}/visits/${visit.id}/actions`, { action, nonce: link!.nonce })
const signals = (who: Person) => who.events.filter((e): e is Extract<Event, { type: 'signal' }> => e.type === 'signal')
const path = (visit: Visit) => `/v1/mascots/${visit.mascotId}/visits/${visit.id}/signal`
const offer = (visit: Visit, sdp = 'v=0'): Signal => ({ nonce: visit.link!.nonce, kind: 'offer', sdp })

async function there() {
  const { aki, ren } = await pair()
  const leaves = await goes(aki, ren)
  await report(ren, leaves, 'connected')
  await report(aki, leaves, 'connected')
  const visit = await aki.act(leaves, 'hidden')
  expect(visit.state).toBe('active')
  return { aki, ren, visit, lease: await ren.claim(aki.mascot) }
}

/** All that the server has written down, for everyone. */
async function written(...people: Person[]) {
  const all: unknown[] = []
  const dump = (_: unknown, ctx: DurableObjectState) => {
    const tables = ctx.storage.sql.exec<{ name: string }>("select name from sqlite_master where type = 'table' and name not like '\\_cf%' escape '\\'")
    for (const { name } of tables.toArray()) all.push(ctx.storage.sql.exec(`select * from "${name}"`).toArray())
    all.push([...ctx.storage.kv.list()])
  }
  for (const one of people) {
    await runInDurableObject(homeOf(env, one.id), dump)
    await runInDurableObject(mascotOf(env, one.mascot), dump)
  }
  return JSON.stringify(all)
}

describe('a visit with the head at home', () => {
  test('goes there when both PCs have found each other, and home when the head wants to', async () => {
    const { aki, ren } = await pair()
    const leaves = await goes(aki, ren)
    expect(leaves).toMatchObject({ state: 'connecting', hostId: ren.id, link: { up: false } })
    expect((await goes(aki, ren)).id, 'the answer was lost').toBe(leaves.id)
    // It is still at home, and its lease goes on.
    const lease = await aki.claim()
    await aki.ok('POST', `/v1/mascots/${aki.mascot}/lease/renew`, { epoch: lease.epoch })
    expect(await ren.refused('POST', `/v1/mascots/${aki.mascot}/lease/claim`)).toBe('NOT_HERE')
    await report(aki, leaves, 'connected')
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/visits/${leaves.id}/actions`, { action: 'hidden' })).toBe('CONFLICT')
    expect((await report(ren, leaves, 'connected')).link).toMatchObject({ up: true })
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/lease/claim`), 'it says goodbye').toBe('NOT_HERE')
    expect((await aki.act(leaves, 'hidden')).state).toBe('active')
    await ren.claim(aki.mascot)

    const back = await aki.ok<Visit>('POST', `/v1/mascots/${aki.mascot}/visits/${leaves.id}/actions`, { action: 'leave' })
    expect(back).toMatchObject({ state: 'returning' })
    expect(back.link).toBeUndefined()
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/lease/claim`), 'Ren may still show it').toBe('NOT_HERE')
    await ren.act(leaves, 'hidden')
    await aki.claim()
  })

  test('the other PC gets what it needs, and the server keeps nothing of it', async () => {
    const { aki, ren } = await pair()
    const visit = await goes(aki, ren)
    await aki.ok('POST', path(visit), offer(visit, 'secret-address'))
    await ren.ok('POST', path(visit), { ...offer(visit, 'other-address'), kind: 'answer' })
    await vi.waitFor(() => expect(signals(aki)).toHaveLength(1))
    expect(signals(ren)).toEqual([{ type: 'signal', visitId: visit.id, signal: offer(visit, 'secret-address') }])
    expect(signals(aki)[0]!.signal).toMatchObject({ kind: 'answer', sdp: 'other-address' })
    expect(await written(aki, ren)).not.toMatch(/(secret|other)-address/)

    expect(await ren.refused('POST', path(visit), offer(visit)), 'only the owner offers').toBe('INVALID')
    expect(await aki.refused('POST', path(visit), { ...offer(visit), nonce: newId() })).toBe('CONFLICT')
    const mio = await Person.join('ミオ')
    expect(await mio.refused('POST', path(visit), offer(visit))).toBe('NOT_FOUND')
    await ren.disconnect()
    expect(await aki.refused('POST', path(visit), offer(visit))).toBe('UNAVAILABLE')
  })

  test('comes to nothing when they do not find each other', async () => {
    const { aki, ren } = await pair()
    const visit = await goes(aki, ren)
    await pass(aki.mascot, CONNECT_MS)
    expect(await aki.visit(visit.id)).toMatchObject({ state: 'closed', reason: 'prepare_failed' })
    expect(await aki.refused('POST', '/v1/visits', { hostId: ren.id }), 'not again at once').toBe('TOO_MANY')
    await pass(aki.mascot, 60_000)
    expect((await goes(aki, ren)).state).toBe('connecting')
  })

  test('waits for its head, and goes home without it', async () => {
    const { aki, ren, visit } = await there()
    const cut = await report(ren, visit, 'lost')
    expect(cut).toMatchObject({ state: 'active', link: { up: false, epoch: visit.link!.epoch } })
    expect(cut.link!.nonce).not.toBe(visit.link!.nonce)
    await report(aki, cut, 'connected')
    await report(ren, cut, 'connected')
    await pass(aki.mascot, RELINK_MS)
    expect(await ren.visit(visit.id)).toMatchObject({ state: 'active', link: { up: true } })

    await report(ren, cut, 'lost')
    await pass(aki.mascot, RELINK_MS)
    expect((await ren.visit(visit.id))!.state).toBe('returning')
    // Ren's PC is gone as well, so the lease has to end first.
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/lease/claim`)).toBe('NOT_HERE')
    await pass(aki.mascot, 60_000)
    await aki.claim()
  })

  test('ends with the friendship, and nothing more is handed on', async () => {
    const { aki, ren, visit } = await there()
    await ren.ok('DELETE', `/v1/friends/${aki.id}`)
    expect((await aki.visit(visit.id))!.state).toBe('returning')
    expect(await aki.refused('POST', path(visit), offer(visit))).toBe('CONFLICT')
  })

  test('two requests at once make one visit', async () => {
    const { aki, ren } = await pair()
    await Promise.all([1, 2, 3].map(() => aki.call('POST', '/v1/visits', { hostId: ren.id })))
    expect((await aki.state()).visits).toHaveLength(1)
  })
})

describe('who thinks for a mascot', () => {
  test('the server does nothing of its own accord for one that thinks at home', async () => {
    const { aki, ren } = await pair()
    expect(await setOut(aki)).toBeUndefined()
    await runInDurableObject(mascotOf(env, aki.mascot), async (mascot) => {
      mascot.thinker = { think: () => expect.unreachable('it thinks') }
      for (let hour = 0; hour < 24; hour++) {
        const now = mascot.now() + 3_600_000
        mascot.now = () => now
        await mascot.alarm()
        await mascot.thought
      }
    })
    expect((await aki.state()).visits).toEqual([])
    const { epoch } = await aki.claim()
    const turn = { id: newId(), mascotId: aki.mascot, epoch, text: 'ねえ' }
    expect(await aki.refused('POST', '/v1/turns', turn), 'it is not for the server').toBe('UNAVAILABLE')
    expect(await written(aki, ren)).not.toContain('ねえ')
  })

  test('one that thinks at home goes only where it can be reached', async () => {
    const { aki, ren } = await pair()
    await ren.disconnect()
    await ren.connect(false)
    expect(await aki.refused('POST', '/v1/visits', { hostId: ren.id })).toBe('UNAVAILABLE')
    expect(await aki.refused('POST', '/v1/visits', { hostId: newId() })).toBe('NOT_FOUND')
    expect(await ren.refused('POST', '/v1/visits', { hostId: aki.id }), 'the server thinks for it').toBe('CONFLICT')
  })

  test('one that thinks on the server visits as before, and answers there', async () => {
    const { aki, ren } = await pair()
    await aki.disconnect()
    await aki.connect(false)
    const { visit, lease } = await arrive(aki, ren)
    expect(visit.link).toBeUndefined()
    expect((await ren.say(aki.mascot, lease.epoch, 'こんにちは')).status).toBe('done')
  })

  test('with an app from before, the visit ends and the server thinks again', async () => {
    const { aki, ren, visit } = await there()
    await aki.disconnect()
    await aki.connect(false)
    await vi.waitFor(async () => expect((await ren.visit(visit.id))!.state).toBe('returning'))
    await ren.act(visit, 'hidden')
    await aki.claim()
    await pass(aki.mascot, 3 * 3_600_000)
    expect((await setOut(aki))?.state).toBe('preparing')
  })

  test('an app that knows nothing of links does not see that they connect', async () => {
    const { aki, ren } = await pair()
    await goes(aki, ren)
    const response = await aki.call('GET', '/v1/state')
    expect((await response.json<{ visits: Visit[] }>()).visits[0]!.state).toBe('connecting')
    await runInDurableObject(homeOf(env, aki.id), (home) => expect(home.state().visits[0]!.state).toBe('preparing'))
  })

  test('only what the person there has said goes by the server, not what has happened', async () => {
    const { aki, ren, visit, lease } = await there()
    await ren.ok('PUT', `/v1/mascots/${aki.mascot}/visits/${visit.id}/reply`, { note: 'また来てね' })
    const deeds = { strokes: 1, bothers: 0, plays: 1, chats: 1, quarrels: 0, talks: 0, moves: 0, naps: 0, busy: 0 }
    await ren.ok('PUT', `/v1/mascots/${aki.mascot}/lived`, { epoch: lease.epoch, deeds })
    await ren.act(visit, 'dismiss')
    await ren.act(visit, 'hidden')
    await pass(aki.mascot, 30_000)
    expect((await aki.state()).tales.map(({ kind }) => kind)).toEqual(['message'])
    // How they get along is still kept there, because both PCs have to show the same.
    await runInDurableObject(mascotOf(env, aki.mascot), (_, ctx) => {
      expect(ctx.storage.kv.get<{ grown: number }[]>('ties')![0]!.grown).toBe(4)
      expect(ctx.storage.sql.exec('select * from episodes').toArray()).toEqual([])
    })
  })
})
