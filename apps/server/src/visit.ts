import type { Bond, CloseReason, Look, Nature, Pin, Visit } from '@anone/contracts'

const MINUTE = 60_000

/** Longer than a lease, so that a home whose PC just died can still let its mascot go. */
export const PREPARE_MS = 75_000
export const LEASE_MS = 60_000
export const RENEW_MS = 20_000
/** From the end of the host's lease until the mascot goes home. */
export const HOST_GRACE_MS = 2 * MINUTE
/** Called again before that, the mascot has not changed its mind. */
export const CALL_AGAIN_MS = 10 * MINUTE

export type Party = 'owner' | 'host'

/** The visit as the mascot's home base knows it. `pin` is there from the moment the host picks it. */
export type Trip = Omit<Visit, 'loose'> & {
  deadline: number
  bond: Bond
  /** The mascot that lives there. */
  hostMascotId: string
  hostMascotName: string
  /** With which leases the host showed it. */
  epochs: number[]
  /** How long it means to stay. */
  stayMs: number
  hostReady: boolean
  sourceHidden: boolean
  startedAt: number | null
  calledAt: number | null
  endedAt: number | null
  /** What it had in mind, if it went because of that. Not there on trips from before it had anything in mind. */
  goalId?: string | null
}

export type Input =
  | { type: 'ready' | 'dismiss'; by: Party }
  | { type: 'hidden'; by: Party }
  /** The owner would like to have it back. It has made up its mind already, and when it comes, that takes `inMs`. */
  | { type: 'call'; by: Party; answer: 'coming' | 'staying'; inMs: number }
  | { type: 'give'; by: Party; pin: Pin }
  | { type: 'reply'; by: Party; note: string }
  | { type: 'unfriend' }
  | { type: 'change'; to: { look?: Look; nature?: Nature } }
  | { type: 'tick' }

export interface World {
  now: number
  /** When the lease that is out ends, 0 without one. */
  leaseUntil: number
}

/** null: this cannot happen now. The same object: nothing to do, for example because the call is a repeat. */
export function step(trip: Trip, input: Input, world: World): Trip | null {
  const next = decide(trip, input, world)
  if (!next) return null
  const settled = settle(next, world)
  if (settled === trip) return trip
  const ends = settled.state === 'closed' && trip.state !== 'closed'
  return { ...settled, endedAt: ends ? world.now : trip.endedAt, version: trip.version + 1 }
}

function decide(trip: Trip, input: Input, { now }: World): Trip | null {
  if (input.type === 'tick') return trip
  if (input.type === 'unfriend') {
    if (trip.state === 'closed' || trip.reason === 'unfriended') return trip
    // While the host may still show it, it is on its way like in any other case.
    return trip.state === 'active' || trip.state === 'returning' ? goHome(trip, 'unfriended') : close(trip, 'unfriended')
  }
  if (input.type === 'change') return trip.state === 'closed' ? trip : { ...trip, ...input.to }

  switch (input.type) {
    case 'ready':
      if (input.by !== 'host') return null
      if (trip.state === 'active') return trip
      return trip.state === 'preparing' ? (trip.hostReady ? trip : { ...trip, hostReady: true }) : null
    case 'hidden':
      if (input.by === 'owner') {
        if (trip.state === 'active') return trip
        return trip.state === 'preparing' ? (trip.sourceHidden ? trip : { ...trip, sourceHidden: true }) : null
      }
      if (trip.state === 'closed') return trip
      return trip.state === 'returning' ? close(trip, trip.reason) : null
    case 'call': {
      if (input.by !== 'owner') return null
      if (trip.state === 'returning' || trip.state === 'closed') return trip
      if (trip.state !== 'active') return null
      if (trip.called === 'coming' || (trip.calledAt !== null && now < trip.calledAt + CALL_AGAIN_MS)) return trip
      const called = { ...trip, called: input.answer, calledAt: now }
      return input.answer === 'coming' ? { ...called, deadline: Math.min(trip.deadline, Math.round(now + input.inMs)) } : called
    }
    case 'dismiss':
      if (input.by !== 'host') return null
      if (trip.state === 'returning' || trip.state === 'closed') return trip
      return trip.state === 'active' ? goHome(trip, 'dismissed') : null
    case 'reply':
      if (input.by !== 'host') return null
      return trip.state === 'active' ? { ...trip, reply: input.note } : null
    case 'give':
      if (input.by !== 'host') return null
      if (trip.pin) return trip.pin === input.pin ? trip : null
      return trip.state === 'active' ? { ...trip, pin: input.pin } : null
  }
}

/** Follows what time alone brings about. */
function settle(trip: Trip, { now, leaseUntil }: World): Trip {
  const leaseOver = leaseUntil <= now
  if (trip.state === 'preparing') {
    if (trip.deadline <= now) return close(trip, 'prepare_failed')
    if (trip.hostReady && (trip.sourceHidden || leaseOver))
      return { ...trip, state: 'active', startedAt: now, deadline: Math.round(now + trip.stayMs) }
  }
  if (trip.state === 'active') {
    if (trip.deadline <= now) return settle(goHome(trip, 'went_home'), { now, leaseUntil })
    if (hostLostAt(trip, leaseUntil) <= now) return settle(goHome(trip, 'host_offline'), { now, leaseUntil })
  }
  if (trip.state === 'returning' && leaseOver) return close(trip, trip.reason)
  return trip
}

const hostLostAt = (trip: Trip, leaseUntil: number) => Math.max(leaseUntil, trip.startedAt ?? 0) + HOST_GRACE_MS

const goHome = (trip: Trip, reason: CloseReason): Trip => ({ ...trip, state: 'returning', reason })
const close = (trip: Trip, reason: CloseReason | null): Trip => ({ ...trip, state: 'closed', reason })

/** When `tick` may change something next. */
export function nextTick(trip: Trip, leaseUntil: number): number | null {
  switch (trip.state) {
    case 'preparing':
      return trip.hostReady && leaseUntil ? Math.min(trip.deadline, leaseUntil) : trip.deadline
    case 'active':
      return Math.min(trip.deadline, hostLostAt(trip, leaseUntil))
    case 'returning':
      return leaseUntil
    case 'closed':
      return null
  }
}

/** What one of the two may know. */
export function viewFor(party: Party, trip: Trip, loose: boolean): Visit {
  const { stayMs, hostReady, sourceHidden, startedAt, calledAt, endedAt, hostMascotId, hostMascotName, epochs, goalId, ...visit } =
    trip
  if (party === 'host') return { ...visit, loose, called: null }
  return {
    ...visit,
    loose,
    deadline: null,
    bond: null,
    reply: null,
    pin: trip.state === 'closed' ? visit.pin : null,
    reason: visit.reason === 'dismissed' ? 'went_home' : visit.reason,
  }
}
