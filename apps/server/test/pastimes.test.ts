import type { State } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { describe, expect, test, vi } from 'vitest'
import { mascotOf } from '../src/env.ts'
import { begin, emptyDiary, hear, nothing } from '../src/growth.ts'
import { type Done, type Likings, afterDay, afterVisit, into, unattached } from '../src/pastimes.ts'
import { Person, arrive, dismiss, pass } from './person.ts'

const DAY = 24 * 3_600_000
const never = () => 0.999
const taken = (what: Likings['crazes'][number]['what']): Likings => ({ ...unattached(), crazes: [{ what, warmth: 40, days: 0 }] })

/** For how many days it stays with a book when it reads so often each day. */
function lasts(times: number, openness = 50): number {
  let likings = taken('book')
  for (let day = 1; ; day++) {
    likings = afterDay(likings, { book: times }, openness, never)
    if (!likings.crazes.length) return day
  }
}

describe('what it is taken with', () => {
  test('goes on for as long as it does that, and still ends', () => {
    expect(lasts(0)).toBeLessThanOrEqual(5)
    expect(lasts(4)).toBeGreaterThanOrEqual(14)
    expect(lasts(4)).toBeLessThan(40)
    expect(lasts(100)).toBe(lasts(4))
    expect(lasts(4, 80)).toBeLessThan(lasts(4, 20))
  })

  test('is not taken up again soon', () => {
    let likings: Likings = { ...unattached(), crazes: [{ what: 'book', warmth: 1, days: 9 }] }
    likings = afterDay(likings, {}, 50, never)
    expect(into(likings)).toEqual([])
    for (let day = 0; day < 9; day++) likings = afterDay(likings, { book: 9 }, 50, never)
    expect(likings.tired.book).toBe(1)
    expect(afterDay(likings, {}, 50, never).tired).toEqual({})
  })

  test('begins within days, mostly with something that it does, and is never more than two things', () => {
    let first = 0
    let read = 0
    for (let i = 0; i < 300; i++) {
      let likings = unattached()
      let days = 0
      for (; !likings.crazes.length; days++) likings = afterDay(likings, { book: 4 }, 50, Math.random)
      first += days / 300
      if (into(likings)[0] === 'book') read++
      for (let day = 0; day < 30; day++) {
        likings = afterDay(likings, { book: 4, walk: 4, watch: 4 }, 90, Math.random)
        expect(new Set(into(likings)).size).toBe(likings.crazes.length)
        expect(likings.crazes.length).toBeLessThanOrEqual(2)
      }
    }
    expect(first).toBeGreaterThan(1.5)
    expect(first).toBeLessThan(5)
    expect(read).toBeGreaterThan(120)
    expect(read).toBeLessThan(220)
  })

  test('may be catching, more so when they did it together, and once for a visit', () => {
    const caught = (together: Done) =>
      Array.from({ length: 1000 }, () => afterVisit(unattached(), 'v', ['ball'], together, Math.random)).filter((l) => l.crazes.length).length
    expect(caught({ ball: 1 })).toBeGreaterThan(400)
    expect(caught({})).toBeLessThan(300)
    expect(caught({})).toBeGreaterThan(100)
    const missed = afterVisit(unattached(), 'v', ['ball'], {}, never)
    expect(afterVisit(missed, 'v', ['ball'], { ball: 1 }, () => 0)).toBe(missed)
    const tired = { ...unattached(), tired: { ball: 3 } }
    expect(into(afterVisit(tired, 'v', ['ball'], { ball: 1 }, () => 0))).toEqual([])
  })
})

test('what it has done is counted once, however often it is sent', () => {
  let diary = begin(emptyDiary(), 0, 0, 'aki')
  for (const book of [1, 3, 3, 2]) diary = hear(diary, 0, 0, 'aki', { ...nothing(), pastimes: { book } }, true)!
  // An app from before does not say.
  diary = hear(diary, 0, 0, 'aki', nothing(), true)!
  expect(diary.days[0]!.pastimes).toEqual({ book: 3 })
  diary = hear(begin(diary, 0, 1, 'aki'), 0, 1, 'aki', { ...nothing(), pastimes: { book: 1, walk: 2 } }, true)!
  expect(diary.days[0]!.pastimes).toEqual({ book: 4, walk: 2 })
})

const setLikings = (person: Person, likings: Likings, dice: () => number) =>
  runInDurableObject(mascotOf(env, person.mascot), (mascot, ctx) => {
    mascot.dice = dice
    ctx.storage.kv.put('likings', likings)
  })
const intoOf = ({ me }: State) => me.nature.into ?? []

test('a day of reading shows on the next one, at home', async () => {
  const aki = await Person.join('アキ')
  await setLikings(aki, unattached(), () => 0)
  const { epoch } = await aki.claim()
  const deeds = { ...nothing(), pastimes: { book: 40 } }
  expect(await aki.refused('PUT', `/v1/mascots/${aki.mascot}/lived`, { epoch, deeds: { ...deeds, pastimes: { cards: 1 } } })).toBe('INVALID')
  await aki.ok('PUT', `/v1/mascots/${aki.mascot}/lived`, { epoch, deeds })
  expect(intoOf(await aki.state())).toEqual([])
  await runInDurableObject(mascotOf(env, aki.mascot), (mascot) => {
    const now = mascot.now() + DAY
    mascot.now = () => now
  })
  await aki.claim()
  expect(intoOf(await aki.state())).toHaveLength(1)
})

test('a guest brings home what the other one is taken with, and leaves its own there', async () => {
  const { aki, ren } = await Person.pair()
  const { visit, lease } = await arrive(aki, ren)
  await setLikings(aki, taken('book'), () => 0)
  await setLikings(ren, taken('ball'), () => 0)
  await ren.ok('PUT', `/v1/mascots/${aki.mascot}/lived`, { epoch: lease.epoch, deeds: { ...nothing(), plays: 1, pastimes: { ball: 1 } } })
  await dismiss(ren, visit)
  await pass(aki.mascot, 30_000)
  await vi.waitFor(async () => {
    expect(intoOf(await aki.state())).toEqual(['book', 'ball'])
    expect(intoOf(await ren.state())).toEqual(['ball', 'book'])
  })
})

test('two that quarrelled take nothing from each other', async () => {
  const { aki, ren } = await Person.pair()
  const { visit, lease } = await arrive(aki, ren)
  await setLikings(ren, taken('ball'), () => 0)
  await ren.ok('PUT', `/v1/mascots/${aki.mascot}/lived`, { epoch: lease.epoch, deeds: { ...nothing(), plays: 1, quarrels: 1, pastimes: { ball: 1 } } })
  await dismiss(ren, visit)
  await pass(aki.mascot, 30_000)
  const { likings } = await runInDurableObject(mascotOf(env, aki.mascot), (_, ctx) => ({ likings: ctx.storage.kv.get<Likings>('likings') }))
  expect(likings?.crazes ?? []).toEqual([])
})
