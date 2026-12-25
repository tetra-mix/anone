import type { Errand, Lease } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { describe, expect, test, vi } from 'vitest'
import { homeOf, mascotOf } from '../src/env.ts'
import { dayOf, nothing, startOf } from '../src/growth.ts'
import type { Mascot } from '../src/mascot.ts'
import type { Decision, ThinkInput, Thinker } from '../src/thinker.ts'
import type { Goal } from '../src/thoughts.ts'
import { Person, arrive, dismiss, pass, setOut } from './person.ts'

const MINUTE = 60_000
const HOUR = 60 * MINUTE

/** Gives the answers it was given, one after the other, and then has nothing in mind. */
class FakeThinker implements Thinker {
  asked: ThinkInput[] = []
  constructor(readonly answers: unknown[] = []) {}
  async think(input: ThinkInput): Promise<Decision> {
    this.asked.push(structuredClone(input))
    const answer = this.answers.shift() ?? { op: 'idle' }
    return (typeof answer === 'function' ? await answer(input) : answer) as Decision
  }
}

const inside = <T,>(who: Person, what: (mascot: Mascot, ctx: DurableObjectState) => T | Promise<T>) =>
  runInDurableObject(mascotOf(env, who.mascot), what)
const thinksWith = async (who: Person, ...answers: unknown[]) => {
  const thinker = new FakeThinker(answers)
  await inside(who, (mascot) => void (mascot.thinker = thinker))
  return thinker
}
const goals = (who: Person) =>
  inside(who, (_, ctx) =>
    ctx.storage.sql
      .exec<{ data: string }>('select data from goals order by rowid')
      .toArray()
      .map((row): Goal => JSON.parse(row.data)),
  )
const stateOf = async (who: Person) => (await goals(who)).map(({ state }) => state)
const visitsOf = async (who: Person) => (await who.state()).visits.filter((v) => v.mascotId === who.mascot)

/** Time goes by for a mascot, and nothing makes it feel like going out by itself. */
async function live(who: Person, ms: number) {
  await inside(who, (_, ctx) => {
    const plans = ctx.storage.kv.get<object>('plans')
    ctx.storage.kv.put('plans', { ...plans, wish: Infinity })
  })
  await pass(who.mascot, ms)
  await inside(who, (mascot) => mascot.thought)
}
/** Someone shows it at that time. */
async function show(who: Person, ms = 0): Promise<Lease> {
  await inside(who, (mascot) => {
    const now = mascot.now() + ms
    mascot.now = () => now
  })
  return who.claim()
}
/** It is shown, and thinks once. */
async function think(who: Person, ms = 26 * MINUTE) {
  const lease = await show(who, ms)
  await inside(who, (_, ctx) => ctx.storage.kv.put('thinking', { ...ctx.storage.kv.get<object>('thinking'), next: 0 }))
  await live(who, 0)
  return lease
}

/** Two who have played yesterday, at Ren's. */
async function yesterday() {
  const { aki, ren } = await Person.pair()
  const { visit, lease } = await arrive(aki, ren)
  await ren.ok('PUT', `/v1/mascots/${aki.mascot}/lived`, { epoch: lease.epoch, deeds: { ...nothing(), plays: 1, strokes: 2, busy: 1, naps: 1 } })
  await dismiss(ren, visit)
  await pass(aki.mascot, 21_000)
  await inside(aki, (mascot) => mascot.thought)
  for (const who of [aki, ren])
    await inside(who, (mascot) => {
      const now = mascot.now() + 24 * HOUR
      mascot.now = () => now
    })
  return { aki, ren }
}
const visitThem = (change: object = {}) => (input: ThinkInput) => ({
  op: 'create',
  idea: {
    kind: 'visit',
    peer: input.peers[0]!.id,
    because: [(input.events.find((e) => e.kind !== 'day') ?? input.events[0]!).id],
    afterMinutes: 420,
    lifetimeMinutes: 120,
    ...change,
  },
})

describe('thinking', () => {
  test('it knows what has happened, and no names, no IDs, and nothing of how anyone was doing', async () => {
    const { aki, ren } = await yesterday()
    for (const [who, kind, had] of [
      [aki, 'visit', ['played', 'petted']],
      [ren, 'hosted', ['played']],
    ] as const) {
      const thinker = await thinksWith(who)
      await think(who)
      expect(thinker.asked).toHaveLength(1)
      const [input] = thinker.asked
      expect(input!.events.find((e) => e.kind !== 'day')).toEqual({ id: expect.any(String), kind, peer: 'p1', daysAgo: 1, had })
      const text = JSON.stringify(input)
      for (const secret of [aki.id, ren.id, aki.mascot, ren.mascot, 'アキ', 'レン', 'busy', 'slept', 'late']) expect(text).not.toContain(secret)
    }
  })

  test('a day without a word: it goes to see a friend in the evening, once', async () => {
    const { aki, ren } = await yesterday()
    const before = (await visitsOf(aki)).length
    const thinker = await thinksWith(aki, visitThem())
    await think(aki)
    expect(await stateOf(aki)).toEqual(['planned'])
    // The PC is off from here on. It does not think any more, and still goes.
    for (let i = 0; i < 6; i++) await live(aki, HOUR)
    expect(await visitsOf(aki)).toHaveLength(before)
    expect(thinker.asked).toHaveLength(1)
    await live(aki, HOUR + MINUTE)
    await live(aki, 0)
    const visits = await visitsOf(aki)
    expect(visits).toHaveLength(before + 1)
    const visit = visits.find((v) => v.state === 'preparing')!
    expect(await stateOf(aki)).toEqual(['executing'])
    expect(JSON.stringify(await ren.state())).not.toContain((await goals(aki))[0]!.id)
    await ren.act(visit, 'ready')
    await live(aki, 0)
    expect(await visitsOf(aki)).toContainEqual(expect.objectContaining({ id: visit.id, state: 'active' }))
    expect(await stateOf(aki)).toEqual(['done'])
    await ren.act(visit, 'dismiss')
    await ren.act(visit, 'hidden')
    for (let i = 0; i < 4; i++) await live(aki, 30 * MINUTE)
    expect(await visitsOf(aki)).toHaveLength(before + 1)
  })

  test('to have nothing in mind changes nothing, and the next time comes', async () => {
    const aki = await Person.join('アキ')
    const thinker = await thinksWith(aki)
    await think(aki)
    expect(await goals(aki)).toEqual([])
    await live(aki, 0)
    expect(thinker.asked).toHaveLength(1)
    await inside(aki, async (mascot, ctx) => {
      const { next } = ctx.storage.kv.get<{ next: number }>('thinking')!
      expect(next - mascot.now()).toBeGreaterThanOrEqual(20 * MINUTE)
      expect(next - mascot.now()).toBeLessThanOrEqual(40 * MINUTE)
    })
  })

  test('it thinks some minutes after someone has come, and not each time the app is opened', async () => {
    const aki = await Person.join('アキ')
    const thinker = await thinksWith(aki)
    await show(aki)
    await inside(aki, async (_, ctx) => expect(await ctx.storage.getAlarm()).toBeLessThanOrEqual(Date.now() + 5 * MINUTE))
    // The lease goes on, as it does with an app.
    const on = async (ms: number) => {
      await inside(aki, (mascot, ctx) => ctx.storage.kv.put('held', { epoch: 1, until: mascot.now() + ms + MINUTE }))
      await live(aki, ms)
    }
    await on(4 * MINUTE)
    expect(thinker.asked).toHaveLength(0)
    await on(2 * MINUTE)
    expect(thinker.asked).toHaveLength(1)
    for (let i = 0; i < 5; i++) await on(3 * MINUTE)
    expect(thinker.asked).toHaveLength(1)
    for (let i = 0; i < 9; i++) await on(3 * MINUTE)
    expect(thinker.asked).toHaveLength(2)
  })

  test('after days without the PC nothing is made up for', async () => {
    const { aki } = await yesterday()
    const before = (await visitsOf(aki)).length
    const thinker = await thinksWith(aki, visitThem({ afterMinutes: 5000 }), visitThem())
    await think(aki)
    expect(await goals(aki)).toEqual([])
    await think(aki)
    await inside(aki, (mascot) => {
      const now = mascot.now() + 72 * HOUR
      mascot.now = () => now
    })
    await live(aki, 0)
    expect(await stateOf(aki)).toEqual(['expired'])
    expect(await visitsOf(aki)).toHaveLength(before)
    expect(thinker.asked).toHaveLength(2)
  })

  test.each(['deny', 'rest', 'cross', 'twice'])('what it has in mind is no reason to go where it may not: %s', async (why) => {
    const { aki, ren } = await yesterday()
    // On a new day it may go out again. So none begins while this runs, whenever that is.
    await inside(aki, (mascot) => {
      const now = mascot.now()
      const isLate = startOf(dayOf(now) + 1) - now < 4 * HOUR
      if (isLate) mascot.now = () => now + 4 * HOUR
    })
    const before = (await visitsOf(aki)).length
    await thinksWith(aki, visitThem({ afterMinutes: 0 }))
    if (why === 'deny') await ren.ok('PATCH', `/v1/friends/${aki.id}`, { receive: 'deny' })
    if (why === 'rest') await ren.ok('PUT', '/v1/rest', { on: true })
    await inside(aki, (mascot, ctx) => {
      if (why === 'cross') {
        const [ties] = ctx.storage.kv.get<object[]>('ties')!
        ctx.storage.kv.put('ties', [{ ...ties, crossUntil: mascot.now() + 48 * HOUR }])
      }
    })
    await think(aki)
    if (why === 'twice')
      await inside(aki, (_, ctx) => {
        const diary = ctx.storage.kv.get<{ days: { counts: object }[] }>('diary')!
        for (const day of diary.days) day.counts = { ...day.counts, outings: 2 }
        ctx.storage.kv.put('diary', diary)
      })
    for (let i = 0; i < 9; i++) await live(aki, 16 * MINUTE)
    expect(await visitsOf(aki)).toHaveLength(before)
    expect(await stateOf(aki)).toEqual(['expired'])
    expect(JSON.stringify(await ren.state())).not.toContain('preparing')
  })

  test('nobody answers the door: it is tried again, and goes when it can', async () => {
    const { aki, ren } = await yesterday()
    await thinksWith(aki, visitThem({ afterMinutes: 0 }))
    await ren.disconnect()
    await think(aki)
    await live(aki, 21 * MINUTE)
    expect(await stateOf(aki)).toEqual(['planned'])
    await ren.connect()
    await live(aki, 16 * MINUTE)
    expect(await stateOf(aki)).toEqual(['executing'])
    // The host never gets ready.
    await live(aki, 2 * MINUTE)
    expect(await stateOf(aki)).toEqual(['planned'])
    await live(aki, 16 * MINUTE)
    expect(await stateOf(aki)).toEqual(['executing'])
  })

  test('a wrong answer is dropped, and nobody is asked again', async () => {
    const { aki } = await yesterday()
    const thinker = await thinksWith(aki, visitThem({ peer: 'p7' }), 'nonsense', () => Promise.reject(new Error('down')))
    for (let i = 1; i <= 3; i++) {
      await think(aki)
      await live(aki, 0)
      expect(thinker.asked).toHaveLength(i)
    }
    expect(await goals(aki)).toEqual([])
  })

  test('what happens while it thinks counts more than what it thought', async () => {
    const { aki, ren } = await yesterday()
    let answer = (_: unknown) => {}
    const slow = (input: ThinkInput) => new Promise((resolve) => (answer = () => resolve(visitThem()(input))))
    await thinksWith(aki, slow, slow, slow)
    const begin = async () => {
      await show(aki, 26 * MINUTE)
      await inside(aki, (_, ctx) => ctx.storage.kv.put('thinking', { ...ctx.storage.kv.get<object>('thinking'), next: 0 }))
      await pass(aki.mascot, 0)
    }
    const end = () => inside(aki, (mascot) => (answer(null), mascot.thought))
    // Someone else has it now.
    await begin()
    await aki.claim()
    await end()
    expect(await goals(aki)).toEqual([])
    // It took so long that nobody waits for it any more. All else has gone on meanwhile.
    await begin()
    await inside(aki, async (mascot) => {
      const first = mascot.thought
      const now = mascot.now() + 16_000
      mascot.now = () => now
      await mascot.alarm()
      answer(null)
      await first
    })
    expect(await goals(aki)).toEqual([])
    // They are no friends any more.
    await begin()
    await aki.ok('DELETE', `/v1/friends/${ren.id}`)
    await end()
    expect(await goals(aki)).toEqual([])
  })

  test('the end of a friendship takes along all that has to do with it', async () => {
    const { aki, ren } = await yesterday()
    await thinksWith(aki, visitThem())
    await think(aki)
    await ren.ok('DELETE', `/v1/friends/${aki.id}`)
    await vi.waitFor(async () => expect(await goals(aki)).toEqual([]))
    for (const who of [aki, ren])
      await inside(who, (_, ctx) => expect(ctx.storage.sql.exec('select * from episodes').toArray()).toEqual([]))
  })

  test('nothing that was said gets here, and not even that something was', async () => {
    const { aki } = await yesterday()
    const thinker = await thinksWith(aki)
    const { epoch } = await show(aki, 26 * MINUTE)
    await aki.say(aki.mascot, epoch, 'あした試験なんだ')
    await aki.say(aki.mascot, epoch, 'ないしょだけど、マカロン')
    await inside(aki, (_, ctx) => ctx.storage.kv.put('thinking', { ...ctx.storage.kv.get<object>('thinking'), next: 0 }))
    await live(aki, 0)
    expect(thinker.asked, 'it does not think in the middle of a talk').toHaveLength(0)
    await think(aki)
    expect(JSON.stringify(thinker.asked)).not.toMatch(/試験|マカロン|ないしょ|say|spoken/)
    expect(thinker.asked).toHaveLength(1)
  })

  test('switched off, it neither thinks nor does what it had in mind', async () => {
    const { aki } = await yesterday()
    const before = (await visitsOf(aki)).length
    const thinker = await thinksWith(aki, visitThem({ afterMinutes: 30 }))
    await think(aki)
    await inside(aki, (mascot) => {
      const inner = mascot as unknown as { env: object }
      inner.env = { ...inner.env, THINKING: 'off' }
    })
    await live(aki, HOUR)
    await think(aki)
    expect(await visitsOf(aki)).toHaveLength(before)
    expect(thinker.asked).toHaveLength(1)
  })
})

describe('errands', () => {
  const rest = { op: 'create', idea: { kind: 'rest', peer: null, because: [], afterMinutes: 0, lifetimeMinutes: 60 } }
  const done = (who: Person, mascot: string, epoch: number, errand: Errand, how: 'done' | 'declined' = 'done') =>
    who.ok('PUT', `/v1/mascots/${mascot}/lived`, { epoch, deeds: nothing(), errand: { id: errand.id, how } })

  test('the app hears what it would like to do, until it has done it', async () => {
    const aki = await Person.join('アキ')
    await thinksWith(aki, rest)
    const { epoch, errand: none } = await think(aki)
    expect(none).toBeUndefined()
    const renew = () => aki.ok<Lease>('POST', `/v1/mascots/${aki.mascot}/lease/renew`, { epoch })
    const { errand } = await renew()
    expect(errand).toEqual({ id: expect.any(String), kind: 'rest', with: null, forMs: HOUR })
    await done(aki, aki.mascot, epoch, errand!)
    await done(aki, aki.mascot, epoch, errand!, 'declined')
    expect((await renew()).errand).toBeUndefined()
    expect(await stateOf(aki)).toEqual(['done'])
  })

  test('a host only hears of what has to do with the mascot that lives there', async () => {
    const { aki, ren } = await yesterday()
    const play = (input: ThinkInput) => visitThem({ kind: 'play', afterMinutes: 0, lifetimeMinutes: 1440 })(input)
    await thinksWith(aki, play)
    await think(aki)
    // Another friend, who has nothing to do with it.
    const yui = await Person.join('ユイ', (await aki.ok<{ code: string }>('POST', '/v1/invites')).code)
    await yui.connect()
    const go = async (host: Person, other: Person) => {
      await other.ok('PUT', '/v1/rest', { on: true })
      await host.ok('PUT', '/v1/rest', { on: false })
      await inside(aki, (mascot) => {
        const now = mascot.now() + 90 * MINUTE
        mascot.now = () => now
      })
      const visit = (await setOut(aki))!
      expect(visit.hostId).toBe(host.id)
      await host.act(visit, 'ready')
      await aki.act(visit, 'hidden')
      return { visit, lease: await host.claim(aki.mascot) }
    }
    const first = await go(yui, ren)
    expect(first.lease.errand).toBeUndefined()
    await dismiss(yui, first.visit)
    const { lease } = await go(ren, yui)
    expect(lease.errand).toMatchObject({ kind: 'play', with: ren.mascot })
    await done(ren, aki.mascot, lease.epoch, lease.errand!, 'declined')
    expect(await stateOf(aki)).toEqual(['failed'])
  })

  test('one who did not want to is not asked again at once', async () => {
    const { aki } = await yesterday()
    const play = visitThem({ kind: 'play', afterMinutes: 0 })
    await thinksWith(aki, play, play, play)
    const { epoch } = await think(aki)
    const { errand } = await aki.ok<Lease>('POST', `/v1/mascots/${aki.mascot}/lease/renew`, { epoch })
    await done(aki, aki.mascot, epoch, errand!, 'declined')
    await think(aki)
    expect(await stateOf(aki)).toEqual(['failed'])
    await think(aki, 61 * MINUTE)
    expect(await stateOf(aki)).toEqual(['failed', 'planned'])
  })
})

describe('mood', () => {
  const feels = (who: Person, mascot: string, epoch: number, energy: number) =>
    who.ok('PUT', `/v1/mascots/${mascot}/lived`, { epoch, deeds: nothing(), mood: { energy, curiosity: 50, company: 40, space: 0 } })

  test('it is as tired at the next PC as it was at the last', async () => {
    const { aki, ren } = await Person.pair()
    const { epoch, mood } = await aki.claim()
    expect(mood).toEqual({ energy: 65, curiosity: 50, company: 40, space: 0 })
    await feels(aki, aki.mascot, epoch, 20)
    const { visit, lease } = await arrive(aki, ren)
    expect(lease.mood!.energy).toBe(20)
    await feels(ren, aki.mascot, lease.epoch, 9)
    // What comes late does not undo it.
    await feels(aki, aki.mascot, epoch, 80)
    await dismiss(ren, visit)
    expect((await aki.claim()).mood!.energy).toBe(9)
    expect((await show(aki, 24 * HOUR)).mood!.energy).toBe(65)
  })
})

describe('those from before', () => {
  /** As the version before this one has left it. */
  async function age(who: Person) {
    await inside(who, async (_, ctx) => {
      ctx.storage.sql.exec('drop table goals; drop table episodes')
      for (const key of ['schema', 'thinking', 'mood']) ctx.storage.kv.delete(key)
      for (const { id, data } of ctx.storage.sql.exec<{ id: string; data: string }>('select id, data from trips').toArray()) {
        const { goalId, ...trip } = JSON.parse(data)
        ctx.storage.sql.exec('update trips set data = ? where id = ?', JSON.stringify(trip), id)
      }
    })
    await runInDurableObject(homeOf(env, who.id), (_, ctx) => void ctx.storage.kv.delete('schema'))
    for (const stub of [mascotOf(env, who.mascot), homeOf(env, who.id)])
      await runInDurableObject(stub, (_, ctx) => ctx.abort('a new version')).catch(() => {})
  }

  test('they go on as if nothing had been', async () => {
    const { aki, ren } = await Person.pair()
    const { visit, lease } = await arrive(aki, ren)
    await age(aki)
    await age(ren)
    await ren.connect()
    await ren.ok('PUT', `/v1/mascots/${aki.mascot}/lived`, { epoch: lease.epoch, deeds: { ...nothing(), plays: 1 } })
    await dismiss(ren, visit)
    await pass(aki.mascot, 21_000)
    const thinker = await thinksWith(aki, visitThem())
    await think(aki)
    expect(thinker.asked[0]!.events).toContainEqual(expect.objectContaining({ kind: 'visit', had: ['played'] }))
    expect(await stateOf(aki)).toEqual(['planned'])
    expect((await aki.state()).me.remembers).toBe(true)
    const own = await aki.claim()
    expect((await aki.say(aki.mascot, own.epoch, 'やあ')).status).toBe('done')
    await inside(aki, (_, ctx) => expect(ctx.storage.kv.get('schema')).toBe(2))
  })
})

test('a mascot that is to remember nothing hears only what is being said now', async () => {
  const aki = await Person.join('アキ')
  const heard: string[][] = []
  await runInDurableObject(homeOf(env, aki.id), (home) => {
    home.dice = () => 1
    home.responder = {
      letsSlip: false,
      async *reply(conversation) {
        heard.push((conversation.place === 'home' ? conversation.turns : conversation.hostTurns).map(({ prompt }) => prompt))
        yield 'うん'
      },
    }
  })
  const say = async (text: string) => aki.say(aki.mascot, (await aki.claim()).epoch, text)
  const later = () =>
    runInDurableObject(homeOf(env, aki.id), (home) => {
      const now = home.now() + HOUR
      home.now = () => now
    })
  await say('一')
  await later()
  await say('二')
  await aki.ok('PUT', '/v1/remembers', { on: false })
  expect((await aki.state()).me.remembers).toBe(false)
  await say('三')
  await later()
  await say('四')
  await aki.ok('PUT', '/v1/remembers', { on: true })
  await say('五')
  expect(heard).toEqual([[], ['一'], ['二'], [], ['一', '二', '三', '四']])
})
