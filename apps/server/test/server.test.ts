import type { Invite, Visit } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { describe, expect, test, vi } from 'vitest'
import { homeOf, mascotOf } from '../src/env.ts'
import { Person, arrive, call, newId, pass } from './person.ts'

describe('joining', () => {
  test('needs a code', async () => {
    const join = (code: string) => call('POST', '/v1/accounts', { name: 'x', mascotName: 'y', code })
    expect((await join('wrong')).status).toBe(403)
    expect((await join(`${newId()}.${'a'.repeat(32)}`)).status).toBe(403)
  })

  test('an invite works once and makes two friends', async () => {
    const aki = await Person.join('アキ')
    const { code } = await aki.ok<Invite>('POST', '/v1/invites')
    expect(await aki.refused('POST', '/v1/friends', { code })).toBe('BAD_CODE')
    const ren = await Person.join('レン', code)
    expect((await aki.state()).friends).toMatchObject([{ userId: ren.id, receive: 'ask' }])
    expect((await ren.state()).friends).toMatchObject([{ userId: aki.id, receive: 'ask' }])
    const third = await Person.join('ユウ')
    expect(await third.refused('POST', '/v1/friends', { code })).toBe('BAD_CODE')
  })

  test('nothing is answered without the token', async () => {
    expect((await call('GET', '/v1/state')).status).toBe(401)
    const { aki } = await Person.pair()
    const forged = `${aki.id}.${'a'.repeat(32)}`
    expect((await call('GET', '/v1/state', undefined, { authorization: `Bearer ${forged}` })).status).toBe(401)
  })
})

describe('the round trip', () => {
  test('visit, pin, home', async () => {
    const { aki, ren } = await Person.pair()
    const { visit, lease } = await arrive(aki, ren, { note: '紙飛行機の続き、気になってるんだって' })
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/lease/claim`)).toBe('NOT_HERE')
    expect((await ren.visit(visit.id))?.note).toBe('紙飛行機の続き、気になってるんだって')

    await ren.ok('PUT', `/v1/mascots/${aki.mascot}/visits/${visit.id}/pin`, { pin: 'paper-plane' })
    expect((await ren.visit(visit.id))?.pin).toBe('paper-plane')
    expect((await aki.visit(visit.id))?.pin).toBeNull()

    expect((await aki.act(visit, 'recall')).state).toBe('returning')
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/lease/claim`)).toBe('NOT_HERE')
    expect(
      await ren.refused('POST', `/v1/mascots/${aki.mascot}/lease/renew`, { epoch: lease.epoch }),
    ).toBe('LEASE_LOST')

    expect((await ren.act(visit, 'hidden')).state).toBe('closed')
    await aki.claim()
    expect((await aki.state()).memories).toMatchObject([{ giverId: ren.id, pin: 'paper-plane', worn: true }])
    expect((await ren.state()).memories).toMatchObject([{ giverId: ren.id, mascotId: aki.mascot }])
    expect(aki.events.some((e) => e.type === 'changed')).toBe(true)
  })

  test('a second pin waits beside the first, and only one is worn', async () => {
    const { aki, ren } = await Person.pair()
    const given: Visit[] = []
    for (const pin of ['star', 'leaf']) {
      const { visit } = await arrive(aki, ren)
      await ren.ok('PUT', `/v1/mascots/${aki.mascot}/visits/${visit.id}/pin`, { pin })
      await ren.act(visit, 'dismiss')
      await ren.act(visit, 'hidden')
      given.push(visit)
    }
    const worn = async () => (await aki.state()).memories.filter((m) => m.worn).map((m) => m.pin)
    expect(await worn()).toEqual(['star'])
    await aki.ok('PATCH', `/v1/memories/${given[1]!.id}`, { worn: true })
    expect(await worn()).toEqual(['leaf'])
    expect(await ren.refused('PATCH', `/v1/memories/${given[1]!.id}`, { worn: true })).toBe('NOT_FOUND')
  })
})

test('a mascot looks the same on a visit, and only its owner dresses it', async () => {
  const { aki, ren } = await Person.pair()
  const look = (hair: string) => ({ version: 2, characterId: 'human-v1', parts: { hair }, morphs: {}, materials: {} })
  const path = `/v1/mascots/${aki.mascot}/look`
  await aki.ok('PUT', path, { look: look('hair-bob@1') })
  expect((await aki.state()).me.look).toEqual(look('hair-bob@1'))
  const { visit } = await arrive(aki, ren)
  expect((await ren.visit(visit.id))?.look).toEqual(look('hair-bob@1'))

  await aki.ok('PUT', path, { look: look('hair-long@1') })
  expect(await ren.visit(visit.id)).toMatchObject({ state: 'active', look: look('hair-long@1') })
  expect(await ren.refused('PUT', path, { look: look('hair-bob@1') })).toBe('NOT_FOUND')
  expect(await aki.refused('PUT', path, { look: look('https://example.com/x') })).toBe('INVALID')
})

describe('waiting', () => {
  test('the mascot stays home until the host is there', async () => {
    const { aki, ren } = await Person.pair()
    await ren.ok('PATCH', `/v1/friends/${aki.id}`, { receive: 'auto' })
    await ren.disconnect()
    const asked = await aki.send(ren)
    expect(asked).toMatchObject({ state: 'requested', hostOk: true })
    await aki.claim()
    await pass(aki.mascot, 3 * 3_600_000)
    expect((await aki.visit(asked.id))?.state).toBe('requested')

    await ren.connect()
    await vi.waitFor(async () => expect((await aki.visit(asked.id))?.state).toBe('preparing'))
    // The owner's PC is off. The lease has ended long ago, so nobody has to report.
    expect((await ren.act(asked, 'ready')).state).toBe('active')
  })

  test('a request ends after twelve hours', async () => {
    const { aki, ren } = await Person.pair()
    const asked = await aki.send(ren)
    await pass(aki.mascot, 12 * 3_600_000)
    expect(await ren.visit(asked.id)).toMatchObject({ state: 'closed', reason: 'expired' })
  })

  test('a request does not take the place of a guest, and the next one comes when there is room', async () => {
    const { aki, ren } = await Person.pair()
    const yuu = await Person.join('ユウ', (await ren.ok<Invite>('POST', '/v1/invites')).code)
    await yuu.connect()
    await aki.send(ren)
    const { visit } = await arrive(yuu, ren)

    const [waiting] = (await aki.state()).visits
    expect(await ren.act(waiting!, 'accept')).toMatchObject({ state: 'requested', hostOk: true })
    await yuu.act(visit, 'recall')
    await ren.act(visit, 'hidden')
    await vi.waitFor(async () => expect((await aki.visit(waiting!.id))?.state).toBe('preparing'))
  })

  test('a host can invite a mascot, and the owner decides', async () => {
    const { aki, ren } = await Person.pair()
    const asked = await ren.ok<Visit>('POST', `/v1/mascots/${aki.mascot}/visits`, {
      ...aki.ask(ren),
      note: 'not mine to give',
    })
    expect(asked).toMatchObject({ startedBy: 'host', ownerOk: false, hostOk: true, note: null })
    expect((await aki.act(asked, 'accept')).state).toBe('preparing')
  })
})

describe('leases', () => {
  test('a new claim ends the old one', async () => {
    const aki = await Person.join('アキ')
    const first = await aki.claim()
    const second = await aki.claim()
    const renew = `/v1/mascots/${aki.mascot}/lease/renew`
    expect(await aki.refused('POST', renew, { epoch: first.epoch })).toBe('LEASE_LOST')
    expect(await aki.ok('POST', renew, { epoch: second.epoch })).toMatchObject({ epoch: second.epoch })
  })

  test('a lease never outlives the stay', async () => {
    const { aki, ren } = await Person.pair()
    await arrive(aki, ren, { minutes: 15 })
    for (let minute = 0; minute < 14; minute++) {
      await pass(aki.mascot, 60_000)
      await ren.claim(aki.mascot)
    }
    await pass(aki.mascot, 30_000)
    expect((await ren.claim(aki.mascot)).validForMs).toBeLessThanOrEqual(30_000)
  })

  test('the mascot comes home when the host is gone', async () => {
    const { aki, ren } = await Person.pair()
    const { visit } = await arrive(aki, ren)
    await pass(aki.mascot, 170_000)
    expect((await aki.visit(visit.id))?.state).toBe('active')
    await pass(aki.mascot, 20_000)
    expect(await aki.visit(visit.id)).toMatchObject({ state: 'closed', reason: 'host_offline' })
    await aki.claim()
  })

  test('many requests at once put the mascot in one home', async () => {
    const aki = await Person.join('アキ')
    const hosts = await Promise.all(
      Array.from({ length: 5 }, async () => {
        const host = await Person.join('友', (await aki.ok<Invite>('POST', '/v1/invites')).code)
        await host.connect()
        return host
      }),
    )
    const asked = await Promise.all(hosts.map((host) => aki.send(host)))
    await Promise.all(hosts.map((host, i) => host.act(asked[i]!, 'accept')))
    const states = (await aki.state()).visits.map((v) => v.state)
    expect(states.filter((s) => s !== 'requested')).toEqual(['preparing'])
    const rooms = await Promise.all(
      hosts.map((host) => runInDurableObject(homeOf(env, host.id), (_, ctx) => ctx.storage.kv.get('room'))),
    )
    expect(rooms.filter(Boolean)).toHaveLength(1)
  })
})

describe('what stays between whom', () => {
  test('strangers cannot tell a mascot from nothing', async () => {
    const { aki, ren } = await Person.pair()
    const { visit } = await arrive(aki, ren)
    const eve = await Person.join('イブ')
    const at = `/v1/mascots/${aki.mascot}`
    for (const mascot of [at, `/v1/mascots/${newId()}`]) {
      expect(await eve.refused('POST', `${mascot}/visits`, { ...aki.ask(eve) })).toBe('NOT_FOUND')
      expect(await eve.refused('POST', `${mascot}/visits/${visit.id}/actions`, { action: 'recall' })).toBe('NOT_FOUND')
    }
    expect(await eve.refused('POST', `${at}/lease/claim`)).toBe('NOT_HERE')
    expect(await eve.refused('POST', `/v1/mascots/${eve.mascot}/visits`, eve.ask(aki))).toBe('UNAVAILABLE')
  })

  test('what is said on a visit does not reach the owner, and the other way round', async () => {
    const { aki, ren } = await Person.pair()
    const home = await aki.claim()
    expect((await aki.say(aki.mascot, home.epoch, 'アキだけの秘密')).status).toBe('done')

    const { visit, lease } = await arrive(aki, ren)
    const before = await aki.state()
    const answered = await ren.say(aki.mascot, lease.epoch, 'レンだけの秘密')
    expect(answered.status).toBe('done')
    expect(await aki.refused('POST', '/v1/turns', { id: newId(), mascotId: aki.mascot, epoch: lease.epoch, text: 'x' })).toBe(
      'LEASE_LOST',
    )
    // Not even that there was a conversation.
    expect((await aki.state()).revision).toBe(before.revision)

    const read = async (person: Person) =>
      JSON.stringify([await person.ok('GET', `/v1/mascots/${aki.mascot}/turns`), await person.state(), person.events])
    expect(await read(aki)).not.toContain('レンだけの秘密')
    expect(await read(ren)).not.toContain('アキだけの秘密')
    const base = await runInDurableObject(mascotOf(env, aki.mascot), (_, ctx) =>
      JSON.stringify(ctx.storage.sql.exec('select * from trips').toArray()),
    )
    expect(base).not.toContain('秘密')

    await ren.act(visit, 'dismiss')
    await ren.act(visit, 'hidden')
    expect(await ren.ok('GET', `/v1/mascots/${aki.mascot}/turns`)).toEqual({ turns: [] })
    expect(await read(aki)).toContain('アキだけの秘密')
  })

  test('an answer that comes after the mascot left is not shown', async () => {
    const { aki, ren } = await Person.pair()
    const { visit, lease } = await arrive(aki, ren)
    const id = newId()
    await ren.ok('POST', '/v1/turns', { id, mascotId: aki.mascot, epoch: lease.epoch, text: 'ねえ' })
    await aki.act(visit, 'recall')
    await vi.waitFor(() => {
      const turns = ren.events.filter((e) => e.type === 'turn')
      expect(turns).toMatchObject([{ turn: { id, status: 'failed', answer: '' } }])
    })
  })

  test('ending a friendship brings the mascot home and takes the memories', async () => {
    const { aki, ren } = await Person.pair()
    const first = await arrive(aki, ren)
    await ren.ok('PUT', `/v1/mascots/${aki.mascot}/visits/${first.visit.id}/pin`, { pin: 'star' })
    await ren.act(first.visit, 'dismiss')
    await ren.act(first.visit, 'hidden')
    const { visit } = await arrive(aki, ren)
    await ren.ok('DELETE', `/v1/friends/${aki.id}`)
    expect(await ren.visit(visit.id)).toMatchObject({ state: 'returning', reason: 'unfriended' })
    await ren.act(visit, 'hidden')
    for (const person of [aki, ren]) expect(await person.state()).toMatchObject({ friends: [], memories: [] })
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/visits`, aki.ask(ren))).toBe('UNAVAILABLE')
  })
})

test('a repeated request is the same visit', async () => {
  const { aki, ren } = await Person.pair()
  const body = aki.ask(ren)
  const path = `/v1/mascots/${aki.mascot}/visits`
  const [first, second] = await Promise.all([aki.ok<Visit>('POST', path, body), aki.ok<Visit>('POST', path, body)])
  expect(second.id).toBe(first.id)
  expect((await ren.state()).visits).toHaveLength(1)
})

test('a home that did not hear of a visit is told again', async () => {
  const { aki, ren } = await Person.pair()
  await runInDurableObject(homeOf(env, ren.id), (home) => {
    const original = home.now
    home.now = () => {
      home.now = original
      throw new Error('lost')
    }
  })
  const asked = await aki.send(ren)
  expect(await ren.visit(asked.id)).toBeUndefined()
  await pass(aki.mascot, 6_000)
  expect(await ren.visit(asked.id)).toMatchObject({ state: 'requested' })
})

test('the app can talk at most ten times a minute', async () => {
  const aki = await Person.join('アキ')
  const { epoch } = await aki.claim()
  const say = () => ({ id: newId(), mascotId: aki.mascot, epoch, text: 'ねえ' })
  for (let i = 0; i < 10; i++) await aki.ok('POST', '/v1/turns', say())
  expect(await aki.refused('POST', '/v1/turns', say())).toBe('TOO_MANY')
})
