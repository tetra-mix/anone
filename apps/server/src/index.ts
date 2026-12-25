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

app.post('/v1/accounts', async (c) => {
  const { name, mascotName, code } = await read(c, contracts.createAccount)
  const me: Person = { userId: crypto.randomUUID(), name, mascotId: crypto.randomUUID(), mascotName, look: null }
  const token = makeCode(me.userId)
  const inviterId = homeIdOf(code)
  if (!inviterId && !(c.env.SIGNUP_CODE && (await sameSecret(code, c.env.SIGNUP_CODE)))) throw new Refusal('BAD_CODE')

  const home = homeOf(c.env, me.userId)
  await home.init(me, token)
  if (inviterId) {
    const inviter = await homeOf(c.env, inviterId).welcome(code, me)
    if (!inviter) {
      await home.discard()
      throw new Refusal('BAD_CODE')
    }
    await home.addFriend(inviter)
  }
  await mascotOf(c.env, me.mascotId).init({
    mascotId: me.mascotId,
    mascotName: me.mascotName,
    look: me.look,
    ownerId: me.userId,
    ownerName: me.name,
  })
  return c.json({ token, userId: me.userId, mascotId: me.mascotId } satisfies contracts.Account, 201)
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

app.get('/v1/state', async (c) => c.json(await myHome(c).state()))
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
app.delete('/v1/friends/:id', async (c) => c.json(unwrap(await myHome(c).unfriend(param(c, 'id')))))
app.patch('/v1/memories/:id', async (c) => {
  const { worn } = await read(c, contracts.updateMemory)
  return c.json(unwrap(await myHome(c).setWorn(param(c, 'id'), worn)))
})

app.post('/v1/turns', async (c) => c.json(unwrap(await myHome(c).say(await read(c, contracts.sendTurn))), 202))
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
app.post('/v1/mascots/:mascot/visits', async (c) => {
  const input = await read(c, contracts.requestVisit)
  return c.json(unwrap(await mascot(c).request(c.var.me.userId, input)), 201)
})
app.post('/v1/mascots/:mascot/visits/:visit/actions', async (c) => {
  const { action } = await read(c, contracts.actOnVisit)
  return c.json(unwrap(await mascot(c).act(c.var.me.userId, param(c, 'visit'), action)))
})
app.put('/v1/mascots/:mascot/visits/:visit/pin', async (c) => {
  const { pin } = await read(c, contracts.givePin)
  return c.json(unwrap(await mascot(c).give(c.var.me.userId, param(c, 'visit'), pin)))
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
