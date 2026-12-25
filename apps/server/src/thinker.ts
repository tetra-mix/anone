import { z } from 'zod'
import type { Mood } from '@anone/contracts'
import type { Dice } from './outing.ts'
import type { Character } from './responder.ts'

export const GOAL_KINDS = ['rest', 'explore', 'visit', 'play', 'talk', 'revisit'] as const
export type GoalKind = (typeof GOAL_KINDS)[number]

/** Something that has happened. How the friends of the person are doing is not among it, and neither is what anyone said. */
export type Happening =
  | 'played'
  | 'chatted'
  | 'quarrelled'
  | 'made_up'
  | 'petted'
  | 'pin'
  | 'host_out'
  | 'talked'
  | 'moved'
  | 'went_out'
  | 'alone'

/**
 * All that a mascot gets to think about itself with. Others are only `p1`, and what has happened is only `e1`: there are no names,
 * no IDs, no times of day, and nothing of any conversation, not even that something came of one.
 */
export interface ThinkInput {
  region: 'self'
  daytime: 'morning' | 'day' | 'evening' | 'night'
  character: Character
  mood: Mood
  /** `settlesInMinutes`: after a quarrel, until they may see each other again. */
  peers: { id: string; bond: 'close' | 'plain' | 'distant' | 'cross'; settlesInMinutes: number | null }[]
  /** The latest first. `visit` was elsewhere, `hosted` was at home with a guest, and `day` is all of a day at home. */
  events: { id: string; kind: 'visit' | 'hosted' | 'day'; peer: string | null; daysAgo: number; had: Happening[] }[]
  goals: { id: string; kind: GoalKind; peer: string | null; inMinutes: number; untilMinutes: number }[]
  allowed: GoalKind[]
}

const minutes = (least: number) => z.number().int().min(least).max(1440)
const alias = z.string().max(8)
const idea = z.strictObject({
  kind: z.enum(GOAL_KINDS),
  peer: alias.nullable(),
  because: z.array(alias).max(3),
  afterMinutes: minutes(0),
  lifetimeMinutes: minutes(5),
})
const decision = z.discriminatedUnion('op', [
  z.strictObject({ op: z.literal('idle') }),
  z.strictObject({ op: z.literal('create'), idea }),
  z.strictObject({ op: z.literal('replace'), goal: alias, idea }),
  z.strictObject({ op: z.literal('drop'), goal: alias }),
  z.strictObject({ op: z.literal('defer'), goal: alias, afterMinutes: minutes(0) }),
])
export type Idea = z.infer<typeof idea>
export type Decision = z.infer<typeof decision>

/** Decides what a mascot would like to do next. Whether it can, and whether it has, is decided elsewhere. */
export interface Thinker {
  think(input: ThinkInput, signal: AbortSignal): Promise<Decision>
}

export const MOST_GOALS = 3
const NEEDS_PEER: GoalKind[] = ['visit', 'play', 'talk']
const NEEDS_REASON: GoalKind[] = [...NEEDS_PEER, 'revisit']

/** null: something is wrong with it. Then nothing of it counts, and nobody is asked again. */
export function check(answer: unknown, input: ThinkInput): Decision | null {
  const { data } = decision.safeParse(answer)
  if (!data) return null
  const goal = 'goal' in data ? input.goals.find((g) => g.id === data.goal) : undefined
  if ('goal' in data && !goal) return null
  if (data.op === 'defer') return data.afterMinutes < goal!.untilMinutes ? data : null
  if (data.op === 'create' && input.goals.length >= MOST_GOALS) return null
  if (!('idea' in data)) return data
  const { kind, peer, because } = data.idea
  const isSame = (g: ThinkInput['goals'][number]) => g !== goal && g.kind === kind && g.peer === peer
  const isRight =
    input.allowed.includes(kind) &&
    NEEDS_PEER.includes(kind) === (peer !== null) &&
    (peer === null || input.peers.some((p) => p.id === peer)) &&
    (because.length > 0 || !NEEDS_REASON.includes(kind)) &&
    because.every((id) => input.events.some((e) => e.id === id)) &&
    !input.goals.some(isSame)
  return isRight ? data : null
}

const PLEASANT: Happening[] = ['played', 'chatted', 'made_up', 'petted', 'pin']
const TIRING: Happening[] = ['played', 'moved', 'went_out']

/** Goes by a few rules and by chance. It is what mascots think with until there is a model, and whenever that fails. */
export class RuleThinker implements Thinker {
  constructor(private readonly dice: Dice) {}

  async think(input: ThinkInput): Promise<Decision> {
    if (input.goals.length >= MOST_GOALS) return { op: 'idle' }
    const idea = this.makeUp(input) ?? this.seeAgain(input) ?? this.likeLastTime(input) ?? this.haveEnough(input)
    return idea && input.allowed.includes(idea.kind) ? { op: 'create', idea } : { op: 'idle' }
  }

  private between = (least: number, most: number) => Math.round(least + (most - least) * this.dice())

  /** When a quarrel is about to be over, it would like to go there. */
  private makeUp({ events, peers, goals }: ThinkInput): Idea | null {
    for (const { id, peer, had } of events) {
      const after = peers.find((p) => p.id === peer && p.bond === 'cross')?.settlesInMinutes ?? Infinity
      if (!had.includes('quarrelled') || after > 720 || goals.some((g) => g.kind === 'visit' && g.peer === peer)) continue
      return { kind: 'visit', peer, because: [id], afterMinutes: after + this.between(10, 120), lifetimeMinutes: 720 }
    }
    return null
  }

  /** The day after a nice visit it would like to see the same one again, and the sociable more often than others. */
  private seeAgain({ events, peers, goals, character, daytime }: ThinkInput): Idea | null {
    if (daytime === 'night' || goals.some((g) => g.kind === 'visit')) return null
    const nice = events.find(
      ({ kind, peer, daysAgo, had }) =>
        kind !== 'day' &&
        daysAgo >= 1 &&
        daysAgo <= 3 &&
        had.some((what) => PLEASANT.includes(what)) &&
        !had.includes('quarrelled') &&
        peers.some((p) => p.id === peer && (p.bond === 'close' || p.bond === 'plain')),
    )
    if (!nice || this.dice() >= 0.1 + 0.003 * character.traits.sociability) return null
    return { kind: 'visit', peer: nice.peer, because: [nice.id], afterMinutes: this.between(30, 420), lifetimeMinutes: 240 }
  }

  /** It is about to see someone, and would like to do there what they did the last time. */
  private likeLastTime({ events, goals }: ThinkInput): Idea | null {
    for (const { peer, untilMinutes } of goals.filter((g) => g.kind === 'visit')) {
      const last = events.find((e) => e.peer === peer && (e.had.includes('played') || e.had.includes('chatted')))
      if (!last || last.had.includes('quarrelled') || goals.some((g) => g.peer === peer && g.kind !== 'visit')) continue
      const kind = last.had.includes('played') ? 'play' : 'talk'
      return { kind, peer, because: [last.id], afterMinutes: 0, lifetimeMinutes: Math.max(5, Math.min(1440, untilMinutes + 60)) }
    }
    return null
  }

  /** After a full day it goes to rest early. */
  private haveEnough({ events, goals, mood, daytime }: ThinkInput): Idea | null {
    const today = events.find((e) => e.kind === 'day' && e.daysAgo === 0)
    const isLate = daytime === 'evening' || daytime === 'night'
    const isFull = today && today.had.filter((what) => TIRING.includes(what)).length >= 2
    if (!isLate || !isFull || mood.energy > 60 || goals.some((g) => g.kind === 'rest')) return null
    return { kind: 'rest', peer: null, because: [today.id], afterMinutes: this.between(0, 20), lifetimeMinutes: 90 }
  }
}
