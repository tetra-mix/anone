import { z } from 'zod'

/**
 * It goes up when an app or a server from before would no longer understand the other. What is only added stays optional, on both
 * sides, and does not count. `fixtures/published` has what the first version with this number has sent, and the tests hold us to it.
 */
export const PROTOCOL = 1
export const REVISION_HEADER = 'x-anone-revision'
/** `local`: this app thinks for its mascot itself, and the server does not. Apps that do not send it leave that to the server. */
export const BRAIN_HEADER = 'x-anone-brain'
/** The key of this PC, by which another PC can reach it with iroh. Apps that do not send it only know WebRTC. */
export const PEER_HEADER = 'x-anone-peer'

export const id = z.uuid()
/** `ask`: this person has not been told yet that mascots come without asking, so none comes. */
export const receiveMode = z.enum(['ask', 'auto', 'deny'])
/** `connecting` is only for visits with a `link`. Apps without a brain of their own never hear of it. */
export const visitState = z.enum(['preparing', 'connecting', 'active', 'returning', 'closed'])
/** How two mascots get along, as far as it is to be seen. `made_up`: they had a quarrel, and this is the first time since. */
export const bond = z.enum(['close', 'plain', 'distant', 'made_up'])
/** How attached a mascot is to its owner. It has no words for that, and nobody is told. */
export const fondness = z.enum(['close', 'plain', 'apart'])
export const visitAction = z.enum(['ready', 'hidden', 'call', 'dismiss', 'leave'])
/** What both PCs say of the link between them. */
export const linkAction = z.enum(['connected', 'lost'])
export const closeReason = z.enum([
  'prepare_failed',
  'went_home',
  /** Only the host is told that. */
  'dismissed',
  'host_offline',
  'unfriended',
])

const key = z.string().regex(/^[a-zA-Z][a-zA-Z0-9-]{0,63}$/)
const few = <T extends z.ZodType>(max: number, value: T) =>
  z.record(key, value).refine((all) => Object.keys(all).length <= max)
const paint = z.strictObject({ color: z.string().regex(/^#[0-9a-f]{6}$/) })
/**
 * What a mascot looks like: an appearance of Ambit, version 2. It only names parts by ID and revision, and every app has the
 * files of the same official parts itself. So nothing that a friend chose makes a PC load anything.
 */
export const look = z.strictObject({
  version: z.literal(2),
  characterId: z.enum(['human-v1']),
  parts: few(16, z.string().regex(/^[a-z][a-z0-9-]{0,63}@[1-9][0-9]{0,5}$/).nullable()),
  morphs: few(64, z.number().min(-1).max(1)),
  materials: few(32, paint),
  /** What it wears, by slot. A look from before there was anything to wear has none. */
  accessories: few(8, z.strictObject({ asset: z.string().regex(/^[a-z][a-z0-9-]{0,63}$/), materials: few(4, paint).optional() })).optional(),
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
/** What a mascot does for fun: the first three with another one, and the others also when it is alone. `climb` is up on windows. */
export const PASTIMES = ['hop', 'chase', 'ball', 'book', 'computer', 'magnifier', 'walk', 'watch', 'climb', 'pointer'] as const
export const pastime = z.enum(PASTIMES)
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
  /** What it is taken with right now, the oldest first. It shows in what it does, and may come up in a talk. */
  into: z.array(pastime).optional(),
})

const text = (max: number) => z.string().trim().min(1).max(max)
export const displayName = text(24)
export const note = text(160)

/** The public key of a PC, as iroh writes it. */
export const peerKey = z.string().regex(/^[0-9a-f]{64}$/)

/** How two PCs find each other for a visit. What they then say to each other never comes by the server. */
export const link = z.object({
  /** Of the visit. It goes up with each one of this mascot. */
  epoch: z.number().int(),
  /** For one connection. There is a new one each time that they have to find each other again. */
  nonce: id,
  /** Both have said that they are connected. */
  up: z.boolean(),
  /** Without it they use WebRTC. That never changes during a visit. */
  way: z.enum(['iroh']).optional(),
})

/** What helps one of the two PCs to find the other. It is asked for right before each connection, and nobody writes it down. */
export const ways = z.object({
  /** With a name and a credential it is a relay, for when there is no direct way. They are of use for that visit only. */
  ice: z.array(z.object({ urls: z.array(z.string()), username: z.string().optional(), credential: z.string().optional() })),
  /** Only when the link is by iroh. Both look for each other at these relays, and `token` lets them in there. */
  iroh: z.object({ peer: peerKey, relays: z.array(z.string()), token: z.string().optional() }).optional(),
})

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
  state: visitState,
  note: z.string().nullable(),
  /** The end of the preparation or of the stay, in Unix milliseconds. Only the host is told. */
  deadline: z.number().int().nullable(),
  /** It may tell others what it hears. The person can see that before they say anything. */
  loose: z.boolean(),
  /** With the mascot that lives there. Only the host is told. */
  bond: bond.nullable(),
  /** What the host has given it to say at home. The owner hears it from the mascot. */
  reply: z.string().nullable(),
  /** What the mascot said to its owner, who called it. The host is not told. */
  called: z.enum(['coming', 'staying']).nullable(),
  reason: closeReason.nullable(),
  /** There are no pins any more. Apps from before look for one, and are told that there is none. */
  pin: z.string().nullable().optional(),
  version: z.number().int(),
  /** Only while the mascot is on its way or there, and only when its head stays at home. Without it, the server speaks for it. */
  link: link.optional(),
})

export const friend = z.object({
  userId: id,
  name: z.string(),
  mascotId: id,
  mascotName: z.string(),
  /** null: the look that everyone starts with. Not there: nobody has told this home yet. */
  look: look.nullable().optional(),
  /** How I receive this friend's mascot. */
  receive: receiveMode,
  /** What my mascot tells this friend when it is there the next time. */
  note: z.string().nullable(),
})

/** What can be told of a visit. Each of them has really happened, and nothing else is ever told. */
export const taleKind = z.enum([
  'played',
  'petted',
  'quarrelled',
  'made_up',
  'host_slept',
  'host_out',
  'busy',
  'late',
  'message',
])
/** Something that the own mascot has to tell. What it keeps to itself is not here. */
export const tale = z.object({
  visitId: id,
  kind: taleKind,
  hostName: z.string(),
  hostMascotName: z.string(),
  /** The words of the host, for a `message`. */
  text: z.string().nullable(),
  /** It waits to be asked. */
  asked: z.boolean(),
  /** From when on it tells that, in Unix milliseconds. */
  at: z.number().int(),
})

export const state = z.object({
  protocol: z.literal(PROTOCOL),
  revision: z.number().int(),
  serverTime: z.number().int(),
  me: z.object({
    userId: id,
    name: z.string(),
    mascotId: id,
    mascotName: z.string(),
    look: look.nullable(),
    nature,
    fondness,
    loose: z.boolean(),
    /** Until when no mascot comes to visit, in Unix milliseconds. Nobody else is told. */
    restUntil: z.number().int().nullable(),
    /** Whether mascots recall earlier conversations with this person. Not there: the server is from before it was asked. */
    remembers: z.boolean().optional(),
    /** The company that makes the answers, and gets what is said for that. None: it stays on the server. */
    answersBy: z.string().optional(),
  }),
  friends: z.array(friend),
  visits: z.array(visit),
  /** Were the pins. Apps from before need the list, which is always empty. */
  memories: z.array(z.unknown()).optional(),
  tales: z.array(tale),
})

/** A conversation goes on until nothing was said for this long. What is to be kept secret counts for all of it. */
export const CONVERSATION_MS = 30 * 60_000
export const turn = z.object({
  id,
  mascotId: id,
  prompt: z.string(),
  /** What there is of the answer so far. */
  answer: z.string(),
  status: z.enum(['pending', 'done', 'failed']),
  /** The mascot tells nobody. Once it is so, it stays so. */
  secret: z.boolean(),
  at: z.number().int(),
})
export const turns = z.object({ turns: z.array(turn) })

/** The owner's PC offers, and the other one answers. All that they need is in the one text, an SDP. */
export const signal = z.strictObject({ nonce: id, kind: z.enum(['offer', 'answer']), sdp: z.string().min(1).max(12_000) })

export const event = z.discriminatedUnion('type', [
  z.object({ type: z.literal('changed'), revision: z.number().int() }),
  z.object({ type: z.literal('turn'), turn }),
  /** From the other PC of a visit. The server keeps no copy. */
  z.object({ type: z.literal('signal'), visitId: id, signal }),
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
  /** A friend's invite, or the operator's code. Without one, someone begins alone, to invite others. */
  code: code.optional(),
})
export const account = z.object({ token: z.string(), userId: id, mascotId: id })
export const invite = z.object({ code: z.string(), expiresAt: z.number().int() })
export const redeemInvite = z.object({ code })
export const updateFriend = z.object({ receive: receiveMode.exclude(['ask']) })
export const setNote = z.object({ note: note.nullable() })
export const setRest = z.object({ on: z.boolean() })
export const setRemembers = z.object({ on: z.boolean() })
export const setReply = z.object({ note })
export const actOnVisit = z.union([z.object({ action: visitAction }), z.object({ action: linkAction, nonce: id })])
/** For this connection. */
export const askWays = z.object({ nonce: id })
/** The own mascot wants to go and see someone. Only for apps that think for it. */
export const setOut = z.object({ hostId: id })
export const setLook = z.object({ look })
export const sendTurn = z.object({
  id,
  mascotId: id,
  epoch: z.number().int(),
  text: text(2000),
  /** The company that the person has been told this goes to. Without it, nothing goes there. */
  sentTo: z.string().max(40).optional(),
})
const times = z.number().int().min(0).max(100_000)
/** How often something has happened to a mascot since the lease with this epoch began. Nothing of when, or of what was said. */
export const deeds = z.strictObject({
  strokes: times,
  bothers: times,
  /** With the other mascot. */
  plays: times,
  chats: times,
  quarrels: times,
  /** What the person at the PC said to it. */
  talks: times,
  moves: times,
  /** Only for a guest, and only whether it was so: the mascot that lives there slept, and the person had work to do. */
  naps: times,
  busy: times,
  /** What it has done for fun. */
  pastimes: z.partialRecord(pastime, times).optional(),
})
const drive = z.number().int().min(0).max(100)
/** How a mascot feels. It takes that along from one PC to the next. */
export const mood = z.strictObject({ energy: drive, curiosity: drive, company: drive, space: drive })
/**
 * Something that it would like to do now, if it can. Why is not said, and neither is what else it has in mind. `with` is the mascot to
 * do it with. A host is only told of what has to do with the mascot that lives there.
 */
export const errand = z.object({
  id,
  kind: z.enum(['rest', 'explore', 'play', 'talk']),
  with: id.nullable(),
  /** For how much longer. */
  forMs: z.number().int(),
})
/** What has become of an errand. The same twice counts once. */
export const errandDone = z.strictObject({ id, how: z.enum(['done', 'declined']) })
export const lived = z.object({ epoch: z.number().int(), deeds, mood: mood.optional(), errand: errandDone.optional() })
export const holdLease = z.object({ epoch: z.number().int() })
export const lease = z.object({
  epoch: z.number().int(),
  validForMs: z.number().int(),
  renewAfterMs: z.number().int(),
  /** Only when the lease begins. */
  mood: mood.optional(),
  errand: errand.optional(),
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
export type Accessory = NonNullable<Look['accessories']>[string]
export type Habit = z.infer<typeof habit>
export type Pastime = z.infer<typeof pastime>
export type Nature = z.infer<typeof nature>
export type Bond = z.infer<typeof bond>
export type Fondness = z.infer<typeof fondness>
export type TaleKind = z.infer<typeof taleKind>
export type Tale = z.infer<typeof tale>
export type Deeds = z.infer<typeof deeds>
export type ReceiveMode = z.infer<typeof receiveMode>
export type VisitState = z.infer<typeof visitState>
export type VisitAction = z.infer<typeof visitAction>
export type LinkAction = z.infer<typeof linkAction>
export type Link = z.infer<typeof link>
export type Signal = z.infer<typeof signal>
export type Ways = z.infer<typeof ways>
export type CloseReason = z.infer<typeof closeReason>
export type Visit = z.infer<typeof visit>
export type Friend = z.infer<typeof friend>
export type State = z.infer<typeof state>
export type Turn = z.infer<typeof turn>
export type SendTurn = z.infer<typeof sendTurn>
export type Event = z.infer<typeof event>
export type Account = z.infer<typeof account>
export type Invite = z.infer<typeof invite>
export type Mood = z.infer<typeof mood>
export type Errand = z.infer<typeof errand>
export type ErrandDone = z.infer<typeof errandDone>
export type Lease = z.infer<typeof lease>
export type ErrorCode = z.infer<typeof errorCode>
export type ApiError = z.infer<typeof apiError>
