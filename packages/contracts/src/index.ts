import { z } from 'zod'

export const PROTOCOL = 1
export const REVISION_HEADER = 'x-anone-revision'

export const VISIT_MINUTES = [15, 30, 60] as const
export const PINS = ['paper-plane', 'star', 'leaf', 'coffee'] as const

export const id = z.uuid()
export const pin = z.enum(PINS)
export const receiveMode = z.enum(['ask', 'auto', 'deny'])
export const visitState = z.enum(['requested', 'preparing', 'active', 'returning', 'closed'])
export const visitAction = z.enum(['accept', 'decline', 'cancel', 'ready', 'hidden', 'recall', 'dismiss'])
export const closeReason = z.enum([
  'declined',
  'cancelled',
  'expired',
  'prepare_failed',
  'time_up',
  'recalled',
  'dismissed',
  'host_offline',
  'unfriended',
])

const key = z.string().regex(/^[a-zA-Z][a-zA-Z0-9-]{0,63}$/)
const few = <T extends z.ZodType>(max: number, value: T) =>
  z.record(key, value).refine((all) => Object.keys(all).length <= max)
/**
 * What a mascot looks like: an appearance of Ambit, version 2. It only names parts by ID and revision, and every app has the
 * files of the same official parts itself. So nothing that a friend chose makes a PC load anything.
 */
export const look = z.strictObject({
  version: z.literal(2),
  characterId: z.enum(['human-v1']),
  parts: few(16, z.string().regex(/^[a-z][a-z0-9-]{0,63}@[1-9][0-9]{0,5}$/).nullable()),
  morphs: few(64, z.number().min(-1).max(1)),
  materials: few(32, z.strictObject({ color: z.string().regex(/^#[0-9a-f]{6}$/) })),
})

export const HABITS = [
  'shy_of_strangers',
  'walk_before_bed',
  'freeze',
  'look_up',
  'look_round',
  'slow_to_wake',
  'linger',
  'look_after',
] as const
export const habit = z.enum(HABITS)
const shift = z.number().int().min(-15).max(15)
/** What has become of a mascot since it was born. What it was born with follows from its ID, in every app the same way. */
export const nature = z.object({
  /** How far each of the Big Five has moved. */
  shifts: z.object({
    extraversion: shift,
    openness: shift,
    agreeableness: shift,
    neuroticism: shift,
    conscientiousness: shift,
  }),
  habits: z.array(habit),
})

const text = (max: number) => z.string().trim().min(1).max(max)
export const displayName = text(24)
export const note = text(160)

export const visit = z.object({
  id,
  mascotId: id,
  mascotName: z.string(),
  /** null: the look that everyone starts with. */
  look: look.nullable(),
  nature,
  ownerId: id,
  ownerName: z.string(),
  hostId: id,
  hostName: z.string(),
  startedBy: z.enum(['owner', 'host']),
  state: visitState,
  ownerOk: z.boolean(),
  hostOk: z.boolean(),
  minutes: z.number().int(),
  note: z.string().nullable(),
  /** The end of the wait, of the preparation or of the stay, depending on the state. Unix milliseconds. */
  deadline: z.number().int(),
  reason: closeReason.nullable(),
  /** The host sees it at once. The owner sees it when the mascot is back. */
  pin: pin.nullable(),
  version: z.number().int(),
})

export const friend = z.object({
  userId: id,
  name: z.string(),
  mascotId: id,
  mascotName: z.string(),
  /** How I receive this friend's mascot. */
  receive: receiveMode,
})

export const memory = z.object({
  visitId: id,
  mascotId: id,
  mascotName: z.string(),
  giverId: id,
  giverName: z.string(),
  ownerId: id,
  pin,
  worn: z.boolean(),
  at: z.number().int(),
})

export const state = z.object({
  protocol: z.literal(PROTOCOL),
  revision: z.number().int(),
  serverTime: z.number().int(),
  me: z.object({ userId: id, name: z.string(), mascotId: id, mascotName: z.string(), look: look.nullable(), nature }),
  friends: z.array(friend),
  visits: z.array(visit),
  memories: z.array(memory),
})

export const turn = z.object({
  id,
  mascotId: id,
  prompt: z.string(),
  /** What there is of the answer so far. */
  answer: z.string(),
  status: z.enum(['pending', 'done', 'failed']),
  at: z.number().int(),
})
export const turns = z.object({ turns: z.array(turn) })

export const event = z.discriminatedUnion('type', [
  z.object({ type: z.literal('changed'), revision: z.number().int() }),
  z.object({ type: z.literal('turn'), turn }),
])

const code = text(200)
export const checkCode = z.object({ code })
/** The app makes the token, which begins with the ID of the user, and the ID of the mascot. So the same again is no second one. */
export const createAccount = z.object({
  token: z.string().max(200),
  mascotId: id,
  name: displayName,
  mascotName: displayName,
  look: look.nullable(),
  code,
})
export const account = z.object({ token: z.string(), userId: id, mascotId: id })
export const invite = z.object({ code: z.string(), expiresAt: z.number().int() })
export const redeemInvite = z.object({ code })
export const updateFriend = z.object({ receive: receiveMode })
export const requestVisit = z.object({
  id,
  hostId: id,
  minutes: z.union(VISIT_MINUTES.map((m) => z.literal(m))),
  note: note.nullable().default(null),
})
export const actOnVisit = z.object({ action: visitAction })
export const setLook = z.object({ look })
export const givePin = z.object({ pin })
export const updateMemory = z.object({ worn: z.boolean() })
export const sendTurn = z.object({ id, mascotId: id, epoch: z.number().int(), text: text(2000) })
const times = z.number().int().min(0).max(100_000)
/** How often something has happened to a mascot since the lease with this epoch began. Nothing of when, or of what was said. */
export const deeds = z.strictObject({ strokes: times, bothers: times, plays: times, talks: times, moves: times })
export const lived = z.object({ epoch: z.number().int(), deeds })
export const holdLease = z.object({ epoch: z.number().int() })
export const lease = z.object({
  epoch: z.number().int(),
  validForMs: z.number().int(),
  renewAfterMs: z.number().int(),
})

export const errorCode = z.enum([
  'UNAUTHORIZED',
  'NOT_FOUND',
  'INVALID',
  'BAD_CODE',
  'UNAVAILABLE',
  'CONFLICT',
  'NOT_HERE',
  'LEASE_LOST',
  'TOO_MANY',
  'INTERNAL',
])
export const apiError = z.object({ code: errorCode, retryable: z.boolean(), requestId: z.string() })

export type Look = z.infer<typeof look>
export type Habit = z.infer<typeof habit>
export type Nature = z.infer<typeof nature>
export type Deeds = z.infer<typeof deeds>
export type Pin = z.infer<typeof pin>
export type ReceiveMode = z.infer<typeof receiveMode>
export type VisitState = z.infer<typeof visitState>
export type VisitAction = z.infer<typeof visitAction>
export type CloseReason = z.infer<typeof closeReason>
export type Visit = z.infer<typeof visit>
export type Friend = z.infer<typeof friend>
export type Memory = z.infer<typeof memory>
export type State = z.infer<typeof state>
export type Turn = z.infer<typeof turn>
export type SendTurn = z.infer<typeof sendTurn>
export type Event = z.infer<typeof event>
export type Account = z.infer<typeof account>
export type Invite = z.infer<typeof invite>
export type RequestVisit = z.infer<typeof requestVisit>
export type Lease = z.infer<typeof lease>
export type ErrorCode = z.infer<typeof errorCode>
export type ApiError = z.infer<typeof apiError>
