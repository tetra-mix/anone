import type { Deeds, Invite, Online, State, Visit } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { describe, expect, test, vi } from 'vitest'
import { MOST_PER_DAY } from '../src/door.ts'
import { doorOf, homeOf, mascotOf } from '../src/env.ts'
import type { Ties } from '../src/bond.ts'
import { type Diary, newborn, nothing } from '../src/growth.ts'
import { digest } from '../src/secret.ts'
import { traitsOf } from '../src/traits.ts'
import { Person, arrive, call, dismiss, join, newId, newToken, pass, setOut } from './person.ts'

describe('joining', () => {
  test('needs a code', async () => {
    expect((await join({ code: 'wrong' })).status).toBe(403)
    expect((await join({ code: `${newId()}.${'a'.repeat(32)}` })).status).toBe(403)
    expect((await join({ token: 'mine' })).status).toBe(422)
  })

  test('a code can be tried without using it, but not many', async () => {
    const aki = await Person.join('アキ')
    const { code } = await aki.ok<Invite>('POST', '/v1/invites')
    const address = newId()
    const check = (code: string) => call('POST', '/v1/codes/check', { code }, { 'cf-connecting-ip': address })
    for (let i = 0; i < 2; i++) expect([(await check(code)).status, await (await check(code)).json()]).toEqual([200, null])
    expect((await check('test-code')).status).toBe(200)
    await Person.join('レン', code)
    expect((await check(code)).status).toBe(403)
    expect((await check(newToken())).status).toBe(403)
    let last = 403
    for (let i = 0; i < 30; i++) last = (await check('wrong')).status
    expect(last).toBe(429)
    expect((await join({}, address)).status, 'a right code does not help either').toBe(429)
  })

  test('the same again is the same account, and leaves nothing half done', async () => {
    const aki = await Person.join('アキ')
    const { code } = await aki.ok<Invite>('POST', '/v1/invites')
    const look = { version: 2, characterId: 'human-v1', parts: { hair: 'hair-bob@1' }, morphs: {}, materials: {} }
    const ren = { token: newToken(), mascotId: newId(), name: 'レン', mascotName: 'ポポ', look }
    expect((await join({ ...ren, code: newToken() })).status).toBe(403)
    const authorization = `Bearer ${ren.token}`
    expect((await call('GET', '/v1/state', undefined, { authorization })).status).toBe(401)
    // The app has another code now, and everything else is as it was.
    const first = await join({ ...ren, code })
    expect(first.status).toBe(201)
    const again = await join({ ...ren, code })
    expect([again.status, await again.json()]).toEqual([201, await first.json()])
    const { me, friends } = await (await call('GET', '/v1/state', undefined, { authorization })).json<State>()
    expect([me.mascotId, me.mascotName, me.look, friends.length]).toEqual([ren.mascotId, 'ポポ', look, 1])
    expect((await aki.state()).friends).toHaveLength(1)
  })

  test('whoever has no code begins alone and can invite others, as long as not too many come', async () => {
    const aki = { token: newToken(), mascotId: newId(), name: 'アキ', mascotName: 'ポポ', code: undefined }
    expect((await join(aki)).status).toBe(201)
    const headers = { authorization: `Bearer ${aki.token}` }
    const { code } = await (await call('POST', '/v1/invites', undefined, headers)).json<Invite>()
    await Person.join('レン', code)
    const { friends } = await (await call('GET', '/v1/state', undefined, headers)).json<State>()
    expect(friends.map(({ name }) => name)).toEqual(['レン'])

    const tomorrow = Date.now() + 24 * 3_600_000
    await runInDurableObject(doorOf(env), async (door) => {
      door.now = () => tomorrow
      for (let i = 0; i < MOST_PER_DAY; i++) expect(await door.comesIn()).toMatchObject({ ok: true })
    })
    expect((await join({ code: undefined })).status).toBe(429)
    expect((await join(aki)).status, 'the same again is no one new').toBe(201)
    await Person.join('ソラ')
    await runInDurableObject(doorOf(env), (door) => {
      door.now = () => tomorrow + 24 * 3_600_000
    })
    expect((await join({ code: undefined })).status).toBe(201)
    // Or it would forget the codes of the other tests.
    await runInDurableObject(doorOf(env), (door) => {
      door.now = () => Date.now()
    })
  })

  test('goes on where it stopped', async () => {
    const aki = await Person.join('アキ')
    const { code } = await aki.ok<Invite>('POST', '/v1/invites')
    const ren = { token: newToken(), mascotId: newId(), name: 'レン', mascotName: 'ポポ', look: null }
    const userId = ren.token.slice(0, 36)
    const me = { userId, name: ren.name, mascotId: ren.mascotId, mascotName: ren.mascotName, look: null }
    // The Worker died after the invite was used.
    await homeOf(env, userId).init(me, ren.token)
    expect(await homeOf(env, aki.id).welcome(code, me)).toMatchObject({ userId: aki.id })
    expect((await join({ ...ren, code })).status).toBe(201)
    const authorization = `Bearer ${ren.token}`
    const { friends } = await (await call('GET', '/v1/state', undefined, { authorization })).json<State>()
    expect(friends).toMatchObject([{ userId: aki.id }])
    expect((await call('POST', `/v1/mascots/${ren.mascotId}/lease/claim`, undefined, { authorization })).status).toBe(200)
  })

  test('nobody gets the home or the mascot of someone else', async () => {
    const aki = await Person.join('アキ')
    expect((await join({ token: `${aki.id}.${'a'.repeat(32)}` })).status).toBe(409)
    const token = newToken()
    expect((await join({ token, mascotId: aki.mascot })).status).toBe(409)
    expect((await call('GET', '/v1/state', undefined, { authorization: `Bearer ${token}` })).status).toBe(401)
    await aki.claim()
  })

  test('an invite is short, and works however it is typed', async () => {
    const aki = await Person.join('アキ')
    const invite = async () => (await aki.ok<Invite>('POST', '/v1/invites')).code
    expect(await invite()).toMatch(/^[0-9A-HJKMNP-TV-Z]{4}-[0-9A-HJKMNP-TV-Z]{4}$/)
    const wide = (code: string) => code.replace(/[!-~]/g, (letter) => String.fromCharCode(letter.charCodeAt(0) + 0xfee0))
    const ways = [
      (code: string) => ` ${code.replace('-', '').toLowerCase()} `,
      (code: string) => code.replace('-', 'ー'),
      (code: string) => code.replaceAll('0', 'o').replaceAll('1', 'l'),
      wide,
    ]
    for (const way of ways) await Person.join('レン', way(await invite()))
    expect((await aki.state()).friends).toHaveLength(ways.length)
  })

  test('a long code of the first release still works', async () => {
    const aki = await Person.join('アキ')
    const code = `${aki.id}.${'a-_Z'.repeat(8)}`
    const hash = await digest(code)
    await runInDurableObject(homeOf(env, aki.id), (_, ctx) => {
      ctx.storage.sql.exec('insert into invites (digest, created_at) values (?, ?)', hash, Date.now())
    })
    expect((await call('POST', '/v1/codes/check', { code })).status).toBe(200)
    const ren = await Person.join('レン')
    await ren.ok('POST', '/v1/friends', { code })
    expect((await aki.state()).friends).toMatchObject([{ userId: ren.id }])
  })

  test('nobody can try many codes to find a friend', async () => {
    const aki = await Person.join('アキ')
    const answers = new Set<string>()
    for (let i = 0; i < 30; i++) answers.add(await aki.refused('POST', '/v1/friends', { code: '0000-0000' }))
    expect([...answers]).toEqual(['BAD_CODE', 'TOO_MANY'])
  })

  test('the door forgets a code after its day', async () => {
    const day = 24 * 3_600_000
    await runInDurableObject(doorOf(env), (door) => {
      const now = door.now
      door.keepCode('old', 'someone', now() + day)
      door.now = () => now() + day - 1
      door.keepCode('new', 'someone', now() + 2 * day)
      expect(door.homeOfCode('old')).toBe('someone')
      door.now = () => now() + day + 1_000
      door.keepCode('newer', 'someone', now() + 3 * day)
      expect([door.homeOfCode('old'), door.homeOfCode('new')]).toEqual([null, 'someone'])
      door.now = now
    })
  })

  test('an invite works once and makes two friends', async () => {
    const aki = await Person.join('アキ')
    const { code } = await aki.ok<Invite>('POST', '/v1/invites')
    expect(await aki.refused('POST', '/v1/friends', { code })).toBe('BAD_CODE')
    const ren = await Person.join('レン', code)
    expect((await aki.state()).friends).toMatchObject([{ userId: ren.id, receive: 'auto' }])
    expect((await ren.state()).friends).toMatchObject([{ userId: aki.id, receive: 'auto' }])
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
  test('visit, home', async () => {
    const { aki, ren } = await Person.pair()
    const { visit, lease } = await (async () => {
      await aki.ok('PUT', `/v1/friends/${ren.id}/note`, { note: '紙飛行機の続き、気になってるんだって' })
      return arrive(aki, ren)
    })()
    expect((await aki.state()).friends[0]?.note, 'it is told once').toBeNull()
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/lease/claim`)).toBe('NOT_HERE')
    expect((await ren.visit(visit.id))?.note).toBe('紙飛行機の続き、気になってるんだって')

    expect((await ren.act(visit, 'dismiss')).state).toBe('returning')
    expect(await aki.visit(visit.id)).toMatchObject({ reason: 'went_home', deadline: null })
    expect(await aki.refused('POST', `/v1/mascots/${aki.mascot}/lease/claim`)).toBe('NOT_HERE')
    expect(
      await ren.refused('POST', `/v1/mascots/${aki.mascot}/lease/renew`, { epoch: lease.epoch }),
    ).toBe('LEASE_LOST')

    expect((await ren.act(visit, 'hidden')).state).toBe('closed')
    await aki.claim()
    expect(aki.events.some((e) => e.type === 'changed')).toBe(true)
  })
})

test('a mascot looks the same on a visit, and only its owner dresses it', async () => {
  const { aki, ren } = await Person.pair()
  const accessories = { headwear: { asset: 'beanie', materials: { Main: { color: '#7cb56b' } } }, neckwear: { asset: 'bell' } }
  const look = (hair: string) => ({ version: 2, characterId: 'human-v1', parts: { hair }, morphs: {}, materials: {}, accessories })
  const path = `/v1/mascots/${aki.mascot}/look`
  await aki.ok('PUT', path, { look: look('hair-bob@1') })
  expect((await aki.state()).me.look).toEqual(look('hair-bob@1'))
  const { visit } = await arrive(aki, ren)
  expect((await ren.visit(visit.id))?.look).toEqual(look('hair-bob@1'))

  await aki.ok('PUT', path, { look: look('hair-long@1') })
  await vi.waitFor(async () => expect((await ren.state()).friends[0]?.look).toEqual(look('hair-long@1')))
  expect(await ren.visit(visit.id)).toMatchObject({ state: 'active', look: look('hair-long@1') })
  expect(await ren.refused('PUT', path, { look: look('hair-bob@1') })).toBe('NOT_FOUND')
  expect(await aki.refused('PUT', path, { look: look('https://example.com/x') })).toBe('INVALID')
})

describe('growing', () => {
  const DAY = 24 * 3_600_000
  const deeds = (over: Partial<Deeds>) => ({ ...nothing(), ...over })
  const tell = (who: Person, mascot: string, epoch: number, over: Partial<Deeds>) =>
    who.call('PUT', `/v1/mascots/${mascot}/lived`, { epoch, deeds: deeds(over) })

  test('a week of strokes shows, here and on a visit', async () => {
    const { aki, ren } = await Person.pair()
    await ren.ok('PATCH', `/v1/friends/${aki.id}`, { receive: 'deny' })
    for (let day = 0; day < 7; day++) {
      const { epoch } = await aki.claim()
      // The answer to the first got lost. That is no second stroke.
      for (let i = 0; i < 2; i++) expect((await tell(aki, aki.mascot, epoch, { strokes: 5 })).status).toBe(200)
      await pass(aki.mascot, DAY)
    }
    await aki.claim()
    const { nature } = (await aki.state()).me
    expect(nature.shifts).toMatchObject({ agreeableness: 10, neuroticism: -10, extraversion: 0 })
    expect(nature.habits).toEqual(['look_up'])
    await ren.ok('PATCH', `/v1/friends/${aki.id}`, { receive: 'auto' })
    const { visit } = await arrive(aki, ren)
    expect((await ren.visit(visit.id))?.nature).toEqual(nature)
  })

  test('only those who had the mascot tell of it, also afterwards', async () => {
    const { aki, ren } = await Person.pair()
    const { visit, lease } = await arrive(aki, ren)
    expect((await tell(ren, aki.mascot, lease.epoch, { strokes: 2 })).status).toBe(200)
    expect((await tell(aki, aki.mascot, lease.epoch, { strokes: 2 })).status).toBe(404)
    await dismiss(ren, visit)
    expect((await tell(ren, aki.mascot, lease.epoch, { strokes: 3 })).status).toBe(200)
    expect((await tell(ren, aki.mascot, lease.epoch + 1, { strokes: 3 })).status).toBe(404)
    await runInDurableObject(mascotOf(env, aki.mascot), (_, ctx) => {
      const diary = ctx.storage.kv.get<Diary>('diary')!
      expect(diary.days.at(-1)?.counts).toMatchObject({ strokes: 3, outings: 1 })
    })
  })
})

const HOUR = 3_600_000

describe('going out', () => {
  const wish = (who: Person) =>
    runInDurableObject(mascotOf(env, who.mascot), async (mascot, ctx) => {
      const alarm = await ctx.storage.getAlarm()
      return { at: ctx.storage.kv.get<{ wish: number }>('plans')!.wish - mascot.now(), alarm: alarm! - mascot.now() }
    })

  test('it goes by itself, and soon for the first time', async () => {
    const aki = await Person.join('アキ')
    expect((await wish(aki)).at).toBeGreaterThan(0.4 * HOUR)
    const ren = await Person.join('レン', (await aki.ok<Invite>('POST', '/v1/invites')).code)
    await ren.connect()
    await vi.waitFor(async () => expect((await wish(aki)).at).toBeLessThanOrEqual(40 * 60_000))
    const { at, alarm } = await wish(aki)
    expect(Math.abs(at - alarm)).toBeLessThan(1000)
    // The PC of its owner is off, so nobody has to say that it is hidden there.
    await pass(aki.mascot, 40 * 60_000)
    const visit = (await ren.state()).visits[0]!
    expect(visit).toMatchObject({ state: 'preparing', mascotId: aki.mascot })
    expect((await ren.act(visit, 'ready')).state).toBe('active')
    // And it comes home by itself.
    // No longer than that: from then on it waits for the next time.
    for (let i = 0; i < 62 && (await ren.visit(visit.id))?.state !== 'closed'; i++) {
      await pass(aki.mascot, 60_000)
      await ren.call('POST', `/v1/mascots/${aki.mascot}/lease/claim`)
    }
    expect(await ren.visit(visit.id)).toMatchObject({ state: 'closed', reason: 'went_home' })
    expect((await wish(aki)).at).toBeGreaterThan(0.4 * HOUR)
  })

  test('it does not leave someone who has just come or just talked to it', async () => {
    const { aki } = await Person.pair()
    const { epoch } = await aki.claim()
    const wants = () =>
      runInDurableObject(mascotOf(env, aki.mascot), async (mascot, ctx) => {
        ctx.storage.kv.put('plans', { ...ctx.storage.kv.get<object>('plans'), wish: 0 })
        await mascot.alarm()
      })
    const visits = async () => (await aki.state()).visits.length
    await wants()
    expect([await visits(), Math.round((await wish(aki)).at / 60_000)]).toEqual([0, 20])
    for (let i = 0; i < 21; i++) {
      await pass(aki.mascot, 50_000)
      await aki.ok('POST', `/v1/mascots/${aki.mascot}/lease/renew`, { epoch })
    }
    await aki.say(aki.mascot, epoch, 'ねえ')
    await wants()
    expect(await visits()).toBe(0)
    await pass(aki.mascot, 5 * 60_000)
    expect(await visits()).toBe(1)
  })

  test('nobody finds out why it does not come', async () => {
    const { aki, ren } = await Person.pair()
    const before = await aki.state()
    const stays = async () => {
      expect(await setOut(aki)).toBeUndefined()
      expect((await ren.state()).visits).toEqual([])
      expect(await aki.state()).toEqual({ ...before, serverTime: expect.any(Number) })
    }
    await ren.ok('PUT', '/v1/rest', { on: true })
    expect((await ren.state()).me.restUntil).toBeGreaterThan(Date.now())
    await stays()
    await runInDurableObject(homeOf(env, ren.id), (home) => void (home.now = () => Date.now() + 24 * HOUR))
    expect((await ren.state()).me.restUntil, 'the sign comes off').toBeNull()
    await ren.ok('PATCH', `/v1/friends/${aki.id}`, { receive: 'deny' })
    await stays()
    await ren.ok('PATCH', `/v1/friends/${aki.id}`, { receive: 'auto' })
    await ren.disconnect()
    await stays()
    expect((await wish(aki)).at).toBeGreaterThan(14 * 60_000)
    await ren.connect()
    expect(await setOut(aki)).toMatchObject({ hostId: ren.id })
  })

  test('one who was never told about visits gets none', async () => {
    const { aki, ren } = await Person.pair()
    await runInDurableObject(homeOf(env, ren.id), (_, ctx) => {
      ctx.storage.sql.exec("update friends set data = json_set(data, '$.receive', 'ask')")
    })
    expect(await setOut(aki)).toBeUndefined()
    expect(await ren.refused('PATCH', `/v1/friends/${aki.id}`, { receive: 'ask' })).toBe('INVALID')
  })

  test('twice a day, and not to the same home again at once', async () => {
    const { aki, ren } = await Person.pair()
    await dismiss(ren, (await arrive(aki, ren)).visit)
    expect(await setOut(aki)).toBeUndefined()
    // The day must not end in between.
    await runInDurableObject(mascotOf(env, aki.mascot), (_, ctx) => {
      const diary = ctx.storage.kv.get<Diary>('diary')!
      diary.days.at(-1)!.counts.outings = 2
      ctx.storage.kv.put('diary', diary)
    })
    expect(await setOut(aki)).toBeUndefined()
    const { at } = await wish(aki)
    expect(at).toBeGreaterThan(0.25 * HOUR)
    await pass(aki.mascot, at + 1)
    expect((await aki.state()).visits.some((v) => v.state === 'preparing')).toBe(true)
  })

  test('one guest at a time, and another friend instead', async () => {
    const { aki, ren } = await Person.pair()
    const yuu = await Person.join('ユウ', (await ren.ok<Invite>('POST', '/v1/invites')).code)
    await yuu.connect()
    await arrive(yuu, ren)
    expect(await setOut(aki)).toBeUndefined()
    await yuu.ok('POST', '/v1/friends', { code: (await aki.ok<Invite>('POST', '/v1/invites')).code })
    expect(await setOut(aki)).toMatchObject({ hostId: yuu.id })
  })

  test('two can be at the home of each other', async () => {
    const { aki, ren } = await Person.pair()
    await arrive(aki, ren)
    await arrive(ren, aki)
  })

  test('its owner may call, and it decides', async () => {
    const { aki, ren } = await Person.pair()
    const { visit } = await arrive(aki, ren)
    const dice = (value: number) =>
      runInDurableObject(mascotOf(env, aki.mascot), (mascot) => void (mascot.dice = () => value))
    await dice(0.99)
    expect((await aki.act(visit, 'call')).called).toBe('staying')
    expect(await ren.visit(visit.id)).toMatchObject({ called: null, state: 'active' })
    await dice(0)
    expect((await aki.act(visit, 'call')).called, 'it has not changed its mind').toBe('staying')
    for (let i = 0; i < 11; i++) {
      await pass(aki.mascot, 60_000)
      await ren.claim(aki.mascot)
    }
    expect((await aki.act(visit, 'call')).called).toBe('coming')
    expect(await ren.refused('POST', `/v1/mascots/${aki.mascot}/visits/${visit.id}/actions`, { action: 'call' })).toBe('CONFLICT')
    await pass(aki.mascot, 60_000)
    expect(await ren.visit(visit.id)).toMatchObject({ reason: 'went_home', called: null })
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
    await arrive(aki, ren, 15)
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

  test('it is in one home, however many wake it at once', async () => {
    const aki = await Person.join('アキ')
    const hosts = await Promise.all(
      Array.from({ length: 5 }, async () => {
        const host = await Person.join('友', (await aki.ok<Invite>('POST', '/v1/invites')).code)
        await host.connect()
        return host
      }),
    )
    await runInDurableObject(mascotOf(env, aki.mascot), async (mascot, ctx) => {
      ctx.storage.kv.put('plans', { wish: 0, seen: 0, spoken: 0 })
      await Promise.all(hosts.map(() => mascot.alarm()))
    })
    expect((await aki.state()).visits.map((v) => v.state)).toEqual(['preparing'])
    const rooms = await Promise.all(
      hosts.map((host) => runInDurableObject(homeOf(env, host.id), (_, ctx) => ctx.storage.kv.get('room'))),
    )
    expect(rooms.filter(Boolean)).toHaveLength(1)
  })
})

describe('what stays of a visit', () => {
  const nobodyKnows = (who: Person) =>
    runInDurableObject(mascotOf(env, who.mascot), (_, ctx) => ctx.storage.kv.get<Ties[]>('ties') ?? [])
  /** Someone who tells everything, or nothing. */
  const born = (who: Person, extraversion: number, conscientiousness: number) =>
    runInDurableObject(mascotOf(env, who.mascot), (mascot) => {
      mascot.traits = () => ({ ...traitsOf(who.mascot, newborn()), extraversion, conscientiousness })
      mascot.dice = () => 0.5
    })
  const visits = async (aki: Person, ren: Person, over: Partial<Deeds>) => {
    const { visit, lease } = await arrive(aki, ren)
    await ren.ok('PUT', `/v1/mascots/${aki.mascot}/lived`, { epoch: lease.epoch, deeds: { ...nothing(), ...over } })
    return visit
  }
  const leaves = async (aki: Person, ren: Person, visit: Visit) => {
    await dismiss(ren, visit)
    await pass(aki.mascot, 21_000)
  }

  test('both mascots remember, and it tells at home', async () => {
    const { aki, ren } = await Person.pair()
    await born(aki, 100, 0)
    const visit = await visits(aki, ren, { plays: 1, chats: 1, strokes: 2 })
    expect((await ren.visit(visit.id))?.bond).toMatch(/close|plain|distant/)
    expect((await aki.visit(visit.id))?.bond).toBeNull()
    await ren.ok('PUT', `/v1/mascots/${aki.mascot}/visits/${visit.id}/reply`, { note: 'また来てね' })
    expect(await aki.refused('PUT', `/v1/mascots/${aki.mascot}/visits/${visit.id}/reply`, { note: 'x' })).toBe('CONFLICT')
    expect(await aki.visit(visit.id)).toMatchObject({ reply: null })
    expect((await aki.state()).tales).toEqual([])
    await leaves(aki, ren, visit)

    expect(await nobodyKnows(aki)).toMatchObject([{ mascotId: ren.mascot, ownerId: ren.id, grown: 4 }])
    expect(await nobodyKnows(ren)).toMatchObject([{ mascotId: aki.mascot, ownerId: aki.id, grown: 4 }])
    const { tales } = await aki.state()
    expect(tales.map((t) => t.kind).slice(0, 3)).toEqual(['message', 'played', 'petted'])
    expect(tales[0]).toMatchObject({ text: 'また来てね', hostName: 'レン', asked: false })
    expect((await ren.state()).tales).toEqual([])
    await aki.ok('DELETE', `/v1/tales/${visit.id}/message`)
    expect((await aki.state()).tales.map((t) => t.kind)).not.toContain('message')

    await ren.ok('DELETE', `/v1/friends/${aki.id}`)
    expect([await nobodyKnows(aki), await nobodyKnows(ren), (await aki.state()).tales]).toEqual([[], [], []])
  })

  test('after a quarrel neither goes to the other for some days, and then they make up', async () => {
    const { aki, ren } = await Person.pair()
    await leaves(aki, ren, await visits(aki, ren, { chats: 2, quarrels: 1 }))
    await pass(aki.mascot, 2 * HOUR)
    expect(await setOut(aki)).toBeUndefined()
    await aki.connect()
    expect(await setOut(ren)).toBeUndefined()
    await pass(aki.mascot, 3 * 24 * HOUR)
    expect((await ren.visit((await setOut(aki))!.id))?.bond).toBe('made_up')
  })

  test('it says when nobody was home', async () => {
    const { aki, ren } = await Person.pair()
    await born(aki, 100, 0)
    await aki.connect()
    await arrive(ren, aki, 60)
    await leaves(aki, ren, await visits(aki, ren, {}))
    expect((await aki.state()).tales.map((t) => t.kind)).toContain('host_out')
  })
})

describe('who is online', () => {
  const online = async (person: Person) => (await person.ok<Online>('GET', '/v1/friends/online')).online

  test('friends see who has the app open, until it is closed', async () => {
    const { aki, ren } = await Person.pair()
    expect([await online(aki), await online(ren)]).toEqual([[ren.id], [aki.id]])
    await ren.disconnect()
    expect(await online(aki)).toEqual([])
    await ren.connect()
    expect(await online(aki)).toEqual([ren.id])
  })

  test('a PC that fell asleep without a word is not online for long', async () => {
    const { aki, ren } = await Person.pair()
    await runInDurableObject(homeOf(env, ren.id), (home) => void (home.now = () => Date.now() + 2 * 60_000))
    expect(await online(aki)).toEqual([])
    // It asks for something, so it is there.
    await ren.state()
    expect(await online(aki)).toEqual([ren.id])
  })

  test('only friends are told', async () => {
    const { aki, ren } = await Person.pair()
    const sora = await Person.join('ソラ')
    await sora.connect()
    expect(await online(sora)).toEqual([])
    expect(await homeOf(env, aki.id).isOnline(sora.id)).toBe(false)
    await ren.ok('DELETE', `/v1/friends/${aki.id}`)
    expect([await online(aki), await online(ren)]).toEqual([[], []])
  })
})

describe('what stays between whom', () => {
  test('strangers cannot tell a mascot from nothing', async () => {
    const { aki, ren } = await Person.pair()
    const { visit } = await arrive(aki, ren)
    const eve = await Person.join('イブ')
    const at = `/v1/mascots/${aki.mascot}`
    for (const mascot of [at, `/v1/mascots/${newId()}`]) {
      for (const action of ['call', 'dismiss'])
        expect(await eve.refused('POST', `${mascot}/visits/${visit.id}/actions`, { action })).toBe('NOT_FOUND')
    }
    expect(await eve.refused('POST', `${at}/lease/claim`)).toBe('NOT_HERE')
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

    await dismiss(ren, visit)
    expect(await ren.ok('GET', `/v1/mascots/${aki.mascot}/turns`)).toEqual({ turns: [] })
    expect(await read(aki)).toContain('アキだけの秘密')
  })

  test('an answer that comes after the mascot left is not shown', async () => {
    const { aki, ren } = await Person.pair()
    const { visit, lease } = await arrive(aki, ren)
    let hasLeft = false
    await runInDurableObject(homeOf(env, ren.id), (home) => {
      // It does not play innocent instead.
      home.dice = () => 0.5
      home.responder = {
        letsSlip: false,
        async *reply() {
          while (!hasLeft) await new Promise((resolve) => setTimeout(resolve, 5))
          yield 'うん'
        },
      }
    })
    const id = newId()
    await ren.ok('POST', '/v1/turns', { id, mascotId: aki.mascot, epoch: lease.epoch, text: 'ねえ' })
    await ren.act(visit, 'dismiss')
    hasLeft = true
    await vi.waitFor(() => {
      const turns = ren.events.filter((e) => e.type === 'turn')
      expect(turns).toMatchObject([{ turn: { id, status: 'failed', answer: '' } }])
    })
  })

  test('ending a friendship brings the mascot home', async () => {
    const { aki, ren } = await Person.pair()
    const first = await arrive(aki, ren)
    await dismiss(ren, first.visit)
    await pass(aki.mascot, 61 * 60_000)
    const { visit } = await arrive(aki, ren)
    await ren.ok('DELETE', `/v1/friends/${aki.id}`)
    expect(await ren.visit(visit.id)).toMatchObject({ state: 'returning', reason: 'unfriended' })
    await ren.act(visit, 'hidden')
    for (const person of [aki, ren]) expect(await person.state()).toMatchObject({ friends: [] })
    await pass(aki.mascot, 61 * 60_000)
    expect(await setOut(aki)).toBeUndefined()
  })
})

test('a home that did not hear of a visit is told again', async () => {
  const { aki, ren } = await Person.pair()
  await runInDurableObject(homeOf(env, ren.id), (home) => {
    const original = home.now
    let calls = 0
    home.now = () => {
      // The first is when it opens the door.
      if (++calls < 2) return original()
      home.now = original
      throw new Error('lost')
    }
  })
  const leaves = (await setOut(aki))!
  expect(await ren.visit(leaves.id)).toBeUndefined()
  await pass(aki.mascot, 6_000)
  expect(await ren.visit(leaves.id)).toMatchObject({ state: 'preparing' })
})

test('the app can talk at most ten times a minute', async () => {
  const aki = await Person.join('アキ')
  const { epoch } = await aki.claim()
  const say = () => ({ id: newId(), mascotId: aki.mascot, epoch, text: 'ねえ' })
  for (let i = 0; i < 10; i++) await aki.ok('POST', '/v1/turns', say())
  expect(await aki.refused('POST', '/v1/turns', say())).toBe('TOO_MANY')
})

describe('when something goes wrong in between', () => {
  test('a note that never got there is taken along the next time', async () => {
    const { aki, ren } = await Person.pair()
    await aki.ok('PUT', `/v1/friends/${ren.id}/note`, { note: 'また遊ぼう' })
    const noteOf = async () => (await aki.state()).friends[0]!.note
    const leaves = (await setOut(aki))!
    expect(leaves.note).toBe('また遊ぼう')
    // Neither of the two apps answers.
    await pass(aki.mascot, 5 * 60_000)
    expect(await aki.visit(leaves.id)).toMatchObject({ state: 'closed', reason: 'prepare_failed' })
    expect(await noteOf()).toBe('また遊ぼう')
    await pass(aki.mascot, 20 * 60_000)
    const again = (await aki.state()).visits.find((v) => v.state === 'preparing')!
    await ren.act(again, 'ready')
    expect(await aki.act(again, 'hidden')).toMatchObject({ state: 'active', note: 'また遊ぼう' })
    expect(await noteOf()).toBeNull()
  })

  test('a late farewell does not end a new friendship', async () => {
    const { aki, ren } = await Person.pair()
    // The home of Ren cannot be reached for now.
    await runInDurableObject(homeOf(env, ren.id), (home) => {
      home.forget = () => {
        throw new Error('lost')
      }
    })
    await aki.ok('DELETE', `/v1/friends/${ren.id}`)
    const { code } = await ren.ok<Invite>('POST', '/v1/invites')
    await aki.ok('POST', '/v1/friends', { code })
    await runInDurableObject(homeOf(env, ren.id), (home) => void Reflect.deleteProperty(home, 'forget'))
    await runInDurableObject(homeOf(env, aki.id), async (home) => {
      const later = Date.now() + 3_600_000
      home.now = () => later
      await home.alarm()
    })
    for (const person of [aki, ren]) expect((await person.state()).friends).toHaveLength(1)
  })

  test('a code is not used up by a home that has no room', async () => {
    const aki = await Person.join('アキ')
    const { code } = await aki.ok<Invite>('POST', '/v1/invites')
    const peers = Array.from({ length: 50 }, () => ({ userId: newId(), name: 'x', mascotId: newId(), mascotName: 'y', look: null }))
    await runInDurableObject(homeOf(env, aki.id), (_, ctx) => {
      for (const { look: _, ...peer } of peers)
        ctx.storage.sql.exec('insert into friends values (?, ?)', peer.userId, JSON.stringify({ ...peer, receive: 'deny', note: null }))
    })
    const ren = await Person.join('レン')
    expect(await ren.refused('POST', '/v1/friends', { code })).toBe('BAD_CODE')
    await runInDurableObject(homeOf(env, aki.id), (home) => home.forget(peers[0]!.userId))
    await ren.ok('POST', '/v1/friends', { code })
  })

  test('nobody visits someone who has just stopped being a friend', async () => {
    const { aki, ren } = await Person.pair()
    let asked = 0
    await runInDurableObject(mascotOf(env, aki.mascot), (mascot) => {
      // It is how long to stay that it thinks of right before it asks.
      mascot.dice = () => {
        asked++
        void mascot.unfriend(ren.id)
        return 0.5
      }
    })
    expect(await setOut(aki)).toBeUndefined()
    await runInDurableObject(homeOf(env, ren.id), (_, ctx) => expect(ctx.storage.kv.get('room')).toBeUndefined())
    expect(asked).toBeGreaterThan(0)
  })

  test('what was done stays done when it cannot find out who its friends are', async () => {
    const { aki, ren } = await Person.pair()
    const { visit } = await arrive(aki, ren)
    await ren.act(visit, 'dismiss')
    await runInDurableObject(homeOf(env, aki.id), (home) => {
      home.friendsOfMine = () => {
        throw new Error('lost')
      }
    })
    await runInDurableObject(mascotOf(env, aki.mascot), (mascot) => {
      const later = Date.now() + 30_000
      mascot.now = () => later
      mascot.dice = () => 0
    })
    expect(await ren.act(visit, 'hidden')).toMatchObject({ state: 'closed' })
    await runInDurableObject(mascotOf(env, aki.mascot), async (mascot, ctx) => {
      ctx.storage.kv.put('plans', { wish: 0, seen: 0, spoken: 0 })
      await mascot.alarm()
    })
    expect(await aki.visit(visit.id)).toMatchObject({ state: 'closed' })
  })

  test('to clear a conversation does not begin the count anew', async () => {
    const aki = await Person.join('アキ')
    const { epoch } = await aki.claim()
    const say = () => ({ id: newId(), mascotId: aki.mascot, epoch, text: 'ねえ' })
    for (let i = 0; i < 9; i++) await aki.ok('POST', '/v1/turns', say())
    // As a home has it that is from before the count was kept apart.
    await runInDurableObject(homeOf(env, aki.id), (_, ctx) => void ctx.storage.kv.delete('said'))
    await aki.ok('POST', '/v1/turns', say())
    await aki.ok('DELETE', `/v1/mascots/${aki.mascot}/turns`)
    expect(await aki.refused('POST', '/v1/turns', say())).toBe('TOO_MANY')
  })

  test('what becomes a secret while it is answered stays one, and what is cleared stays away', async () => {
    const aki = await Person.join('アキ')
    await aki.connect()
    const { epoch } = await aki.claim()
    let goesOn = false
    await runInDurableObject(homeOf(env, aki.id), (home) => {
      // It does not play innocent instead.
      home.dice = () => 0.5
      home.responder = {
        letsSlip: false,
        async *reply() {
          yield 'う'
          while (!goesOn) await new Promise((resolve) => setTimeout(resolve, 5))
          yield 'ん'
        },
      }
    })
    const said = async () => {
      const id = newId()
      goesOn = false
      await aki.ok('POST', '/v1/turns', { id, mascotId: aki.mascot, epoch, text: 'ねえ' })
      await vi.waitFor(() => expect(seen(id)).toHaveLength(1))
      return id
    }
    const seen = (id: string) => aki.events.flatMap((e) => (e.type === 'turn' && e.turn.id === id ? [e.turn] : []))
    const id = await said()
    await aki.ok('PUT', `/v1/turns/${id}/secret`)
    goesOn = true
    await vi.waitFor(() => expect(seen(id).at(-1)).toMatchObject({ status: 'done', answer: 'うん', secret: true }))
    expect(seen(id).map((turn) => turn.secret)).toEqual([false, true, true, true])

    const cleared = await said()
    await aki.ok('DELETE', `/v1/mascots/${aki.mascot}/turns`)
    goesOn = true
    await new Promise((resolve) => setTimeout(resolve, 100))
    expect(seen(cleared)).toHaveLength(1)
  })

  test('a kind of tale that nobody knows is not found', async () => {
    const aki = await Person.join('アキ')
    expect(await aki.refused('DELETE', `/v1/tales/${newId()}/dreamt`)).toBe('NOT_FOUND')
  })
})
