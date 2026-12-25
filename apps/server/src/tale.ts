import type { Deeds, Tale, TaleKind } from '@anone/contracts'
import type { Dice } from './outing.ts'
import type { Traits } from './traits.ts'
import type { Trip } from './visit.ts'

const HOUR = 3_600_000
const DAY = 24 * HOUR
const JAPAN_MS = 9 * HOUR

/** What comes to mind first. */
const KINDS: TaleKind[] = ['quarrelled', 'made_up', 'pin', 'played', 'host_out', 'petted', 'late', 'busy', 'host_slept']

/** How easily it tells what it has seen, from 0 to 100. The same as in crates/anone-behavior. */
export const gossip = ({ extraversion, conscientiousness }: Traits) => (extraversion + 100 - conscientiousness) / 2

/** Whether it tells others what it hears and how they are doing. It says so itself, before anyone has told it anything. */
export const isLoose = (traits: Traits) => gossip(traits) >= 50

/** All that has happened on a visit and can be told. */
export function happened(trip: Trip, deeds: Deeds, hostWasOut: boolean): TaleKind[] {
  const start = trip.startedAt ?? 0
  const hour = Math.floor(((start + JAPAN_MS) % DAY) / HOUR)
  const is: Partial<Record<TaleKind, boolean>> = {
    quarrelled: deeds.quarrels > 0,
    made_up: trip.bond === 'made_up' && !deeds.quarrels && deeds.plays + deeds.chats > 0,
    pin: trip.pin !== null,
    played: deeds.plays > 0,
    host_out: hostWasOut,
    petted: deeds.strokes > 0,
    late: hour >= 23 || hour < 4,
    busy: deeds.busy > 0,
    host_slept: deeds.naps > 0,
  }
  return KINDS.filter((kind) => is[kind])
}

/** What it tells at home, and when: at once, when it is asked, or when it comes back to its mind days later. */
export function talesOf(trip: Trip, kinds: TaleKind[], traits: Traits, now: number, dice: Dice, pace: number): Tale[] {
  const tale = (kind: TaleKind, asked: boolean, at: number, text: string | null = null): Tale => ({
    visitId: trip.id,
    kind,
    hostName: trip.hostName,
    hostMascotName: trip.hostMascotName,
    text,
    asked,
    at: Math.round(at),
  })
  // What it was given to say, it says, whoever it is.
  const tales = trip.reply ? [tale('message', false, now, trip.reply)] : []
  const talks = gossip(traits) + 30 * dice() - 15
  const most = talks < 25 ? 0 : talks < 45 ? 1 : talks < 65 ? 2 : 3
  // How someone there is doing, only the loose-tongued tell.
  const told = kinds.filter((kind) => isLoose(traits) || !['late', 'busy', 'host_slept'].includes(kind)).slice(0, most)
  told.forEach((kind, i) => {
    if (dice() < 0.2) tales.push(tale(kind, false, now + ((1 + 3 * dice()) * DAY) / pace))
    else tales.push(tale(kind, talks < 50, now + (i * 3 * 60_000) / pace))
  })
  return tales
}
