import type { Deeds, Lease, Look, Nature, Pin, RequestVisit, Visit, VisitAction } from '@anone/contracts'
import { DurableObject } from 'cloudflare:workers'
import { type Env, homeOf } from './env.ts'
import { type Diary, begin, dayOf, emptyDiary, goOut, grow, hear, newborn } from './growth.ts'
import { type Result, fail, ok } from './result.ts'
import { type Input, LEASE_MS, type Party, RENEW_MS, type Trip, WAIT_MS, nextTick, step, viewFor } from './visit.ts'

const MAX_WAITING = 5
const MAX_REQUESTS_PER_HOUR = 20
const KEEP_CLOSED_MS = 30 * 24 * 3_600_000

interface Self {
  mascotId: string
  mascotName: string
  look: Look | null
  nature: Nature
  ownerId: string
  ownerName: string
}

interface Held {
  epoch: number
  until: number
}

/** One mascot. The only place that decides where it is and who may show it. */
export class Mascot extends DurableObject<Env> {
  private readonly sql = this.ctx.storage.sql
  /** Tests replace it. */
  now = () => Date.now()

  /** false: this ID is someone else's mascot already. */
  init(born: Omit<Self, 'nature'>): boolean {
    const self = this.self()
    if (self) return self.ownerId === born.ownerId
    this.sql.exec(`
      create table if not exists trips (id text primary key, state text not null, created_at integer not null, data text not null);
      create index if not exists open_trips on trips(created_at) where state <> 'closed';
      create table if not exists notices (trip_id text, party text, tries integer not null, due_at integer not null, primary key(trip_id, party));
    `)
    this.ctx.storage.kv.put<Self>('self', { ...born, nature: newborn() })
    return true
  }

  /** Undoes `init` when nothing came of the account. */
  async discard(userId: string) {
    if (this.self()?.ownerId === userId) await this.ctx.storage.deleteAll()
  }

  async request(userId: string, input: RequestVisit): Promise<Result<Visit>> {
    const self = this.self()
    if (!self) return fail('NOT_FOUND')
    const known = this.trip(input.id)
    if (known) return this.partyOf(known, userId) ? this.view(userId, known) : fail('NOT_FOUND')
    const startedBy: Party = userId === self.ownerId ? 'owner' : 'host'
    if (input.hostId === self.ownerId || (startedBy === 'host' && input.hostId !== userId)) return fail('INVALID')

    const host = await homeOf(this.env, input.hostId).describeTo(self.ownerId)
    // Someone who is no friend learns nothing about the mascot.
    if (!host) return fail(startedBy === 'owner' ? 'UNAVAILABLE' : 'NOT_FOUND')
    if (startedBy === 'owner' && host.receive === 'deny') return fail('UNAVAILABLE')

    const now = this.now()
    if (this.trip(input.id)) return this.request(userId, input)
    const waiting = this.open().filter((t) => t.state === 'requested')
    if (waiting.some((t) => t.hostId === input.hostId)) return fail('CONFLICT')
    const { recent } = this.sql
      .exec<{ recent: number }>('select count(*) recent from trips where created_at > ?', now - 3_600_000)
      .one()
    if (waiting.length >= MAX_WAITING || recent >= MAX_REQUESTS_PER_HOUR) return fail('TOO_MANY')

    const trip: Trip = {
      id: input.id,
      mascotId: self.mascotId,
      mascotName: self.mascotName,
      // It may have changed while the host's home answered.
      look: this.self()?.look ?? null,
      nature: this.self()?.nature ?? self.nature,
      ownerId: self.ownerId,
      ownerName: self.ownerName,
      hostId: input.hostId,
      hostName: host.name,
      startedBy,
      state: 'requested',
      ownerOk: startedBy === 'owner',
      hostOk: startedBy === 'host' || host.receive === 'auto',
      minutes: input.minutes,
      // Only the owner can give the mascot something to say.
      note: startedBy === 'owner' ? input.note : null,
      deadline: now + WAIT_MS,
      reason: null,
      pin: null,
      version: 1,
      hostReady: false,
      sourceHidden: false,
      startedAt: null,
    }
    this.sql.exec('insert into trips values (?, ?, ?, ?)', trip.id, trip.state, now, JSON.stringify(trip))
    this.notify(trip)
    await this.setOut()
    await this.deliver()
    return this.view(userId, this.trip(trip.id) ?? trip)
  }

  async act(userId: string, visitId: string, action: VisitAction): Promise<Result<Visit>> {
    return this.change(userId, visitId, (by) => ({ type: action, by }))
  }

  async give(userId: string, visitId: string, pin: Pin): Promise<Result<Visit>> {
    return this.change(userId, visitId, (by) => ({ type: 'give', by, pin }))
  }

  /** Changes the look, also for whoever has the mascot over right now. */
  async dress(userId: string, look: Look): Promise<Result<null>> {
    const self = this.self()
    if (self?.ownerId !== userId) return fail('NOT_FOUND')
    this.ctx.storage.kv.put<Self>('self', { ...self, look })
    for (const trip of this.open()) this.apply(trip, { type: 'change', to: { look } })
    await homeOf(this.env, userId).dressed(look)
    await this.deliver()
    return ok(null)
  }

  /** The host is there, or has room again. */
  async hostIsBack() {
    if (!this.self()) return
    await this.setOut()
    await this.deliver()
  }

  async unfriend(peerId: string) {
    for (const trip of this.open()) if (trip.hostId === peerId) this.apply(trip, { type: 'unfriend' })
    await this.deliver()
  }

  /** What has happened to the mascot where `userId` showed it. It may come late, when the mascot is somewhere else. */
  async lived(userId: string, epoch: number, deeds: Deeds): Promise<Result<null>> {
    if (!this.self()) return fail('NOT_FOUND')
    await this.growUp()
    const diary = hear(this.diary(), dayOf(this.now()), epoch, userId, deeds)
    if (!diary) return fail('NOT_FOUND')
    this.ctx.storage.kv.put('diary', diary)
    return ok(null)
  }

  /** Takes in the days that are over. Everyone who can see the mascot hears what has become of it. */
  private async growUp() {
    const self = this.self()!
    const before = this.diary()
    const { diary, nature } = grow(before, self.nature, dayOf(this.now()))
    this.ctx.storage.kv.put('diary', diary)
    if (nature !== self.nature) {
      this.ctx.storage.kv.put<Self>('self', { ...self, nature })
      this.ctx.storage.kv.put('untold', true)
      for (const trip of this.open()) this.apply(trip, { type: 'change', to: { nature } })
      await this.deliver()
    }
    if (!this.ctx.storage.kv.get('untold')) return
    try {
      await homeOf(this.env, self.ownerId).grown(nature)
      this.ctx.storage.kv.delete('untold')
    } catch {
      // The next lease tries again.
    }
  }

  private diary() {
    return this.ctx.storage.kv.get<Diary>('diary') ?? emptyDiary()
  }

  async claim(userId: string): Promise<Result<Lease>> {
    if (!this.self()) return fail('NOT_FOUND')
    this.tick()
    if (!this.isWith(userId)) return fail('NOT_HERE')
    const epoch = this.held().epoch + 1
    const lease = this.lend({ epoch, until: 0 })
    this.ctx.storage.kv.put('diary', begin(this.diary(), dayOf(this.now()), epoch, userId))
    await this.growUp()
    return lease
  }

  renew(userId: string, epoch: number): Result<Lease> {
    if (!this.self()) return fail('NOT_FOUND')
    this.tick()
    const held = this.held()
    if (!this.isWith(userId) || held.epoch !== epoch || held.until <= this.now()) return fail('LEASE_LOST')
    return this.lend(held)
  }

  /** The app is closing. Others need not wait for the lease to end. */
  async release(userId: string, epoch: number): Promise<Result<null>> {
    if (!this.self() || !this.isWith(userId)) return ok(null)
    if (this.held().epoch === epoch) this.ctx.storage.kv.put<Held>('held', { epoch, until: 0 })
    await this.after()
    return ok(null)
  }

  /** Who the mascot talks to right now, when `userId` may talk to it with this lease. */
  audience(userId: string, epoch: number): { mascotName: string; visitId: string | null } | null {
    const self = this.self()
    if (!self) return null
    this.tick()
    const held = this.held()
    if (!this.isWith(userId) || held.epoch !== epoch || held.until <= this.now()) return null
    return { mascotName: self.mascotName, visitId: this.away()?.id ?? null }
  }

  async alarm() {
    this.tick()
    this.sql.exec("delete from trips where state = 'closed' and created_at < ?", this.now() - KEEP_CLOSED_MS)
    await this.setOut()
    await this.deliver()
  }

  private async change(userId: string, visitId: string, input: (by: Party) => Input): Promise<Result<Visit>> {
    const trip = this.self() && this.trip(visitId)
    const party = trip && this.partyOf(trip, userId)
    if (!trip || !party) return fail('NOT_FOUND')
    const next = this.apply(trip, input(party))
    if (!next) return fail('CONFLICT')
    await this.after()
    return this.view(userId, this.trip(visitId) ?? next)
  }

  private async after() {
    this.tick()
    await this.setOut()
    await this.deliver()
  }

  /** Applies the input and, in the same transaction, notes whom to tell. */
  private apply(trip: Trip, input: Input): Trip | null {
    // The one whose screen it leaves says that it is hidden, so the lease is over.
    const leaves =
      input.type === 'hidden' &&
      ((trip.state === 'preparing' && input.by === 'owner') || (trip.state === 'returning' && input.by === 'host'))
    if (leaves) this.endLease()
    // Leases only matter to the trip that uses the mascot. A waiting one must not look at them.
    const next = step(trip, input, { now: this.now(), leaseUntil: this.held().until })
    if (!next || next === trip) return next
    if (trip.state !== 'active' && next.state === 'active') {
      this.endLease()
      this.ctx.storage.kv.put('diary', goOut(this.diary(), dayOf(this.now())))
    }
    this.sql.exec('update trips set state = ?, data = ? where id = ?', next.state, JSON.stringify(next), next.id)
    this.notify(next)
    return next
  }

  private tick() {
    for (const trip of this.open()) this.apply(trip, { type: 'tick' })
  }

  /** Starts the oldest trip that everyone agreed to, if the mascot is home and the host is there and has room. */
  private async setOut() {
    for (const { id } of this.open()) {
      if (this.away()) return
      const trip = this.trip(id)
      if (!trip || trip.state !== 'requested' || !trip.ownerOk || !trip.hostOk) continue
      const host = homeOf(this.env, trip.hostId)
      const until = this.now() + (trip.minutes + 10) * 60_000
      if (!(await host.holdRoom(trip.id, trip.ownerId, until))) continue
      // Anything may have happened while the host's home answered.
      const current = this.trip(id)
      if (current?.state === 'requested' && !this.away() && this.apply(current, { type: 'begin' })) return
      if (current?.state === 'requested') await host.releaseRoom(trip.id)
    }
  }

  private notify(trip: Trip) {
    for (const party of ['owner', 'host'])
      this.sql.exec('insert or replace into notices values (?, ?, 0, ?)', trip.id, party, this.now())
  }

  /** Tells the homes. What does not arrive is sent again by the alarm, always with the latest state. */
  private async deliver() {
    const due = this.sql
      .exec<{ trip_id: string; party: Party; tries: number }>(
        'select trip_id, party, tries from notices where due_at <= ?',
        this.now(),
      )
      .toArray()
    await Promise.all(
      due.map(async ({ trip_id, party, tries }) => {
        const trip = this.trip(trip_id)
        try {
          if (trip) await homeOf(this.env, party === 'owner' ? trip.ownerId : trip.hostId).visitChanged(viewFor(party, trip))
          if (this.trip(trip_id)?.version === trip?.version)
            this.sql.exec('delete from notices where trip_id = ? and party = ?', trip_id, party)
        } catch {
          const wait = Math.min(5_000 * 2 ** tries, 600_000)
          this.sql.exec(
            'update notices set tries = tries + 1, due_at = ? where trip_id = ? and party = ?',
            this.now() + wait,
            trip_id,
            party,
          )
        }
      }),
    )
    await this.schedule()
  }

  private async schedule() {
    const { until } = this.held()
    const ticks = this.open().map((trip) => nextTick(trip, until))
    const { due } = this.sql.exec<{ due: number | null }>('select min(due_at) due from notices').one()
    const next = Math.min(...[...ticks, due].filter((t) => t !== null))
    if (Number.isFinite(next)) await this.ctx.storage.setAlarm(Math.max(next, this.now()))
    else await this.ctx.storage.deleteAlarm()
  }

  private lend({ epoch }: Held): Result<Lease> {
    const now = this.now()
    const stay = this.away()
    const until = Math.min(now + LEASE_MS, stay?.deadline ?? Infinity)
    this.ctx.storage.kv.put<Held>('held', { epoch, until })
    // At home nothing waits for the lease, so there is no alarm to move.
    if (this.open().length) void this.schedule()
    return ok({ epoch, validForMs: until - now, renewAfterMs: RENEW_MS })
  }

  private endLease() {
    this.ctx.storage.kv.put<Held>('held', { epoch: this.held().epoch + 1, until: 0 })
  }

  private held(): Held {
    return this.ctx.storage.kv.get<Held>('held') ?? { epoch: 0, until: 0 }
  }

  private isWith(userId: string) {
    const away = this.away()
    return away ? away.state === 'active' && away.hostId === userId : this.self()?.ownerId === userId
  }

  /** The trip that has the mascot, if one does. */
  private away() {
    return this.open().find((t) => t.state !== 'requested')
  }

  private open(): Trip[] {
    return this.sql
      .exec<{ data: string }>("select data from trips where state <> 'closed' order by created_at, id")
      .toArray()
      .map((row) => JSON.parse(row.data))
  }

  private trip(id: string): Trip | null {
    const [row] = this.sql.exec<{ data: string }>('select data from trips where id = ?', id).toArray()
    return row ? JSON.parse(row.data) : null
  }

  private partyOf(trip: Trip, userId: string): Party | null {
    return userId === trip.ownerId ? 'owner' : userId === trip.hostId ? 'host' : null
  }

  private view(userId: string, trip: Trip): Result<Visit> {
    return ok(viewFor(userId === trip.ownerId ? 'owner' : 'host', trip))
  }

  private self(): Self | undefined {
    return this.ctx.storage.kv.get<Self>('self')
  }
}
