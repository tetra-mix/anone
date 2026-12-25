import type { Lease } from '@anone/contracts'
import { env, runInDurableObject } from 'cloudflare:test'
import { expect, test } from 'vitest'
import { strangers } from '../src/bond.ts'
import { homeOf, mascotOf } from '../src/env.ts'
import { dayOf, nothing } from '../src/growth.ts'
import type { Goal } from '../src/thoughts.ts'
import type { Trip } from '../src/visit.ts'
import { Person } from './person.ts'

const MINUTE = 60_000
const DAY = 24 * 60 * MINUTE
const STEP = 15 * MINUTE

/** Two friends who have their PCs on from ten in the morning until eight in the evening. */
async function week() {
  const { aki, ren } = await Person.pair()
  const people = [aki, ren]
  let now = Math.ceil(Date.now() / DAY) * DAY
  for (const { id, mascot } of people) {
    await runInDurableObject(homeOf(env, id), (home) => void (home.now = () => now))
    const other = people.find((p) => p.id !== id)!
    await runInDurableObject(mascotOf(env, mascot), (it, ctx) => {
      it.now = () => now
      // Whoever these two are, they get along.
      ctx.storage.kv.put('ties', [{ ...strangers(other.mascot, other.id), grown: 40 }])
    })
  }
  const errands = new Map<string, string>()
  const end = now + 7 * DAY
  const hourAt = (at: number) => ((at + 9 * 60 * MINUTE) % DAY) / (60 * MINUTE)
  const isOnAt = (at: number) => hourAt(at) >= 10 && hourAt(at) < 20
  // At night only the alarms go on, and a step is two hours.
  for (; now < end; now += isOnAt(now) ? STEP : 2 * 60 * MINUTE) {
    const isOn = isOnAt(now)
    for (const { mascot } of people)
      await runInDurableObject(mascotOf(env, mascot), async (it) => {
        await it.alarm()
        await it.thought
      })
    // What the apps do at once.
    for (const me of isOn ? people : [])
      for (const visit of (await me.state()).visits) {
        const isHost = visit.hostId === me.id
        if (visit.state === 'preparing') await me.call('POST', `/v1/mascots/${visit.mascotId}/visits/${visit.id}/actions`, { action: isHost ? 'ready' : 'hidden' })
        if (visit.state === 'returning' && isHost) await me.act(visit, 'hidden')
      }
    for (const me of people) {
      if (!isOn) continue
      const { visits } = await me.state()
      const here = [
        !visits.some((v) => v.mascotId === me.mascot && v.state !== 'closed') && me.mascot,
        visits.find((v) => v.hostId === me.id && v.state === 'active')?.mascotId,
      ].filter((id) => !!id)
      for (const mascot of here as string[]) {
        const response = await me.call('POST', `/v1/mascots/${mascot}/lease/claim`)
        // It has just gone.
        if (!response.ok) continue
        const { epoch, errand } = await response.json<Lease>()
        // An app holds on to it until the next step.
        await runInDurableObject(mascotOf(env, mascot), (_, ctx) => ctx.storage.kv.put('held', { epoch, until: now + STEP + MINUTE }))
        const isGuest = mascot !== me.mascot
        if (errand) errands.set(errand.id, errand.kind)
        await me.ok('PUT', `/v1/mascots/${mascot}/lived`, {
          epoch,
          deeds: { ...nothing(), plays: isGuest ? 1 : 0, chats: isGuest ? 1 : 0 },
          mood: { energy: isGuest ? 30 : 60, curiosity: 50, company: 40, space: 0 },
          ...(errand && (errand.with === null || here.length > 1) && { errand: { id: errand.id, how: 'done' } }),
        })
      }
    }
  }
  const all = people.map(({ mascot }) =>
    runInDurableObject(mascotOf(env, mascot), (_, ctx) => {
      const read = <T,>(from: string) => ctx.storage.sql.exec<{ data: string }>(`select data from ${from}`).toArray().map((row): T => JSON.parse(row.data))
      return { trips: read<Trip>('trips'), goals: read<Goal>('goals') }
    }),
  )
  return { mascots: await Promise.all(all), errands }
}

test('in a week, what was nice one day leads to something on another, and never to more than is allowed', async () => {
  const weeks = [await week()]
  let wanted = 0
  for (const { mascots } of weeks)
    for (const { trips, goals } of mascots) {
      const visits = trips.filter((trip) => trip.startedAt !== null)
      const days = visits.map((trip) => dayOf(trip.startedAt!))
      for (const day of days) expect(days.filter((d) => d === day).length).toBeLessThanOrEqual(2)
      const because = visits.flatMap(({ goalId }) => goalId ?? [])
      expect(new Set(because).size, 'once for each').toBe(because.length)
      for (const id of because) expect(goals.find((goal) => goal.id === id)?.state ?? 'done').toBe('done')
      wanted += because.length
    }
  expect(wanted).toBeGreaterThan(0)
}, 60_000)
