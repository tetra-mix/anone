import type {
  Event,
  Fondness,
  Friend,
  Invite,
  Look,
  Nature,
  ReceiveMode,
  SendTurn,
  State,
  Tale,
  TaleKind,
  Turn,
  Visit,
} from '@anone/contracts'
import { BRAIN_HEADER, CONVERSATION_MS, PEER_HEADER, PROTOCOL, peerKey, taleKind } from '@anone/contracts'
import { DurableObject } from 'cloudflare:workers'
import { inviteOf } from './door.ts'
import { type Env, doorOf, homeOf, mascotOf } from './env.ts'
import { dayOf, newborn, startOf } from './growth.ts'
import { asksToKeep, conversations } from './hearsay.ts'
import type { Audience } from './mascot.ts'
import type { Dice } from './outing.ts'
import { OpenAiResponder } from './openai.ts'
import { type Hearsay, type Line, type Responder, ScriptedResponder, innocent } from './responder.ts'
import { type Result, fail, ok } from './result.ts'
import { upgrade } from './schema.ts'
import { digest, makeCode } from './secret.ts'
import { isLoose } from './tale.ts'
import { traitsOf } from './traits.ts'

const DAY = 24 * 3_600_000
/** Marks the connections of apps that can link to another PC. */
const LINKS = 'links'
/** An app that is there asks for a sign of life after half a minute of silence. One that fell asleep or lost its network does not
 * close its connection, so after this long without a word it counts as gone. */
const SILENT_MS = 75_000
const INVITE_MS = DAY
const MAX_INVITES_PER_DAY = 10
const MAX_FRIENDS = 50
const KEEP_TURNS_MS = 30 * DAY
/** When it goes on with a departure that was cut off. */
const LEAVES_AGAIN_MS = 30_000
/** From when something could be told until it is no news any more. */
const FORGETS_MS = 5 * DAY
const MOST_TALES = 20
const TURNS_PER_MINUTE = 10
const TURNS_PER_DAY = 200
const CONTEXT_TURNS = 12
const REPLY_MS = 30_000
/** For how long a mascot may let slip what it has heard, and how much of it at once. */
const HEARSAY_MS = 3 * DAY
/** The visits say where it could have heard something. */
const KEEP_CLOSED_MS = HEARSAY_MS
const MOST_HEARSAY = 5
/** How often one with a loose tongue begins with: I have heard nothing. */
const INNOCENT = 0.1

const SHAPES = [
  `create table friends (user_id text primary key, data text not null);
  create table invites (digest text primary key, created_at integer not null, used integer not null default 0);
  create table visits (id text primary key, state text not null, updated_at integer not null, data text not null);
  create table memories (visit_id text primary key, peer_id text not null, at integer not null, data text not null);
  create table turns (
    id text primary key, mascot_id text not null, visit_id text, prompt text not null, answer text not null,
    status text not null, at integer not null, secret integer not null, loose integer not null
  );
  create index recent_turns on turns(at);
  create table farewells (peer_id text primary key, mascot_id text not null, tries integer not null, due_at integer not null);`,
]

export interface Person {
  userId: string
  name: string
  mascotId: string
  mascotName: string
  look: Look | null
}

/** Someone who is not here any more, as far as others still have to be told. */
type Leaver = Pick<Person, 'userId' | 'mascotId'>

interface Told {
  company: string
  since: number
}

interface Room {
  visitId: string
  until: number
}

type TurnRow = {
  id: string
  mascot_id: string
  visit_id: string | null
  prompt: string
  answer: string
  status: Turn['status']
  at: number
  /** 1 when nobody else may hear of it. */
  secret: number
  /** 1 when the mascot had a loose tongue then, and the person could see that. */
  loose: number
}

/** One person: who they are, their friends, their guest and what they said. */
export class Home extends DurableObject<Env> {
  private readonly sql = this.ctx.storage.sql
  /** Tests replace these. */
  responder: Responder = this.env.OPENAI_API_KEY ? new OpenAiResponder(this.env.OPENAI_API_KEY) : new ScriptedResponder()
  dice: Dice = Math.random
  /** Tests replace it. */
  now = () => Date.now()

  /** When the app last asked for something. To forget it does no harm: there are the connections too. */
  private askedAt = 0

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env)
    if (this.me()) upgrade(ctx.storage, SHAPES, 1)
    ctx.setWebSocketAutoResponse(new WebSocketRequestResponsePair('ping', 'pong'))
  }

  /** Whether this home may be moved into with this token, or was already. */
  async vacancy(token: string): Promise<'free' | 'begun' | 'mine' | 'taken'> {
    if (this.leaver()) return 'taken'
    if (!this.me()) return 'free'
    if (this.ctx.storage.kv.get('token') !== (await digest(token))) return 'taken'
    return this.ctx.storage.kv.get('settled') ? 'mine' : 'begun'
  }

  async init(me: Person, token: string) {
    const hash = await digest(token)
    // The same person asks twice at once.
    if (this.me()) return
    upgrade(this.ctx.storage, SHAPES, 0)
    this.ctx.storage.kv.put('me', me)
    this.ctx.storage.kv.put('token', hash)
  }

  /** Everything is in place, so from now on nothing can undo it. */
  settle() {
    this.ctx.storage.kv.put('settled', true)
  }

  /** Undoes `init` when the invite turned out to be used. */
  async discard(): Promise<boolean> {
    if (this.ctx.storage.kv.get('settled')) return false
    await this.ctx.storage.deleteAll()
    return true
  }

  async authenticate(token: string): Promise<{ me: Person; revision: number } | null> {
    const me = this.me()
    if (!me || this.ctx.storage.kv.get('token') !== (await digest(token))) return null
    this.askedAt = this.now()
    return { me, revision: this.revision() }
  }

  /**
   * The person wants to be gone from here. All that says something of them goes at once, and no token opens this home any more.
   * What is left is whom to tell, until they know.
   */
  async leave() {
    const me = this.me()
    if (!me) return
    const { kv } = this.ctx.storage
    this.ctx.storage.transactionSync(() => {
      for (const { userId, mascotId } of this.friends())
        this.sql.exec('insert or replace into farewells values (?, ?, 0, 0)', userId, mascotId)
      this.sql.exec('update farewells set due_at = 0')
      for (const table of ['friends', 'invites', 'visits', 'memories', 'turns']) this.sql.exec(`delete from ${table}`)
      for (const [key] of [...kv.list()]) if (key !== 'schema') kv.delete(key)
      kv.put<Leaver>('leaver', { userId: me.userId, mascotId: me.mascotId })
    })
    for (const socket of this.ctx.getWebSockets()) socket.close(1000)
    await this.ctx.storage.setAlarm(this.now() + LEAVES_AGAIN_MS)
    // There can be many to tell, and the app does not wait that long.
    this.ctx.waitUntil(this.depart())
  }

  /** Tells everyone, and then nothing is left. */
  private async depart() {
    const leaver = this.leaver()
    if (!leaver) return
    try {
      await doorOf(this.env).forgetCodesOf(leaver.userId)
      await this.sayFarewells(leaver)
      if (this.sql.exec('select 1 from farewells').toArray().length) return
      if (await mascotOf(this.env, leaver.mascotId).leave(leaver.userId)) return await this.ctx.storage.deleteAll()
    } catch {
      // The alarm goes on with it.
    }
    await this.ctx.storage.setAlarm(this.now() + LEAVES_AGAIN_MS)
  }

  private leaver() {
    return this.ctx.storage.kv.get<Leaver>('leaver')
  }

  /** Whether the app thinks for the mascot itself. Each time it connects, it says so. */
  private get thinksItself() {
    return this.ctx.storage.kv.get<boolean>('local') ?? false
  }

  /** `knowsLinks`: the app that asks has a brain of its own. Others would not know what to make of a visit that is connecting. */
  state(knowsLinks = false): State {
    const rows = <T>(query: string) =>
      this.sql
        .exec<{ data: string }>(query)
        .toArray()
        .map((row): T => JSON.parse(row.data))
    const me = this.me()!
    const nature = this.ctx.storage.kv.get<Nature>('nature') ?? newborn()
    return {
      protocol: PROTOCOL,
      revision: this.revision(),
      serverTime: this.now(),
      me: {
        ...me,
        nature,
        fondness: this.ctx.storage.kv.get<Fondness>('fondness') ?? 'plain',
        loose: isLoose(traitsOf(me.mascotId, nature)),
        restUntil: this.restUntil(),
        remembers: this.remembers(),
        ...(this.responder.company && { answersBy: this.responder.company }),
      },
      friends: this.friends(),
      visits: rows<Visit>('select data from visits order by updated_at, id').map((visit) =>
        visit.state === 'connecting' && !knowsLinks ? { ...visit, state: 'preparing' } : visit,
      ),
      memories: [],
      tales: this.tales(),
    }
  }

  // ---- Events ----

  override async fetch(request: Request): Promise<Response> {
    const local = request.headers.get(BRAIN_HEADER) === 'local'
    if (local !== this.thinksItself) {
      // The mascot first. If that fails, the app connects again.
      await mascotOf(this.env, this.me()!.mascotId).thinkElsewhere(local)
      this.ctx.storage.kv.put('local', local)
    }
    await this.reachBy(local ? (peerKey.safeParse(request.headers.get(PEER_HEADER)).data ?? null) : null)
    const { 0: client, 1: server } = new WebSocketPair()
    this.ctx.acceptWebSocket(server, local ? [LINKS] : [])
    server.serializeAttachment(this.now())
    server.send(JSON.stringify({ type: 'changed', revision: this.revision() } satisfies Event))
    return new Response(null, { status: 101, webSocket: client })
  }

  /** By which key others reach this person from now on. */
  private async reachBy(key: string | null) {
    const { kv } = this.ctx.storage
    const old = kv.get<string>('peer') ?? null
    if (key === old) return
    kv.put('peer', key)
    try {
      const visits = this.sql.exec<{ data: string }>("select data from visits where state in ('connecting', 'active')").toArray()
      for (const { data } of visits) {
        const visit: Visit = JSON.parse(data)
        if (visit.link) await mascotOf(this.env, visit.mascotId).rekey(this.me()!.userId, visit.id)
      }
    } catch (error) {
      // The app connects again, and then this is still to be done.
      kv.put('peer', old)
      throw error
    }
  }

  /** null: nobody is there whom another PC could reach. */
  peerKey(): string | null {
    return this.ctx.getWebSockets(LINKS).length ? (this.ctx.storage.kv.get<string>('peer') ?? null) : null
  }

  /** Whether this person has the app open, for a friend who wants to know. Nobody else is told. */
  isOnline(friendId: string): boolean {
    if (!this.friend(friendId)) return false
    return this.ctx.getWebSockets().some((socket) => {
      const pinged = this.ctx.getWebSocketAutoResponseTimestamp(socket)?.getTime() ?? 0
      const heardAt = Math.max(pinged, this.askedAt, socket.deserializeAttachment() ?? 0)
      return socket.readyState === WebSocket.OPEN && this.now() - heardAt < SILENT_MS
    })
  }

  /** Those of the friends who have the app open. One whose home does not answer counts as away. */
  async friendsOnline(): Promise<string[]> {
    const me = this.me()!
    const asked = this.friends().map(async ({ userId }) => ((await homeOf(this.env, userId).isOnline(me.userId).catch(() => false)) ? [userId] : []))
    return (await Promise.all(asked)).flat()
  }

  override webSocketMessage() {}

  private send(event: Event) {
    for (const socket of this.ctx.getWebSockets()) {
      try {
        socket.send(JSON.stringify(event))
      } catch {
        // It is closing. The app reads the state again when it is back.
      }
    }
  }

  private changed() {
    const revision = this.revision() + 1
    this.ctx.storage.kv.put('revision', revision)
    this.send({ type: 'changed', revision })
  }

  // ---- Friends ----

  async createInvite(): Promise<Result<Invite>> {
    const now = this.now()
    const code = makeCode()
    const hash = await digest(code)
    this.sql.exec('delete from invites where created_at < ?', now - INVITE_MS)
    const { count } = this.sql.exec<{ count: number }>('select count(*) count from invites').one()
    if (count >= MAX_INVITES_PER_DAY) return fail('TOO_MANY')
    this.sql.exec('insert into invites (digest, created_at) values (?, ?)', hash, now)
    const expiresAt = now + INVITE_MS
    await doorOf(this.env).keepCode(hash, this.me()!.userId, expiresAt)
    return ok({ code, expiresAt })
  }

  /** Whether `welcome` would take the code. */
  async offers(code: string): Promise<boolean> {
    if (!this.me() || this.friendCount() >= MAX_FRIENDS) return false
    const known = this.sql.exec(
      'select 1 from invites where digest = ? and used = 0 and created_at > ?',
      await digest(code),
      this.now() - INVITE_MS,
    )
    return known.toArray().length > 0
  }

  /** Someone brings a code of this home. It works once, and again for the one who is a friend since. */
  async welcome(code: string, guest: Person): Promise<Person | null> {
    const me = this.me()
    const hash = await digest(code)
    if (!me || guest.userId === me.userId) return null
    // The code stays good for when there is room again.
    if (!this.friend(guest.userId) && this.friendCount() >= MAX_FRIENDS) return null
    const used = this.sql.exec(
      'update invites set used = 1 where digest = ? and used = 0 and created_at > ? returning digest',
      hash,
      this.now() - INVITE_MS,
    )
    if (used.toArray().length) return this.addFriend(guest) ? me : null
    const again = this.sql.exec('select 1 from invites where digest = ?', hash).toArray().length > 0
    return again && this.friend(guest.userId) ? me : null
  }

  async redeem(typed: string): Promise<Result<null>> {
    const me = this.me()!
    const invite = await inviteOf(this.env, typed)
    if (!invite || invite.homeId === me.userId) return fail('BAD_CODE')
    const { homeId: peerId, code } = invite
    if (this.friendCount() >= MAX_FRIENDS) return fail('TOO_MANY')
    const peer = await homeOf(this.env, peerId).welcome(code, me)
    if (!peer) return fail('BAD_CODE')
    if (this.me() && this.addFriend(peer)) return ok(null)
    // The last place was taken while the other home answered, or the person has left. Nobody is to have a friend who does not know them.
    await homeOf(this.env, peerId).forget(me.userId)
    return fail('TOO_MANY')
  }

  addFriend(person: Person): boolean {
    // A farewell that has not arrived yet would end the new friendship for one of the two.
    this.sql.exec('delete from farewells where peer_id = ?', person.userId)
    if (!this.friend(person.userId)) {
      if (this.friendCount() >= MAX_FRIENDS) return false
      const { userId, name, mascotId, mascotName, look } = person
      this.saveFriend({ userId, name, mascotId, mascotName, look, receive: 'auto', note: null })
      this.ctx.waitUntil(mascotOf(this.env, this.me()!.mascotId).befriended())
    }
    return true
  }

  setReceive(peerId: string, receive: ReceiveMode): Result<null> {
    const friend = this.friend(peerId)
    if (!friend) return fail('NOT_FOUND')
    this.saveFriend({ ...friend, receive })
    return ok(null)
  }

  /** Gives the own mascot something to say to a friend. It goes there when it likes. */
  setNote(peerId: string, note: string | null): Result<null> {
    const friend = this.friend(peerId)
    if (!friend) return fail('NOT_FOUND')
    this.saveFriend({ ...friend, note })
    return ok(null)
  }

  /** Ends it for both, together with the visits of the two. */
  async unfriend(peerId: string): Promise<Result<null>> {
    const friend = this.friend(peerId)
    if (!friend) return ok(null)
    this.sql.exec('insert or replace into farewells values (?, ?, 0, ?)', peerId, friend.mascotId, this.now())
    this.forget(peerId)
    await this.sayFarewells(this.me()!)
    return ok(null)
  }

  /** The other one ended it. */
  forget(peerId: string) {
    if (!this.friend(peerId)) return
    this.sql.exec('delete from friends where user_id = ?', peerId)
    this.sql.exec('delete from memories where peer_id = ?', peerId)
    this.ctx.storage.kv.put('tales', this.tales().filter((tale) => tale.hostId !== peerId))
    this.changed()
  }

  private async sayFarewells(me: Leaver) {
    const due = this.sql
      .exec<{ peer_id: string; mascot_id: string; tries: number }>('select * from farewells where due_at <= ?', this.now())
      .toArray()
    for (const { peer_id, mascot_id, tries } of due) {
      if (this.friend(peer_id)) continue
      try {
        await homeOf(this.env, peer_id).forget(me.userId)
        await mascotOf(this.env, me.mascotId).unfriend(peer_id)
        await mascotOf(this.env, mascot_id).unfriend(me.userId)
        this.sql.exec('delete from farewells where peer_id = ?', peer_id)
      } catch {
        const wait = Math.min(5_000 * 2 ** tries, 600_000)
        this.sql.exec('update farewells set tries = tries + 1, due_at = ? where peer_id = ?', this.now() + wait, peer_id)
      }
    }
    await this.schedule()
  }

  // ---- Guests ----

  /** Where the own mascot could go, and what it has to tell there. */
  friendsOfMine(): { userId: string; mascotId: string; note: string | null }[] {
    return this.friends().map(({ userId, mascotId, note }) => ({ userId, mascotId, note }))
  }

  /** Keeps the one place for a guest when it can come, and says whose home this is. null says nothing of the reason: the
   * person here may not want anyone to know that they rest. A mascot whose head stays at home needs a PC that can link to it. */
  receive(visitId: string, ownerId: string, until: number, links = false): { name: string; mascotName: string } | null {
    const isThere = links ? !!this.peerKey() : this.ctx.getWebSockets().length > 0
    if (this.friend(ownerId)?.receive !== 'auto' || this.restUntil() || !isThere || this.room())
      return null
    this.ctx.storage.kv.put<Room>('room', { visitId, until })
    const { name, mascotName } = this.me()!
    return { name, mascotName }
  }

  rest(on: boolean) {
    this.ctx.storage.kv.put('rest', on ? dayOf(this.now()) : null)
    this.changed()
  }

  /** Whether mascots recall earlier conversations with this person. What was said stays to be read, until it is cleared. */
  remember(on: boolean) {
    this.ctx.storage.kv.put('remembers', on)
    this.changed()
  }

  private remembers(): boolean {
    return this.ctx.storage.kv.get<boolean>('remembers') ?? true
  }

  /** The sign on the door comes off by itself when the day is over. */
  private restUntil(): number | null {
    const today = dayOf(this.now())
    return this.ctx.storage.kv.get<number | null>('rest') === today ? startOf(today + 1) : null
  }

  releaseRoom(visitId: string) {
    if (this.room()?.visitId === visitId) this.ctx.storage.kv.delete('room')
  }

  /** The mascot's home base tells what became of a visit. It may tell twice, or late. */
  async visitChanged(visit: Visit) {
    const me = this.me()
    if (!me) return
    const [row] = this.sql.exec<{ data: string }>('select data from visits where id = ?', visit.id).toArray()
    if (row && (JSON.parse(row.data) as Visit).version >= visit.version) return
    this.sql.exec(
      'insert or replace into visits values (?, ?, ?, ?)',
      visit.id,
      visit.state,
      this.now(),
      JSON.stringify(visit),
    )
    // One that never got there has told nothing. It takes that along the next time.
    const hasLeft = visit.state !== 'preparing' && visit.state !== 'connecting' && visit.reason !== 'prepare_failed'
    const friend = visit.ownerId === me.userId && hasLeft && this.friend(visit.hostId)
    if (friend && visit.note && friend.note === visit.note) this.saveFriend({ ...friend, note: null })
    if (visit.ownerId !== me.userId) this.friendDressed(visit.ownerId, visit.look)
    if (visit.state === 'closed') {
      this.releaseRoom(visit.id)
      await this.schedule()
    }
    this.changed()
  }

  /** The mascot looks different now. */
  dressed(look: Look) {
    const me = this.me()
    if (!me) return
    this.ctx.storage.kv.put('me', { ...me, look })
    this.changed()
    // Whoever does not hear of it sees it when the mascot comes to visit.
    this.ctx.waitUntil(Promise.allSettled(this.friends().map(({ userId }) => homeOf(this.env, userId).friendDressed(me.userId, look))))
  }

  /** The mascot of a friend looks different now. */
  friendDressed(peerId: string, look: Look | null) {
    const friend = this.friend(peerId)
    if (friend && JSON.stringify(friend.look) !== JSON.stringify(look)) this.saveFriend({ ...friend, look })
  }

  /** The mascot has changed a little. */
  grown(nature: Nature, fondness: Fondness) {
    if (!this.me()) return
    this.ctx.storage.kv.put('nature', nature)
    this.ctx.storage.kv.put('fondness', fondness)
    this.changed()
  }

  /** What the own mascot has brought home to tell. It keeps the rest to itself, and nobody can look it up. */
  hearOf(visitId: string, hostId: string, tales: Tale[]) {
    if (!this.friend(hostId) || !tales.length) return
    const others = this.tales().filter((tale) => tale.visitId !== visitId)
    this.ctx.storage.kv.put('tales', [...others, ...tales.map((tale) => ({ ...tale, hostId }))].slice(-MOST_TALES))
    this.changed()
  }

  /** It has told that. */
  told(visitId: string, kind: TaleKind) {
    const tales = this.tales()
    const rest = tales.filter((tale) => tale.visitId !== visitId || tale.kind !== kind)
    if (rest.length === tales.length) return
    this.ctx.storage.kv.put('tales', rest)
    this.changed()
  }

  /** What was not told in time is forgotten. */
  private tales(): (Tale & { hostId: string })[] {
    const all = this.ctx.storage.kv.get<(Tale & { hostId: string })[]>('tales') ?? []
    return all.filter((tale) => taleKind.options.includes(tale.kind) && this.now() < tale.at + (tale.kind === 'message' ? KEEP_TURNS_MS : FORGETS_MS))
  }

  // ---- Conversation ----

  async say(input: SendTurn): Promise<Result<Turn>> {
    const known = this.turn(input.id)
    if (known) return ok(toTurn(known))
    const me = this.me()!
    const audience = await mascotOf(this.env, input.mascotId).audience(me.userId, input.epoch)
    if (!audience) return fail('LEASE_LOST')
    // Its head is on a PC, and what is said to it goes there.
    if (audience.thinksElsewhere) return fail('UNAVAILABLE')

    const now = this.now()
    const again = this.turn(input.id)
    if (again) return ok(toTurn(again))
    const said = this.saidSince(now - DAY)
    if (said.filter((at) => at > now - 60_000).length >= TURNS_PER_MINUTE || said.length >= TURNS_PER_DAY) return fail('TOO_MANY')
    this.ctx.storage.kv.put('said', [...said, now])

    const row: TurnRow = {
      id: input.id,
      mascot_id: input.mascotId,
      visit_id: audience.visitId,
      prompt: input.text,
      answer: '',
      status: 'pending',
      at: now,
      secret: 0,
      loose: isLoose(audience.traits) ? 1 : 0,
    }
    const before = this.history(row.mascot_id, row.visit_id, CONTEXT_TURNS)
    const current = conversations([...before, row]).at(-1)!
    const { company } = this.responder
    if (company && input.sentTo === company) this.isTold(company, now)
    const responder = !company || input.sentTo === company ? this.responder : new ScriptedResponder()
    const history = (this.remembers() ? before : current.slice(0, -1))
      .filter((t) => t.status === 'done' && t.at >= this.mayLeaveSince())
      .map(({ prompt, answer }) => ({ prompt, answer }))
    this.sql.exec('insert into turns values (?, ?, ?, ?, ?, ?, ?, ?, ?)', ...Object.values(row))
    row.secret = this.keepSecret(row, asksToKeep(row.prompt)) ? 1 : 0
    await this.schedule()
    this.ctx.waitUntil(this.reply(row, audience, history, input.epoch, responder))
    return ok(toTurn(row))
  }

  /** The person knows from now on that what they say goes to this company. What they said before that never does. */
  private isTold(company: string, now: number) {
    if (this.ctx.storage.kv.get<Told>('told')?.company !== company) this.ctx.storage.kv.put<Told>('told', { company, since: now })
  }

  /** From when on what was said here may be given to whoever makes the answers. */
  private mayLeaveSince(): number {
    const { company } = this.responder
    if (!company) return 0
    const told = this.ctx.storage.kv.get<Told>('told')
    return told?.company === company ? told.since : Infinity
  }

  /** When something was said. It is kept apart from the turns, because to clear them must not begin the count anew. */
  private saidSince(since: number): number[] {
    const said =
      this.ctx.storage.kv.get<number[]>('said') ??
      // From before there was such a list.
      this.sql.exec<{ at: number }>('select at from turns order by at').toArray().map(({ at }) => at)
    return said.filter((at) => at > since)
  }

  turns(mascotId: string): Turn[] {
    this.failStuckTurns()
    const visit = this.sql
      .exec<{ id: string }>(
        "select id from visits where state = 'active' and json_extract(data, '$.mascotId') = ? and json_extract(data, '$.hostId') = ?",
        mascotId,
        this.me()!.userId,
      )
      .toArray()[0]
    if (!visit && mascotId !== this.me()!.mascotId) return []
    return this.history(mascotId, visit?.id ?? null, 50).map(toTurn)
  }

  clearTurns(mascotId: string) {
    this.sql.exec('delete from turns where mascot_id = ?', mascotId)
  }

  /** The person wants nobody else to hear of what they said here, now or earlier. */
  setSecret(turnId: string): Result<null> {
    const turn = this.turn(turnId)
    if (!turn) return fail('NOT_FOUND')
    this.keepSecret(turn, true)
    // The one that is still being answered was left out there.
    if (turn.status === 'pending') this.send({ type: 'turn', turn: toTurn({ ...turn, secret: 1 }) })
    return ok(null)
  }

  /** Locks the whole conversation that has this turn in it, if that is wanted or some of it is locked already. */
  private keepSecret(turn: TurnRow, isWanted: boolean): boolean {
    const all = this.sql
      .exec<TurnRow>('select * from turns where mascot_id = ? and visit_id is ? order by at, rowid', turn.mascot_id, turn.visit_id)
      .toArray()
    const conversation = conversations(all).find((turns) => turns.some(({ id }) => id === turn.id)) ?? []
    if (!isWanted && !conversation.some((t) => t.secret)) return false
    for (const open of conversation.filter((t) => !t.secret)) {
      this.sql.exec('update turns set secret = 1 where id = ?', open.id)
      if (open.id !== turn.id || open.status !== 'pending') this.send({ type: 'turn', turn: toTurn({ ...open, secret: 1 }) })
    }
    return true
  }

  /**
   * What this person has said to a mascot with a loose tongue and `listenerId` may hear from it: only a friend, only for some days, and nothing of a
   * conversation that is to be kept secret or that still goes on. It is looked up each time and copied nowhere, so whatever
   * the person takes back is gone at once.
   */
  hearsay(listenerId: string, mascotId: string): Hearsay[] {
    const now = this.now()
    if (!this.friend(listenerId) || !this.remembers()) return []
    const isOwn = mascotId === this.me()!.mascotId
    const turns = this.sql
      .exec<TurnRow>(
        `select * from turns where mascot_id = ? and visit_id is ${isOwn ? '' : 'not'} null and at > ? order by at, rowid`,
        mascotId,
        now - HEARSAY_MS - DAY,
      )
      .toArray()
    return conversations(turns)
      .filter((turns) => !turns.some((turn) => turn.secret) && turns.at(-1)!.at <= now - CONVERSATION_MS)
      .flat()
      .filter((turn) => turn.loose && turn.at > now - HEARSAY_MS && turn.at >= this.mayLeaveSince())
      .slice(-MOST_HEARSAY)
      .map(({ prompt }) => ({ by: this.me()!.name, text: prompt }))
  }

  /** What the mascot has heard elsewhere and may let slip here. One that keeps things to itself is not even given it. */
  private async heardElsewhere(row: TurnRow, { ownerId, traits }: Audience, responder: Responder): Promise<Hearsay[]> {
    if (!responder.letsSlip || !isLoose(traits)) return []
    const others = row.visit_id
      ? [ownerId]
      : this.sql
          .exec<{ id: string }>(
            "select distinct json_extract(data, '$.hostId') id from visits where state = 'closed' and json_extract(data, '$.ownerId') = ?",
            ownerId,
          )
          .toArray()
          .map(({ id }) => id)
    const friends = others.filter((id) => this.friend(id))
    const heard = await Promise.all(friends.map((id) => homeOf(this.env, id).hearsay(this.me()!.userId, row.mascot_id)))
    return heard.flat().slice(-MOST_HEARSAY)
  }

  private async reply(row: TurnRow, audience: Audience, history: Line[], epoch: number, answers: Responder) {
    const signal = AbortSignal.timeout(REPLY_MS)
    const { mascotName, traits, habits, into } = audience
    // It says that now and then, whether there is something or not. So nobody learns anything from it.
    const plays = isLoose(traits) && !history.length && this.dice() < INNOCENT
    const responder = plays ? innocent : answers
    const hearsay = plays ? [] : await this.heardElsewhere(row, audience, answers).catch(() => [])
    const common = { mascotName, character: { traits, habits, into }, hearsay, prompt: row.prompt }
    const conversation = row.visit_id
      ? { ...common, place: 'visit' as const, hostTurns: history }
      : { ...common, place: 'home' as const, turns: history }
    let answer = ''
    let status: Turn['status'] = 'failed'
    try {
      for await (const piece of responder.reply(conversation, signal)) {
        answer += piece
        // On a visit the answer is held back until it is clear that the mascot is still here.
        // It may have been cleared or made a secret since.
        const known = !row.visit_id && this.turn(row.id)
        if (known) this.send({ type: 'turn', turn: toTurn({ ...known, answer }) })
      }
      const still = await mascotOf(this.env, row.mascot_id).audience(this.me()!.userId, epoch)
      if (!signal.aborted && answer && (!row.visit_id || still?.visitId === row.visit_id)) status = 'done'
    } catch (error) {
      // The answer stays failed. The person can ask again. The log gets nothing of what was said.
      const { name, status, code } = error as { name?: string; status?: number; code?: string }
      console.error('no answer', { name, status, code })
    }
    // Cleared in the meantime: there is nothing to answer any more.
    const [final] = this.sql
      .exec<TurnRow>('update turns set answer = ?, status = ? where id = ? returning *', status === 'done' ? answer : '', status, row.id)
      .toArray()
    if (final) this.send({ type: 'turn', turn: toTurn(final) })
  }

  private history(mascotId: string, visitId: string | null, limit: number): TurnRow[] {
    return this.sql
      .exec<TurnRow>(
        'select * from turns where mascot_id = ? and visit_id is ? order by at desc, rowid desc limit ?',
        mascotId,
        visitId,
        limit,
      )
      .toArray()
      .reverse()
  }

  private failStuckTurns() {
    this.sql.exec("update turns set status = 'failed' where status = 'pending' and at < ?", this.now() - REPLY_MS - 5_000)
  }

  private turn(id: string): TurnRow | undefined {
    return this.sql.exec<TurnRow>('select * from turns where id = ?', id).toArray()[0]
  }

  // ---- Housekeeping ----

  override async alarm() {
    if (this.leaver()) return this.depart()
    const me = this.me()
    // It was discarded.
    if (!me) return
    const now = this.now()
    this.sql.exec("delete from visits where state = 'closed' and updated_at <= ?", now - KEEP_CLOSED_MS)
    this.sql.exec('delete from turns where at <= ?', now - KEEP_TURNS_MS)
    await this.sayFarewells(me)
  }

  private async schedule() {
    const { next } = this.sql
      .exec<{ next: number | null }>(
        `select min(at) next from (
          select min(due_at) at from farewells
          union all select min(updated_at) + ${KEEP_CLOSED_MS} from visits where state = 'closed'
          union all select min(at) + ${KEEP_TURNS_MS} from turns
        )`,
      )
      .one()
    if (next) await this.ctx.storage.setAlarm(Math.max(next, this.now()))
  }

  private room(): Room | null {
    const room = this.ctx.storage.kv.get<Room>('room')
    return room && room.until > this.now() ? room : null
  }

  private friend(userId: string): Friend | null {
    if (!this.me()) return null
    const [row] = this.sql.exec<{ data: string }>('select data from friends where user_id = ?', userId).toArray()
    return row ? JSON.parse(row.data) : null
  }

  private friends(): Friend[] {
    return this.sql
      .exec<{ data: string }>('select data from friends order by user_id')
      .toArray()
      .map((row) => JSON.parse(row.data))
  }

  private saveFriend(friend: Friend) {
    this.sql.exec('insert or replace into friends values (?, ?)', friend.userId, JSON.stringify(friend))
    this.changed()
  }

  private friendCount() {
    return this.sql.exec<{ count: number }>('select count(*) count from friends').one().count
  }

  private me() {
    return this.ctx.storage.kv.get<Person>('me')
  }

  private revision() {
    return this.ctx.storage.kv.get<number>('revision') ?? 1
  }
}

const toTurn = ({ id, mascot_id, prompt, answer, status, at, secret }: TurnRow): Turn => ({
  id,
  mascotId: mascot_id,
  prompt,
  answer,
  status,
  secret: secret === 1,
  at,
})
