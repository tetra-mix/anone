import type { Deeds, Fondness, Habit, Lease, Look, Nature, Pin, Visit, VisitAction } from '@anone/contracts'
import { DurableObject } from 'cloudflare:workers'
import { type Outcome, type Ties, areCross, bondOf, closeness, lived, outcomeOf, strangers } from './bond.ts'
import { type Env, homeOf, mascotOf } from './env.ts'
import { type Diary, begin, dayOf, emptyDiary, fondnessOf, goOut, grow, hear, newborn, nothing, startOf } from './growth.ts'
import { MAX_OUTINGS_PER_DAY, SAME_HOME_MS, answerCall, soonMs, stayFor, waitMs } from './outing.ts'
import { type Result, fail, ok } from './result.ts'
import { happened, isLoose, talesOf } from './tale.ts'
import { type Traits, traitsOf } from './traits.ts'
import { type Input, LEASE_MS, PREPARE_MS, type Party, RENEW_MS, type Trip, nextTick, step, viewFor } from './visit.ts'

/** From when nobody could have it over until it tries again. */
const RETRY_MS = 15 * 60_000
const NO_FRIENDS_MS = 6 * 3_600_000
/** It stays for a while with a person who has just come, or has just talked to it. */
const AFTER_HELLO_MS = 20 * 60_000
const AFTER_TALK_MS = 5 * 60_000
/** A lease that begins this long after the last one is by someone who has just come. */
const AWAY_MS = 5 * 60_000
/** From the end of a visit until it is clear what has happened there. The last of it may arrive after the mascot has left. */
const SETTLES_MS = 20_000
const KEEP_CLOSED_MS = 30 * 24 * 3_600_000

interface Self {
  mascotId: string
  mascotName: string
  look: Look | null
  nature: Nature
  fondness: Fondness
  ownerId: string
  ownerName: string
}

interface Plans {
  /** When it wants to go out. */
  wish: number
  /** Since when someone at home has it before their eyes, and when they last said something to it. */
  seen: number
  spoken: number
}

/** Who talks to a person right now, and where. */
export interface Audience {
  mascotName: string
  ownerId: string
  visitId: string | null
  traits: Traits
  habits: Habit[]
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
  dice = () => Math.random()
  traits = () => traitsOf(this.self()!.mascotId, this.self()!.nature)
  private setsOut = false
  private readonly settling = new Set<string>()
  /** For trying it out: how many times faster the days go by. */
  private readonly pace = Number(this.env.PACE ?? 1)

  /** false: this ID is someone else's mascot already. */
  async init(born: Omit<Self, 'nature' | 'fondness'>): Promise<boolean> {
    const self = this.self()
    if (self) return self.ownerId === born.ownerId
    this.sql.exec(`
      create table if not exists trips (id text primary key, state text not null, created_at integer not null, data text not null);
      create index if not exists open_trips on trips(created_at) where state <> 'closed';
      create table if not exists notices (trip_id text, party text, tries integer not null, due_at integer not null, primary key(trip_id, party));
    `)
    const nature = newborn()
    this.ctx.storage.kv.put<Self>('self', { ...born, nature, fondness: 'plain' })
    this.plan({ wish: this.now() + waitMs(traitsOf(born.mascotId, nature), this.dice) / this.pace })
    await this.schedule()
    return true
  }

  /** Undoes `init` when nothing came of the account. */
  async discard(userId: string) {
    if (this.self()?.ownerId === userId) await this.ctx.storage.deleteAll()
  }

  async act(userId: string, visitId: string, action: VisitAction): Promise<Result<Visit>> {
    if (action !== 'call') return this.change(userId, visitId, (by) => ({ type: action, by }))
    const self = this.self()
    const trip = self && this.trip(visitId)
    if (!trip) return fail('NOT_FOUND')
    const stayed = (this.now() - (trip.startedAt ?? this.now())) * this.pace
    const answer = answerCall(this.traits(), stayed, this.dice)
    return this.change(userId, visitId, (by) => ({ type: 'call', by, ...answer, inMs: answer.inMs / this.pace }))
  }

  /** The host gives it something to say at home. */
  async reply(userId: string, visitId: string, note: string): Promise<Result<Visit>> {
    return this.change(userId, visitId, (by) => ({ type: 'reply', by, note }))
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

  /** It has a new friend, and soon wants to see where they live. */
  async befriended() {
    if (!this.self() || this.away()) return
    const { wish } = this.plans()
    this.plan({ wish: Math.min(wish, this.now() + soonMs(this.dice) / this.pace) })
    await this.schedule()
  }

  async unfriend(peerId: string) {
    for (const trip of this.open()) if (trip.hostId === peerId) this.apply(trip, { type: 'unfriend' })
    this.sql.exec("delete from notices where party = 'after' and trip_id in (select id from trips where data ->> 'hostId' = ?)", peerId)
    this.ctx.storage.kv.put('ties', this.ties().filter((ties) => ties.ownerId !== peerId))
    await this.deliver()
  }

  /** What has happened to the mascot where `userId` showed it. It may come late, when the mascot is somewhere else. */
  async lived(userId: string, epoch: number, deeds: Deeds): Promise<Result<null>> {
    if (!this.self()) return fail('NOT_FOUND')
    await this.growUp()
    const diary = hear(this.diary(), dayOf(this.now()), epoch, userId, deeds, userId === this.self()!.ownerId)
    if (!diary) return fail('NOT_FOUND')
    this.ctx.storage.kv.put('diary', diary)
    await this.growUp()
    return ok(null)
  }

  /** Takes in the days that are over. Everyone who can see the mascot hears what has become of it. */
  private async growUp() {
    const self = this.self()!
    const before = this.diary()
    const { diary, nature } = grow(before, self.nature, dayOf(this.now()))
    this.ctx.storage.kv.put('diary', diary)
    const fondness = fondnessOf(diary)
    if (nature !== self.nature || fondness !== self.fondness) {
      this.ctx.storage.kv.put<Self>('self', { ...self, nature, fondness })
      this.ctx.storage.kv.put('untold', true)
    }
    if (nature !== self.nature) {
      for (const trip of this.open()) this.apply(trip, { type: 'change', to: { nature } })
      await this.deliver()
    }
    if (!this.ctx.storage.kv.get('untold')) return
    try {
      await homeOf(this.env, self.ownerId).grown(nature, fondness)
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
    const before = this.held()
    if (!this.away() && before.until + AWAY_MS < this.now()) this.plan({ seen: this.now() })
    const epoch = before.epoch + 1
    const lease = this.lend({ epoch, until: 0 })
    this.ctx.storage.kv.put('diary', begin(this.diary(), dayOf(this.now()), epoch, userId))
    const stay = this.away()
    if (stay) this.save({ ...stay, epochs: [...stay.epochs, epoch] })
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
  audience(userId: string, epoch: number): Audience | null {
    const self = this.self()
    if (!self) return null
    this.tick()
    const held = this.held()
    if (!this.isWith(userId) || held.epoch !== epoch || held.until <= this.now()) return null
    this.plan({ spoken: this.now() })
    const { mascotName, ownerId } = self
    return { mascotName, ownerId, visitId: this.away()?.id ?? null, traits: this.traits(), habits: self.nature.habits }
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
    const next = step(trip, input, { now: this.now(), leaseUntil: this.held().until })
    if (!next || next === trip) return next
    if (trip.state !== 'active' && next.state === 'active') {
      this.endLease()
      this.ctx.storage.kv.put('diary', goOut(this.diary(), dayOf(this.now())))
    }
    if (next.state === 'closed') {
      const self = this.self()!
      const wait = next.startedAt === null ? RETRY_MS : waitMs(this.traits(), this.dice)
      this.plan({ wish: this.now() + wait / this.pace })
    }
    this.save(next)
    this.notify(next)
    if (next.state === 'closed' && next.startedAt !== null && next.reason !== 'unfriended')
      this.sql.exec("insert or replace into notices values (?, 'after', 0, ?)", next.id, this.now() + SETTLES_MS)
    return next
  }

  private save(trip: Trip) {
    this.sql.exec('update trips set state = ?, data = ? where id = ?', trip.state, JSON.stringify(trip), trip.id)
  }

  // ---- What stays of a visit ----

  /** Both mascots learn what became of them, and its owner gets what this one has to tell. */
  private async settle(trip: Trip) {
    if (this.settling.has(trip.id)) throw new Error('someone is at it already')
    this.settling.add(trip.id)
    try {
      await this.conclude(trip)
    } finally {
      this.settling.delete(trip.id)
    }
  }

  private async conclude(trip: Trip) {
    const { stays } = this.diary()
    const deeds = nothing()
    for (const stay of stays)
      if (trip.epochs.includes(stay.epoch))
        for (const kind of Object.keys(deeds) as (keyof Deeds)[]) deeds[kind] += stay.deeds[kind]
    const self = this.self()!
    // It must be the same when it has to be told again.
    const outcome =
      this.ctx.storage.kv.get<Outcome>(`outcome:${trip.id}`) ?? outcomeOf(trip.id, deeds, this.now(), this.dice, this.pace)
    this.ctx.storage.kv.put(`outcome:${trip.id}`, outcome)
    this.tie(trip.hostMascotId, trip.hostId, outcome)
    const wasOut = await mascotOf(this.env, trip.hostMascotId).met(self.mascotId, self.ownerId, outcome, trip.startedAt!, trip.endedAt!)
    const traits = this.traits()
    const tales = talesOf(trip, happened(trip, deeds, wasOut), traits, this.now(), this.dice, this.pace)
    await homeOf(this.env, self.ownerId).hearOf(trip.id, trip.hostId, tales)
    this.ctx.storage.kv.delete(`outcome:${trip.id}`)
  }

  /** The other one was here. Says whether this one was out all the time. */
  met(mascotId: string, ownerId: string, outcome: Outcome, from: number, to: number): boolean {
    this.tie(mascotId, ownerId, outcome)
    return this.sql
      .exec<{ data: string }>('select data from trips')
      .toArray()
      .map((row): Trip => JSON.parse(row.data))
      .some((trip) => trip.startedAt !== null && trip.startedAt <= from && (trip.endedAt ?? Infinity) >= to)
  }

  private ties(): Ties[] {
    return this.ctx.storage.kv.get<Ties[]>('ties') ?? []
  }

  private tiesWith(mascotId: string, ownerId: string): Ties {
    return this.ties().find((ties) => ties.mascotId === mascotId) ?? strangers(mascotId, ownerId)
  }

  private tie(mascotId: string, ownerId: string, outcome: Outcome) {
    const others = this.ties().filter((ties) => ties.mascotId !== mascotId)
    this.ctx.storage.kv.put<Ties[]>('ties', [...others, lived(this.tiesWith(mascotId, ownerId), outcome)])
  }

  private tick() {
    for (const trip of this.open()) this.apply(trip, { type: 'tick' })
  }

  /** Goes to see a friend when it feels like it. Nobody is asked, and nobody hears of it when it stays. */
  private async setOut() {
    const self = this.self()
    if (!self || this.setsOut || this.away() || this.now() < this.plans().wish) return
    const now = this.now()
    const { seen, spoken } = this.plans()
    // Nobody likes to be left as soon as they come, or in the middle of a talk.
    const free = Math.max(
      spoken + AFTER_TALK_MS / this.pace,
      this.held().until > now ? seen + AFTER_HELLO_MS / this.pace : 0,
    )
    if (now < free) return this.plan({ wish: free })
    const traits = this.traits()
    const today = dayOf(now)
    const { days } = this.diary()
    if ((days.find((d) => d.day === today)?.counts.outings ?? 0) >= MAX_OUTINGS_PER_DAY * this.pace)
      return this.plan({ wish: startOf(today + 1) + waitMs(traits, this.dice) / 2 })

    // What goes wrong on the way is tried again like a day on which nobody is there.
    this.plan({ wish: now + RETRY_MS / this.pace })
    this.setsOut = true
    try {
      const friends = await homeOf(this.env, self.ownerId).friendsOfMine()
      if (!friends.length) return this.plan({ wish: now + NO_FRIENDS_MS })
      for (const { userId, mascotId, note } of this.order(friends, traits.openness)) {
        const id = crypto.randomUUID()
        const ties = this.tiesWith(mascotId, userId)
        // It stays longer with someone it likes, but never beyond the hour.
        const stayMs = Math.max(15 * 60_000, stayFor(traits, this.dice) * (0.6 + 0.004 * closeness(self.mascotId, ties))) / this.pace
        const host = homeOf(this.env, userId)
        const until = this.now() + PREPARE_MS + stayMs + 10 * 60_000
        const there = await host.receive(id, self.ownerId, until).catch(() => null)
        if (!there) continue
        const trip: Trip = {
          id,
          mascotId: self.mascotId,
          mascotName: self.mascotName,
          // They may have changed while the homes answered.
          look: this.self()!.look,
          nature: this.self()!.nature,
          ownerId: self.ownerId,
          ownerName: self.ownerName,
          hostId: userId,
          hostName: there.name,
          hostMascotId: mascotId,
          hostMascotName: there.mascotName,
          bond: bondOf(self.mascotId, ties),
          reply: null,
          epochs: [],
          state: 'preparing',
          note,
          deadline: this.now() + PREPARE_MS,
          called: null,
          reason: null,
          pin: null,
          version: 1,
          stayMs,
          hostReady: false,
          sourceHidden: false,
          startedAt: null,
          calledAt: null,
          endedAt: null,
        }
        this.sql.exec('insert into trips values (?, ?, ?, ?)', trip.id, trip.state, this.now(), JSON.stringify(trip))
        this.notify(trip)
        return
      }
    } finally {
      this.setsOut = false
    }
  }

  /** The friends to try, the one it would like to see most first. It does not go to the same place twice in a
   * row, and not where it had a quarrel. Once that is over, it soon wants to make up. */
  private order<T extends { userId: string; mascotId: string }>(friends: T[], openness: number): T[] {
    const now = this.now()
    const recent = this.sql
      .exec<{ data: string }>("select data from trips where state = 'closed' and created_at > ?", now - 24 * 3_600_000)
      .toArray()
      .map((row): Trip => JSON.parse(row.data))
      .filter((trip) => trip.startedAt !== null && (trip.endedAt ?? 0) > now - SAME_HOME_MS / this.pace)
    const open = friends.filter((friend) => !recent.some((trip) => trip.hostId === friend.userId))
    return open
      .map((friend) => ({ friend, ties: this.tiesWith(friend.mascotId, friend.userId) }))
      .filter(({ ties }) => !areCross(ties, now))
      .map(({ friend, ties }) => {
        const draws = closeness(this.self()!.mascotId, ties) + (ties.crossUntil ? 40 : 0)
        return { friend, draws: draws + (40 + 0.6 * openness) * this.dice() }
      })
      .sort((a, b) => b.draws - a.draws)
      .map(({ friend }) => friend)
  }

  private plans(): Plans {
    return this.ctx.storage.kv.get<Plans>('plans') ?? { wish: Infinity, seen: 0, spoken: 0 }
  }

  private plan(change: Partial<Plans>) {
    this.ctx.storage.kv.put<Plans>('plans', { ...this.plans(), ...change })
  }

  private notify(trip: Trip) {
    for (const party of ['owner', 'host'])
      this.sql.exec('insert or replace into notices values (?, ?, 0, ?)', trip.id, party, this.now())
  }

  /** Tells the homes. What does not arrive is sent again by the alarm, always with the latest state. */
  private async deliver() {
    const due = this.sql
      .exec<{ trip_id: string; party: Party | 'after'; tries: number }>(
        'select trip_id, party, tries from notices where due_at <= ?',
        this.now(),
      )
      .toArray()
    await Promise.all(
      due.map(async ({ trip_id, party, tries }) => {
        const trip = this.trip(trip_id)
        try {
          if (party === 'after') {
            if (trip) await this.settle(trip)
          } else if (trip) await homeOf(this.env, party === 'owner' ? trip.ownerId : trip.hostId).visitChanged(viewFor(party, trip, isLoose(this.traits())))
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
    const wish = ticks.length || !this.self() ? null : this.plans().wish
    const next = Math.min(...[...ticks, due, wish].filter((t) => t !== null))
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
    return this.open()[0]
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
    return ok(viewFor(userId === trip.ownerId ? 'owner' : 'host', trip, isLoose(this.traits())))
  }

  private self(): Self | undefined {
    return this.ctx.storage.kv.get<Self>('self')
  }
}
