import * as contracts from '@anone/contracts'
import { type ErrorCode, REVISION_HEADER } from '@anone/contracts'
import { type Context, Hono } from 'hono'
import type { z } from 'zod'
import { type Env, homeOf, mascotOf } from './env.ts'
import type { Person } from './home.ts'
import type { Result } from './result.ts'
import { homeIdOf, makeCode, sameSecret } from './secret.ts'

export { Home } from './home.ts'
export { Mascot } from './mascot.ts'

const STATUS = {
  UNAUTHORIZED: 401,
  NOT_FOUND: 404,
  INVALID: 422,
  BAD_CODE: 403,
  UNAVAILABLE: 409,
  CONFLICT: 409,
  NOT_HERE: 409,
  LEASE_LOST: 409,
  TOO_MANY: 429,
  INTERNAL: 500,
} as const satisfies Record<ErrorCode, number>

const MAX_BODY = 16_384

class Refusal extends Error {
  constructor(readonly code: ErrorCode) {
    super(code)
  }
}

type App = { Bindings: Env; Variables: { me: Person; token: string } }
type C = Context<App>

const app = new Hono<App>()

app.onError((error, c) => {
  const code = error instanceof Refusal ? error.code : 'INTERNAL'
  const requestId = crypto.randomUUID()
  // The error itself could hold what someone wrote.
  if (code === 'INTERNAL') console.error({ requestId, code, name: error.name })
  return c.json({ code, retryable: code === 'INTERNAL' || code === 'TOO_MANY', requestId }, STATUS[code])
})
app.notFound(() => {
  throw new Refusal('NOT_FOUND')
})

async function read<T extends z.ZodType>(c: C, schema: T): Promise<z.output<T>> {
  const body = await c.req.text()
  if (body.length > MAX_BODY) throw new Refusal('INVALID')
  try {
    return schema.parse(JSON.parse(body))
  } catch {
    throw new Refusal('INVALID')
  }
}

function param(c: C, name: string) {
  const parsed = contracts.id.safeParse(c.req.param(name))
  if (!parsed.success) throw new Refusal('NOT_FOUND')
  return parsed.data
}

function unwrap<T>(result: Result<T>): T {
  if (!result.ok) throw new Refusal(result.code)
  return result.value
}

const myHome = (c: C) => homeOf(c.env, c.var.me.userId)

app.get('/health', (c) => c.json({ protocol: contracts.PROTOCOL }))

/** Codes are long, but the operator chooses one of them. The address is only counted, and never kept. */
async function limitTries(c: C) {
  const { success } = await c.env.CODE_TRIES.limit({ key: c.req.header('cf-connecting-ip') ?? 'unknown' })
  if (!success) throw new Refusal('TOO_MANY')
}

const isOperators = async (c: C, code: string) => !!c.env.SIGNUP_CODE && (await sameSecret(code, c.env.SIGNUP_CODE))

// It says no more than that: not whose code it is, and not why one does not work.
app.post('/v1/codes/check', async (c) => {
  const { code } = await read(c, contracts.checkCode)
  await limitTries(c)
  const inviterId = homeIdOf(code)
  const works = inviterId ? await homeOf(c.env, inviterId).offers(code) : await isOperators(c, code)
  if (!works) throw new Refusal('BAD_CODE')
  return c.json(null)
})

// Any step may be the last one that happens. The app then asks again with the same IDs, and this goes on from there.
app.post('/v1/accounts', async (c) => {
  const { token, mascotId, name, mascotName, look, code } = await read(c, contracts.createAccount)
  await limitTries(c)
  const userId = homeIdOf(token)
  if (!userId) throw new Refusal('INVALID')
  const account = { token, userId, mascotId } satisfies contracts.Account
  const home = homeOf(c.env, userId)
  const vacancy = await home.vacancy(token)
  if (vacancy === 'taken') throw new Refusal('CONFLICT')
  if (vacancy === 'mine') return c.json(account, 201)
  const inviterId = homeIdOf(code)
  if (!inviterId && !(await isOperators(c, code))) throw new Refusal('BAD_CODE')

  const me: Person = { userId, name, mascotId, mascotName, look }
  await home.init(me, token)
  const mascot = mascotOf(c.env, mascotId)
  if (!(await mascot.init({ mascotId, mascotName, look, ownerId: userId, ownerName: name }))) {
    await home.discard()
    throw new Refusal('CONFLICT')
  }
  if (inviterId) {
    const inviter = await homeOf(c.env, inviterId).welcome(code, me)
    if (!inviter) {
      if (await home.discard()) await mascot.discard(userId)
      throw new Refusal('BAD_CODE')
    }
    await home.addFriend(inviter)
  }
  await home.settle()
  return c.json(account, 201)
})

app.use('/v1/*', async (c, next) => {
  const token = /^Bearer (\S+)$/.exec(c.req.header('authorization') ?? '')?.[1]
  const userId = token && homeIdOf(token)
  const session = userId ? await homeOf(c.env, userId).authenticate(token) : null
  if (!session) throw new Refusal('UNAUTHORIZED')
  c.set('me', session.me)
  await next()
  // The revision from before the call: what the call changed must look new to the app.
  if (c.res.status !== 101) c.header(REVISION_HEADER, String(session.revision))
})

app.get('/v1/state', async (c) => c.json(await myHome(c).state(c.req.header(contracts.BRAIN_HEADER) === 'local')))
app.get('/v1/events', (c) => {
  if (c.req.header('upgrade') !== 'websocket') throw new Refusal('INVALID')
  return myHome(c).fetch(c.req.raw)
})

app.post('/v1/invites', async (c) => c.json(unwrap(await myHome(c).createInvite()), 201))
app.post('/v1/friends', async (c) => {
  const { code } = await read(c, contracts.redeemInvite)
  return c.json(unwrap(await myHome(c).redeem(code)))
})
app.patch('/v1/friends/:id', async (c) => {
  const { receive } = await read(c, contracts.updateFriend)
  return c.json(unwrap(await myHome(c).setReceive(param(c, 'id'), receive)))
})
app.put('/v1/friends/:id/note', async (c) => {
  const { note } = await read(c, contracts.setNote)
  return c.json(unwrap(await myHome(c).setNote(param(c, 'id'), note)))
})
app.put('/v1/rest', async (c) => {
  const { on } = await read(c, contracts.setRest)
  await myHome(c).rest(on)
  return c.json(null)
})
app.put('/v1/remembers', async (c) => {
  const { on } = await read(c, contracts.setRemembers)
  await myHome(c).remember(on)
  return c.json(null)
})
app.delete('/v1/friends/:id', async (c) => c.json(unwrap(await myHome(c).unfriend(param(c, 'id')))))
app.patch('/v1/memories/:id', async (c) => {
  const { worn } = await read(c, contracts.updateMemory)
  return c.json(unwrap(await myHome(c).setWorn(param(c, 'id'), worn)))
})

app.post('/v1/turns', async (c) => c.json(unwrap(await myHome(c).say(await read(c, contracts.sendTurn))), 202))
app.put('/v1/turns/:id/secret', async (c) => c.json(unwrap(await myHome(c).setSecret(param(c, 'id')))))
app.get('/v1/mascots/:mascot/turns', async (c) => c.json({ turns: await myHome(c).turns(param(c, 'mascot')) }))
app.delete('/v1/mascots/:mascot/turns', async (c) => {
  await myHome(c).clearTurns(param(c, 'mascot'))
  return c.json(null)
})

const mascot = (c: C) => mascotOf(c.env, param(c, 'mascot'))

app.put('/v1/mascots/:mascot/look', async (c) => {
  const { look } = await read(c, contracts.setLook)
  return c.json(unwrap(await mascot(c).dress(c.var.me.userId, look)))
})
app.post('/v1/visits', async (c) => {
  const { hostId } = await read(c, contracts.setOut)
  return c.json(unwrap(await mascotOf(c.env, c.var.me.mascotId).goToSee(c.var.me.userId, hostId)), 201)
})
app.post('/v1/mascots/:mascot/visits/:visit/actions', async (c) => {
  const input = await read(c, contracts.actOnVisit)
  const [me, visit] = [c.var.me.userId, param(c, 'visit')]
  if ('nonce' in input) return c.json(unwrap(await mascot(c).link(me, visit, input.action, input.nonce)))
  return c.json(unwrap(await mascot(c).act(me, visit, input.action)))
})
app.post('/v1/mascots/:mascot/visits/:visit/ways', async (c) => {
  const { nonce } = await read(c, contracts.askWays)
  return c.json(unwrap(await mascot(c).ways(c.var.me.userId, param(c, 'visit'), nonce)))
})
app.post('/v1/mascots/:mascot/visits/:visit/signal', async (c) => {
  return c.json(unwrap(await mascot(c).signal(c.var.me.userId, param(c, 'visit'), await read(c, contracts.signal))))
})
app.put('/v1/mascots/:mascot/visits/:visit/pin', async (c) => {
  const { pin } = await read(c, contracts.givePin)
  return c.json(unwrap(await mascot(c).give(c.var.me.userId, param(c, 'visit'), pin)))
})
app.put('/v1/mascots/:mascot/visits/:visit/reply', async (c) => {
  const { note } = await read(c, contracts.setReply)
  return c.json(unwrap(await mascot(c).reply(c.var.me.userId, param(c, 'visit'), note)))
})
app.delete('/v1/tales/:visit/:kind', async (c) => {
  const kind = contracts.taleKind.safeParse(c.req.param('kind'))
  if (!kind.success) throw new Refusal('NOT_FOUND')
  await myHome(c).told(param(c, 'visit'), kind.data)
  return c.json(null)
})
app.put('/v1/mascots/:mascot/lived', async (c) => {
  return c.json(unwrap(await mascot(c).lived(c.var.me.userId, await read(c, contracts.lived))))
})
app.post('/v1/mascots/:mascot/lease/claim', async (c) => c.json(unwrap(await mascot(c).claim(c.var.me.userId))))
app.post('/v1/mascots/:mascot/lease/renew', async (c) => {
  const { epoch } = await read(c, contracts.holdLease)
  return c.json(unwrap(await mascot(c).renew(c.var.me.userId, epoch)))
})
app.post('/v1/mascots/:mascot/lease/release', async (c) => {
  const { epoch } = await read(c, contracts.holdLease)
  return c.json(unwrap(await mascot(c).release(c.var.me.userId, epoch)))
})

export default app
