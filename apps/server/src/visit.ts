import type { CloseReason, Look, Nature, Pin, Visit } from '@anone/contracts'

const MINUTE = 60_000

/** How long a request waits for the other person. */
export const WAIT_MS = 12 * 60 * MINUTE
/** Longer than a lease, so that a home whose PC just died can still let its mascot go. */
export const PREPARE_MS = 75_000
export const LEASE_MS = 60_000
export const RENEW_MS = 20_000
/** From the end of the host's lease until the mascot goes home. */
export const HOST_GRACE_MS = 2 * MINUTE

export type Party = 'owner' | 'host'

/** The visit as the mascot's home base knows it. `pin` is there from the moment the host picks it. */
export type Trip = Visit & { hostReady: boolean; sourceHidden: boolean; startedAt: number | null }

export type Input =
  | { type: 'accept' | 'decline' | 'cancel'; by: Party }
  | { type: 'begin' }
  | { type: 'ready' | 'dismiss'; by: Party }
  | { type: 'hidden'; by: Party }
  | { type: 'recall'; by: Party }
  | { type: 'give'; by: Party; pin: Pin }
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
  return settled === trip ? trip : { ...settled, version: trip.version + 1 }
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
    case 'accept':
      if (trip.state !== 'requested') return trip.state === 'closed' || input.by === trip.startedBy ? null : trip
      if (input.by === 'owner') return trip.ownerOk ? trip : { ...trip, ownerOk: true }
      return trip.hostOk ? trip : { ...trip, hostOk: true }
    case 'decline':
      if (input.by === trip.startedBy) return null
      if (trip.state === 'closed') return trip.reason === 'declined' ? trip : null
      return trip.state === 'requested' ? close(trip, 'declined') : null
    case 'cancel':
      if (trip.state === 'closed') return trip.reason === 'cancelled' ? trip : null
      if (trip.state === 'preparing') return close(trip, 'cancelled')
      return trip.state === 'requested' && input.by === trip.startedBy ? close(trip, 'cancelled') : null
    case 'begin':
      if (trip.state !== 'requested' || !trip.ownerOk || !trip.hostOk) return null
      return { ...trip, state: 'preparing', deadline: now + PREPARE_MS }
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
    case 'recall':
      if (input.by !== 'owner') return null
      if (trip.state === 'returning' || trip.state === 'closed') return trip
      return trip.state === 'active' ? goHome(trip, 'recalled') : null
    case 'dismiss':
      if (input.by !== 'host') return null
      if (trip.state === 'returning' || trip.state === 'closed') return trip
      return trip.state === 'active' ? goHome(trip, 'dismissed') : null
    case 'give':
      if (input.by !== 'host') return null
      if (trip.pin) return trip.pin === input.pin ? trip : null
      return trip.state === 'active' ? { ...trip, pin: input.pin } : null
  }
}

/** Follows what time alone brings about. */
function settle(trip: Trip, { now, leaseUntil }: World): Trip {
  const leaseOver = leaseUntil <= now
  if (trip.state === 'requested' && trip.deadline <= now) return close(trip, 'expired')
  if (trip.state === 'preparing') {
    if (trip.deadline <= now) return close(trip, 'prepare_failed')
    if (trip.hostReady && (trip.sourceHidden || leaseOver))
      return { ...trip, state: 'active', startedAt: now, deadline: now + trip.minutes * MINUTE }
  }
  if (trip.state === 'active') {
    if (trip.deadline <= now) return settle(goHome(trip, 'time_up'), { now, leaseUntil })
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
    case 'requested':
      return trip.deadline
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
export function viewFor(party: Party, trip: Trip): Visit {
  const { hostReady: _, sourceHidden: __, startedAt: ___, ...visit } = trip
  return party === 'host' || trip.state === 'closed' ? visit : { ...visit, pin: null }
}
