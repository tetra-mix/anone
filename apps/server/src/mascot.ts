import type { Deeds, Errand, ErrandDone, Fondness, Habit, Lease, LinkAction, Look, Mood, Nature, Pastime, Signal, Visit, VisitAction, Ways } from '@anone/contracts'
import { DurableObject } from 'cloudflare:workers'
import { type Outcome, type Ties, areCross, bondOf, closeness, lived, outcomeOf, strangers } from './bond.ts'
import { type Env, homeOf, mascotOf } from './env.ts'
import { type Diary, type Tally, begin, dayOf, emptyDiary, fondnessOf, goOut, grow, hear, newborn, nothing, startOf, sum } from './growth.ts'
import { iceOf, relaysOf } from './ice.ts'
import { type Felt, moodAfter } from './mood.ts'
import { MAX_OUTINGS_PER_DAY, SAME_HOME_MS, answerCall, soonMs, stayFor, waitMs } from './outing.ts'
import { type Done, type Likings, afterDay, afterVisit, into, unattached } from './pastimes.ts'
import { type Result, fail, ok } from './result.ts'
import { upgrade } from './schema.ts'
import { happened, isLoose, talesOf } from './tale.ts'
import { type Happening, type Idea, RuleThinker, type ThinkInput, type Thinker, GOAL_KINDS, check } from './thinker.ts'
import { type Goal, type Peer, SHAPE as THOUGHTS, Thoughts, daytimeOf } from './thoughts.ts'
import { type Traits, traitsOf } from './traits.ts'
import { CONNECT_MS, type Input, LEASE_MS, PREPARE_MS, type Party, RENEW_MS, type Trip, isLinked, isOnItsWay, nextTick, step, viewFor } from './visit.ts'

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
/** From one try to get to a friend until the next, when nothing came of the first. */
const TRY_AGAIN_MS = 60_000
/** How often one side may send the same connection. What is lost is sent again. */
const MOST_SIGNALS = 20
/** A relay can be used for this much longer than the visit should last. */
const RELAY_SPARE_MS = 10 * 60_000

/** It thinks this long after someone has begun to show it, and then again after the last time. */
const THINKS_FIRST_MS = 5 * 60_000
const THINKS_AGAIN_MS = 20 * 60_000
/** How long a thought may take, and when it is clear that nothing comes of it any more. */
const THOUGHT_MS = 8_000
const LOST_MS = 15_000
/** From when someone did not want to until it would like to do the same with them again. */
const REFUSED_MS = 60 * 60_000
/** The same with the same one is for another day. */
const ENOUGH_MS = 12 * 3_600_000

const SHAPES = [
  `create table if not exists trips (id text primary key, state text not null, created_at integer not null, data text not null);
   create index if not exists open_trips on trips(created_at) where state <> 'closed';
   create table if not exists notices (trip_id text, party text, tries integer not null, due_at integer not null, primary key(trip_id, party));`,
  THOUGHTS,
]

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

interface Thinking {
  /** When it thinks the next time. Infinity: when someone shows it again. */
  next: number
  ended: number
  /** The one thought that is under way, and until when. */
  running: { id: string; until: number } | null
  /** The last time it only wanted to think again. That does not go on and on. */
  again: boolean
}

/** Who talks to a person right now, and where. */
export interface Audience {
  mascotName: string
  ownerId: string
  visitId: string | null
  traits: Traits
  habits: Habit[]
  into: Pastime[]
  /** On the PC of its owner, so the server has nothing to say for it. */
  thinksElsewhere: boolean
}

/** The same one, when nothing of it has changed. */
const withLikings = (nature: Nature, likings: Likings): Nature => {
  const now = into(likings)
  return now.join() === (nature.into ?? []).join() ? nature : { ...nature, into: now }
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
  thinker: Thinker = new RuleThinker(() => this.dice())
  /** The latest thought, for tests to wait for. */
  thought: Promise<void> = Promise.resolve()
  private readonly thoughts = new Thoughts(this.sql)
  private setsOut = false
  /** Who has stopped being a friend while it looked for someone to visit. */
  private readonly parted = new Set<string>()
  private readonly settling = new Set<string>()
  /** For the latest connection, by who has sent them. */
  private signals = { nonce: '', owner: 0, host: 0 }
  /** For the latest connection, too. Whoever asks again gets the same. */
  private handed: { nonce: string; to: Partial<Record<Party, ReturnType<typeof iceOf>>> } = { nonce: '', to: {} }
  /** For trying it out: how many times faster the days go by. */
  private readonly pace = Number(this.env.PACE) || 1

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env)
    if (this.self()) upgrade(ctx.storage, SHAPES, 1)
  }

  /** false: this ID is someone else's mascot already. */
  async init(born: Omit<Self, 'nature' | 'fondness'>): Promise<boolean> {
    const self = this.self()
    if (self) return self.ownerId === born.ownerId
    upgrade(this.ctx.storage, SHAPES, 0)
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

  /** Its person is gone from here, and so is it, as soon as whoever has it over knows. false: that is not so yet. */
  async leave(userId: string): Promise<boolean> {
    if (this.self()?.ownerId !== userId) return true
    this.ctx.storage.kv.put('leaving', true)
    return this.depart()
  }

  private async depart(): Promise<boolean> {
    for (const trip of this.open()) this.apply(trip, { type: 'unfriend' })
    // Nobody is left who would take it home.
    this.endLease()
    this.tick()
    this.sql.exec("delete from notices where party <> 'host'")
    await this.deliver()
    if (this.sql.exec('select 1 from notices').toArray().length) return false
    await this.ctx.storage.deleteAll()
    return true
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

  /** What one of the two PCs says of the link between them. */
  async link(userId: string, visitId: string, type: LinkAction, nonce: string): Promise<Result<Visit>> {
    const next = crypto.randomUUID()
    return this.change(userId, visitId, (by) => ({ type, by, nonce, next }))
  }

  /** One of the two has another key from now on. Whoever still has the old one is cut off, and the two connect anew. */
  async rekey(userId: string, visitId: string) {
    const nonce = this.self() && this.trip(visitId)?.line?.nonce
    if (nonce) await this.link(userId, visitId, 'lost', nonce)
  }

  /** What helps one of the two PCs with one connection. It is not written down. */
  async ways(userId: string, visitId: string, nonce: string): Promise<Result<Ways>> {
    if (!this.self()) return fail('NOT_FOUND')
    this.tick()
    const trip = this.trip(visitId)
    const party = trip && this.partyOf(trip, userId)
    if (!trip || !party) return fail('NOT_FOUND')
    if (!isOnItsWay(trip) || trip.line?.nonce !== nonce) return fail('CONFLICT')
    if (trip.line.way === 'iroh') {
      const peer = await homeOf(this.env, party === 'owner' ? trip.hostId : trip.ownerId).peerKey()
      if (!peer) return fail('UNAVAILABLE')
      const token = this.env.IROH_RELAY_TOKEN
      return ok({ ice: [], iroh: { peer, relays: relaysOf(this.env), ...(token && { token }) } })
    }
    if (this.handed.nonce !== nonce) this.handed = { nonce, to: {} }
    const { to } = this.handed
    const left = trip.deadline - this.now() + (trip.state === 'connecting' ? CONNECT_MS + trip.stayMs : 0)
    const { ice, isWhole } = await (to[party] ??= iceOf(this.env, left + RELAY_SPARE_MS))
    if (!isWhole) delete to[party]
    return ok({ ice })
  }

  /** Hands on what one of the two PCs needs to find the other, and keeps nothing of it. */
  async signal(userId: string, visitId: string, signal: Signal): Promise<Result<null>> {
    if (!this.self()) return fail('NOT_FOUND')
    this.tick()
    const trip = this.trip(visitId)
    const party = trip && this.partyOf(trip, userId)
    if (!trip || !party) return fail('NOT_FOUND')
    const isOpen = trip.state === 'connecting' || trip.state === 'active'
    if (!isOpen || trip.line?.nonce !== signal.nonce) return fail('CONFLICT')
    if (trip.line.way) return fail('INVALID')
    if ((signal.kind === 'offer') !== (party === 'owner')) return fail('INVALID')
    if (this.signals.nonce !== signal.nonce) this.signals = { nonce: signal.nonce, owner: 0, host: 0 }
    if (++this.signals[party] > MOST_SIGNALS) return fail('TOO_MANY')
    const isHeard = await homeOf(this.env, party === 'owner' ? trip.hostId : trip.ownerId).signal(visitId, signal)
    return isHeard ? ok(null) : fail('UNAVAILABLE')
  }

  /** From now on its head is on the PC of its owner, or here again. */
  async thinkElsewhere(isSo: boolean) {
    if (!this.self() || this.isElsewhere === isSo) return
    this.ctx.storage.kv.put('elsewhere', isSo)
    // Nobody is left who could speak for it there.
    if (!isSo) for (const trip of this.open()) if (trip.line) this.apply(trip, { type: 'leave', by: 'owner' })
    if (!isSo) this.plan({ wish: this.now() + waitMs(this.traits(), this.dice) / this.pace })
    await this.deliver()
  }

  /** Its head wants to go and see a friend. Of why that cannot be, it learns no more than what it may know. */
  async goToSee(userId: string, hostId: string): Promise<Result<Visit>> {
    const self = this.self()
    if (self?.ownerId !== userId) return fail('NOT_FOUND')
    this.tick()
    // The answer may have been lost, and it asks again.
    const away = this.away()
    if (away) return away.line && away.hostId === hostId ? this.view(userId, away) : fail('CONFLICT')
    if (!this.isElsewhere || this.setsOut) return fail('CONFLICT')
    if (this.outingsLeft() <= 0 || this.hasJustTried()) return fail('TOO_MANY')
    this.setsOut = true
    this.parted.clear()
    try {
      const friend = (await homeOf(this.env, userId).friendsOfMine()).find((one) => one.userId === hostId)
      if (!friend) return fail('NOT_FOUND')
      if (areCross(this.tiesWith(friend.mascotId, hostId), this.now())) return fail('UNAVAILABLE')
      const trip = await this.embark(friend, true)
      if (!trip) return fail('UNAVAILABLE')
      await this.deliver()
      return this.view(userId, this.trip(trip.id) ?? trip)
    } finally {
      this.setsOut = false
    }
  }

  /** The host gives it something to say at home. */
  async reply(userId: string, visitId: string, note: string): Promise<Result<Visit>> {
    return this.change(userId, visitId, (by) => ({ type: 'reply', by, note }))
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
    if (!this.self()) return
    if (this.setsOut) this.parted.add(peerId)
    for (const trip of this.open()) if (trip.hostId === peerId) this.apply(trip, { type: 'unfriend' })
    this.sql.exec("delete from notices where party = 'after' and trip_id in (select id from trips where data ->> 'hostId' = ?)", peerId)
    this.ctx.storage.kv.put('ties', this.ties().filter((ties) => ties.ownerId !== peerId))
    this.thoughts.forget(peerId)
    await this.deliver()
  }

  /** What has happened to the mascot where `userId` showed it. It may come late, when the mascot is somewhere else. */
  async lived(userId: string, { epoch, deeds, mood, errand }: { epoch: number; deeds: Deeds; mood?: Mood; errand?: ErrandDone }): Promise<Result<null>> {
    if (!this.self()) return fail('NOT_FOUND')
    await this.growUp()
    const diary = hear(this.diary(), dayOf(this.now()), epoch, userId, deeds, userId === this.self()!.ownerId)
    if (!diary) return fail('NOT_FOUND')
    this.ctx.storage.kv.put('diary', diary)
    if (mood && epoch >= (this.felt()?.epoch ?? 0)) this.ctx.storage.kv.put<Felt>('mood', { mood, epoch, at: this.now() })
    if (errand) this.finish(errand)
    await this.growUp()
    return ok(null)
  }

  /** Takes in the days that are over. Everyone who can see the mascot hears what has become of it. */
  private async growUp() {
    const self = this.self()!
    const before = this.diary()
    const today = dayOf(this.now())
    const { diary, nature } = grow(before, self.nature, today)
    const over = before.days.filter(({ day, done }) => !done && day < today)
    const { openness } = this.traits()
    const likings = over.reduce((all, { pastimes }) => afterDay(all, pastimes ?? {}, openness, this.dice), this.likings())
    this.ctx.storage.kv.put('diary', diary)
    if (over.length) this.ctx.storage.kv.put('likings', likings)
    await this.become(withLikings(nature, likings), fondnessOf(diary))
  }

  private async become(nature: Nature, fondness: Fondness) {
    const self = this.self()!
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

  private likings() {
    return this.ctx.storage.kv.get<Likings>('likings') ?? unattached()
  }

  /** Something that the other one is taken with may be catching. */
  private async catchOn(visitId: string, others: Pastime[], together: Done) {
    const likings = afterVisit(this.likings(), visitId, others, together, this.dice)
    this.ctx.storage.kv.put('likings', likings)
    const { nature, fondness } = this.self()!
    await this.become(withLikings(nature, likings), fondness)
  }

  private diary() {
    return this.ctx.storage.kv.get<Diary>('diary') ?? emptyDiary()
  }

  async claim(userId: string): Promise<Result<Lease>> {
    if (!this.self()) return fail('NOT_FOUND')
    this.tick()
    if (!this.isWith(userId)) return fail('NOT_HERE')
    const before = this.held()
    const hasJustCome = before.until + AWAY_MS < this.now()
    if (!this.away() && hasJustCome) this.plan({ seen: this.now() })
    if (hasJustCome || this.thinking().next === Infinity) this.thinksSoon()
    const epoch = before.epoch + 1
    const lease = this.lend({ epoch, until: 0 })
    if (lease.ok) lease.value.mood = moodAfter(this.felt(), this.now(), this.pace)
    this.ctx.storage.kv.put('diary', begin(this.diary(), dayOf(this.now()), epoch, userId))
    const stay = this.stay()
    if (stay) this.save({ ...stay, epochs: [...stay.epochs, epoch] })
    await this.growUp()
    await this.schedule()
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
    const { habits, into = [] } = self.nature
    const stay = this.stay()
    const thinksElsewhere = stay ? !!stay.line : this.isElsewhere
    return { mascotName, ownerId, visitId: stay?.id ?? null, traits: this.traits(), habits, into, thinksElsewhere }
  }

  async alarm() {
    // It was discarded.
    if (!this.self()) return
    if (this.ctx.storage.kv.get('leaving')) return void (await this.depart())
    this.tick()
    this.sql.exec("delete from trips where state = 'closed' and created_at <= ?", this.now() - KEEP_CLOSED_MS)
    this.thoughts.tidy(this.now(), dayOf(this.now()))
    await this.setOut()
    await this.deliver()
    // Nothing else waits for it, not even the next alarm.
    this.thought = this.think()
    this.ctx.waitUntil(this.thought)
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
      ((trip.state === 'preparing' && input.by === 'owner') ||
        (trip.state === 'connecting' && input.by === 'owner' && isLinked(trip)) ||
        (trip.state === 'returning' && input.by === 'host'))
    if (leaves) this.endLease()
    const next = step(trip, input, { now: this.now(), leaseUntil: this.held().until })
    if (!next || next === trip) return next
    if (trip.state !== 'active' && next.state === 'active') {
      this.endLease()
      this.ctx.storage.kv.put('diary', goOut(this.diary(), dayOf(this.now())))
      if (next.goalId) this.thoughts.end(next.goalId, 'done', this.now())
    }
    if (next.state === 'closed') {
      const wait = next.startedAt === null ? RETRY_MS : waitMs(this.traits(), this.dice)
      const again = this.now() + wait / this.pace
      const goal = next.goalId ? this.thoughts.goal(next.goalId) : undefined
      // Nothing came of what it had in mind. When it feels like going out anyway has nothing to do with that.
      this.plan({ wish: goal?.state === 'executing' ? Math.max(this.plans().wish, again) : again })
      if (goal?.state === 'executing') this.thoughts.save({ ...goal, state: 'planned', notBefore: again })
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
    let together: Done = {}
    for (const stay of stays) {
      if (!trip.epochs.includes(stay.epoch)) continue
      for (const kind of Object.keys(deeds) as (keyof Tally)[]) deeds[kind] += stay.deeds[kind]
      together = sum(together, stay.deeds.pastimes)
    }
    const self = this.self()!
    // It must be the same when it has to be told again.
    const outcome =
      this.ctx.storage.kv.get<Outcome>(`outcome:${trip.id}`) ?? outcomeOf(trip.id, deeds, this.now(), this.dice, this.pace)
    this.ctx.storage.kv.put(`outcome:${trip.id}`, outcome)
    const had = [
      deeds.plays > 0 && ('played' as const),
      deeds.chats > 0 && ('chatted' as const),
      deeds.quarrels > 0 && ('quarrelled' as const),
      trip.bond === 'made_up' && outcome.met && !deeds.quarrels && ('made_up' as const),
    ].filter((what) => what !== false)
    this.tie(trip.hostMascotId, trip.hostId, outcome)
    const from = { mascotId: self.mascotId, ownerId: self.ownerId }
    // Before either of them has caught anything.
    const mine = into(this.likings())
    const { wasOut, theirs } = await mascotOf(this.env, trip.hostMascotId).met(from, outcome, had, trip.startedAt!, trip.endedAt!, mine, together)
    if (outcome.met && !deeds.quarrels) await this.catchOn(trip.id, theirs, together)
    if (!this.isElsewhere && this.ties().some((ties) => ties.mascotId === trip.hostMascotId)) {
      const alone = [deeds.strokes > 0 && ('petted' as const), wasOut && ('host_out' as const)]
      this.thoughts.remember({
        id: trip.id,
        kind: 'visit',
        day: dayOf(trip.startedAt!),
        peer: { mascotId: trip.hostMascotId, ownerId: trip.hostId },
        had: [...had, ...alone.filter((what) => !!what)],
      })
      if (this.held().until > this.now()) this.thinking({ next: this.now() })
    }
    const traits = this.traits()
    // Its head knows itself what has happened. Only what the person there has given it to say went by the server.
    const tales = talesOf(trip, happened(trip, deeds, wasOut), traits, this.now(), this.dice, this.pace).filter(
      ({ kind }) => !trip.line || kind === 'message',
    )
    await homeOf(this.env, self.ownerId).hearOf(trip.id, trip.hostId, tales)
    this.ctx.storage.kv.delete(`outcome:${trip.id}`)
  }

  /** The other one was here. Says whether this one was out all the time, and what it is taken with. */
  async met(
    guest: Peer,
    outcome: Outcome,
    had: Happening[],
    from: number,
    to: number,
    others: Pastime[],
    together: Done,
  ): Promise<{ wasOut: boolean; theirs: Pastime[] }> {
    this.tie(guest.mascotId, guest.ownerId, outcome)
    const wasOut = this.sql
      .exec<{ data: string }>('select data from trips')
      .toArray()
      .map((row): Trip => JSON.parse(row.data))
      .some((trip) => trip.startedAt !== null && trip.startedAt <= from && (trip.endedAt ?? Infinity) >= to)
    if (!wasOut && !this.isElsewhere) this.thoughts.remember({ id: outcome.visitId, kind: 'hosted', day: dayOf(from), peer: guest, had })
    const theirs = into(this.likings())
    if (!wasOut && outcome.met && !had.includes('quarrelled')) await this.catchOn(outcome.visitId, others, together)
    return { wasOut, theirs }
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
    if (!self || this.isElsewhere || this.setsOut || this.away()) return
    const now = this.now()
    const longs = now >= this.plans().wish
    // Someone that it has in mind to see. That changes where it goes, and when, but nothing of what follows.
    const goal = this.thinks ? this.thoughts.due(now).find(({ kind }) => kind === 'visit') : undefined
    if (!longs && !goal) return
    const later = (wish: number) => {
      if (longs) this.plan({ wish })
      const latest = goal && this.thoughts.goal(goal.id)
      if (latest?.state === 'planned') this.thoughts.save({ ...latest, notBefore: wish })
    }
    const { seen, spoken } = this.plans()
    // Nobody likes to be left as soon as they come, or in the middle of a talk.
    const free = Math.max(
      spoken + AFTER_TALK_MS / this.pace,
      this.held().until > now ? seen + AFTER_HELLO_MS / this.pace : 0,
    )
    if (now < free) return later(free)
    const traits = this.traits()
    const today = dayOf(now)
    const left = this.outingsLeft()
    if (left <= 0)
      return later(startOf(today + 1) + waitMs(traits, this.dice) / 2)

    // It does not go to see that one by chance when it has a day and a time for it in mind, and saves its last outing for that.
    const plans = this.thinks ? this.thoughts.goals().filter(({ kind }) => kind === 'visit' && !goal) : []
    const tonight = plans.map(({ notBefore }) => notBefore).filter((at) => at < startOf(today + 1))
    if (left <= 1 && tonight.length) return later(Math.min(...tonight))

    // What goes wrong on the way is tried again like a day on which nobody is there.
    later(now + RETRY_MS / this.pace)
    this.setsOut = true
    this.parted.clear()
    try {
      // Whatever it was asked before is done, and must not fail because of this.
      const friends = await homeOf(this.env, self.ownerId).friendsOfMine().catch(() => null)
      if (!friends) return
      if (!friends.length) return later(now + NO_FRIENDS_MS / this.pace)
      const isInMind = (friend: { mascotId: string }) => friend.mascotId === goal?.peer?.mascotId
      const open = this.order(friends, traits.openness).filter((f) => !plans.some(({ peer }) => peer?.mascotId === f.mascotId))
      for (const friend of [...open.filter(isInMind), ...open.filter((f) => longs && !isInMind(f))]) {
        // It has changed its mind, or they are no friends any more, while the home answered.
        const wanted = () => (isInMind(friend) ? this.thoughts.goal(goal!.id) : undefined)
        const goes = () => longs || wanted()?.state === 'planned'
        if (await this.embark(friend, false, goes, wanted)) return
        if (!goes()) return
      }
    } finally {
      this.setsOut = false
    }
  }

  /** Asks whether it can come, and sets out if so. `goes`: it still wants to when the home has answered. */
  private async embark(
    { userId, mascotId, note }: { userId: string; mascotId: string; note: string | null },
    links: boolean,
    goes = () => true,
    wanted: () => Goal | undefined = () => undefined,
  ): Promise<Trip | null> {
    const id = crypto.randomUUID()
    const ties = this.tiesWith(mascotId, userId)
    const { mascotId: me, ownerId, ownerName, mascotName } = this.self()!
    // It stays longer with someone it likes, but never beyond the hour.
    const stayMs = Math.max(15 * 60_000, stayFor(this.traits(), this.dice) * (0.6 + 0.004 * closeness(me, ties))) / this.pace
    const host = homeOf(this.env, userId)
    // Both have to know it. It is never tried as well when the other way fails.
    const knowsIroh = links && relaysOf(this.env).length > 0 && !!(await homeOf(this.env, ownerId).peerKey().catch(() => null))
    const until = this.now() + PREPARE_MS + stayMs + 10 * 60_000
    const there = await host.receive(id, ownerId, until, links).catch(() => null)
    if (!there) return null
    const way = knowsIroh && there.knowsIroh ? ('iroh' as const) : undefined
    if (this.parted.has(userId) || !goes()) {
      await host.releaseRoom(id).catch(() => {})
      return null
    }
    const goal = wanted()
    const line = links && { epoch: this.nextLine(), nonce: crypto.randomUUID(), up: { owner: false, host: false }, lostAt: null, ...(way && { way }) }
    const trip: Trip = {
      id,
      mascotId: me,
      mascotName,
      // They may have changed while the homes answered.
      look: this.self()!.look,
      nature: this.self()!.nature,
      ownerId,
      ownerName,
      hostId: userId,
      hostName: there.name,
      hostMascotId: mascotId,
      hostMascotName: there.mascotName,
      bond: bondOf(me, ties),
      reply: null,
      epochs: [],
      state: links ? 'connecting' : 'preparing',
      note,
      deadline: this.now() + (links ? CONNECT_MS : PREPARE_MS),
      called: null,
      reason: null,
      version: 1,
      stayMs,
      hostReady: false,
      sourceHidden: false,
      startedAt: null,
      calledAt: null,
      endedAt: null,
      goalId: goal?.id ?? null,
      ...(line && { line }),
    }
    if (goal) this.thoughts.save({ ...goal, state: 'executing' })
    this.sql.exec('insert into trips values (?, ?, ?, ?)', trip.id, trip.state, this.now(), JSON.stringify(trip))
    this.notify(trip)
    return trip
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

  // ---- What it has in mind ----

  /** It can be switched off for all of them. Then they live as if they had nothing in mind. */
  private get thinks() {
    return this.env.THINKING !== 'off' && !this.isElsewhere
  }

  /** Its head is on the PC of its owner. Then it does nothing of its own accord here. */
  private get isElsewhere() {
    return this.ctx.storage.kv.get<boolean>('elsewhere') ?? false
  }

  private felt() {
    return this.ctx.storage.kv.get<Felt>('mood')
  }

  private thinking(change: Partial<Thinking> = {}): Thinking {
    const known = this.ctx.storage.kv.get<Thinking>('thinking') ?? { next: Infinity, ended: 0, running: null, again: false }
    const next = { ...known, ...change }
    if (Object.keys(change).length) this.ctx.storage.kv.put<Thinking>('thinking', next)
    return next
  }

  /** Someone shows it from now on. Whoever closes and opens the app does not make it think more often. */
  private thinksSoon() {
    const { next, ended } = this.thinking()
    const now = this.now()
    const soon = Math.max(now + THINKS_FIRST_MS / this.pace, ended + THINKS_AGAIN_MS / this.pace)
    this.thinking({ next: next > now ? Math.min(next, soon) : soon })
  }

  /** Thinks about what has happened and what it would like to do, when it is time to. Nobody hears of it. */
  private async think() {
    const now = this.now()
    const { next, running, again } = this.thinking()
    if (!this.self() || !this.thinks || (running && now < running.until)) return
    const revisits = this.thoughts.due(now).filter(({ kind }) => kind === 'revisit')
    if (now < next && !revisits.length) return running ? void this.thinking({ running: null }) : undefined
    const { epoch, until } = this.held()
    if (until <= now) return void this.thinking({ next: Infinity, running: null })
    const talked = this.plans().spoken + AFTER_TALK_MS / this.pace
    const id = crypto.randomUUID()
    const later = now + (THINKS_AGAIN_MS * (1 + this.dice())) / this.pace
    if (now < talked) {
      for (const goal of revisits) this.thoughts.save({ ...goal, notBefore: talked })
      this.thinking({ next: talked, running: null })
      return this.schedule()
    }
    // All of that first: if it ends here, it goes on with the next one, and does not begin again.
    for (const goal of revisits) this.thoughts.end(goal.id, 'done', now)
    this.thinking({ next: later, running: { id, until: now + LOST_MS } })
    await this.schedule()

    const { input, episodes, peers, goals } = this.recall(again || revisits.length > 0)
    const signal = AbortSignal.timeout(THOUGHT_MS)
    const tooLate = new Promise<null>((resolve) => signal.addEventListener('abort', () => resolve(null)))
    const answer = await Promise.race([this.thinker.think(input, signal), tooLate]).catch(() => null)

    if (this.thinking().running?.id !== id) return
    const ended = this.now()
    this.thinking({ running: null, ended, next: Math.max(this.thinking().next, ended + THINKS_AGAIN_MS / this.pace), again: false })
    const decision = check(answer, input)
    const held = this.held()
    if (decision && this.thinks && held.epoch === epoch && held.until > ended) {
      const goal = 'goal' in decision ? this.thoughts.goal(goals.get(decision.goal)!) : undefined
      const isOpen = !('goal' in decision) || goal?.state === 'planned'
      if ('idea' in decision && isOpen) {
        const idea = this.longing(decision.idea, episodes, peers, ended)
        if (idea) {
          if (goal) this.thoughts.end(goal.id, 'dropped', ended)
          this.thoughts.save(idea)
          this.thinking({ again: idea.kind === 'revisit' })
        }
      } else if (decision.op === 'drop' && goal && isOpen) this.thoughts.end(goal.id, 'dropped', ended)
      else if (decision.op === 'defer' && goal && isOpen)
        this.thoughts.save({ ...goal, notBefore: ended + (decision.afterMinutes * 60_000) / this.pace })
    }
    await this.schedule()
  }

  /** What it can think with, and what the names in it stand for. */
  private recall(again: boolean) {
    const now = this.now()
    const today = dayOf(now)
    const toMinutes = (at: number) => Math.max(0, Math.ceil(((at - now) * this.pace) / 60_000))
    const self = this.self()!
    const names = <T,>(letter: string, all: T[]) => new Map(all.map((one, i) => [`${letter}${i + 1}`, one]))
    const nameOf = <T,>(all: Map<string, T>, is: (one: T) => boolean) => [...all].find(([, one]) => is(one))?.[0] ?? null
    const peers = names('p', this.ties())
    const peerName = (peer: Peer | null) => peer && nameOf(peers, (ties) => ties.mascotId === peer.mascotId)
    const episodes = names('e', this.thoughts.recall(this.diary(), today, (among) => Math.floor(this.dice() * among)))
    const goals = names('g', this.thoughts.goals())
    const input: ThinkInput = {
      region: 'self',
      daytime: daytimeOf(now),
      character: { traits: this.traits(), habits: self.nature.habits },
      mood: moodAfter(this.felt(), now, this.pace),
      peers: [...peers].map(([id, ties]) => {
        const bond = bondOf(self.mascotId, ties)
        return bond === 'made_up'
          ? { id, bond: 'cross', settlesInMinutes: toMinutes(ties.crossUntil!) }
          : { id, bond, settlesInMinutes: null }
      }),
      events: [...episodes].map(([id, { kind, peer, day, had }]) => ({ id, kind, peer: peerName(peer), daysAgo: today - day, had })),
      goals: [...goals].map(([id, { kind, peer, notBefore, expiresAt }]) => ({
        id,
        kind,
        peer: peerName(peer),
        inMinutes: toMinutes(notBefore),
        untilMinutes: toMinutes(expiresAt),
      })),
      allowed: GOAL_KINDS.filter((kind) => kind !== 'revisit' || !again),
    }
    const ids = <T extends { id: string }>(all: Map<string, T>) => new Map([...all].map(([name, { id }]) => [name, id]))
    return { input, episodes: ids(episodes), goals: ids(goals), peers }
  }

  /** null: in the meantime they are no friends any more, or that one did not want to just now. */
  private longing(idea: Idea, episodes: Map<string, string>, peers: Map<string, Ties>, now: number): Goal | null {
    const ties = idea.peer ? peers.get(idea.peer)! : null
    if (ties && !this.ties().some(({ mascotId }) => mascotId === ties.mascotId)) return null
    const because = idea.because.map((name) => episodes.get(name)!)
    if (!because.every((id) => id.startsWith('day:') || this.thoughts.knows(id))) return null
    const peer = ties && { mascotId: ties.mascotId, ownerId: ties.ownerId }
    if (this.thoughts.hadEnough(idea.kind, peer, now - ENOUGH_MS / this.pace, now - REFUSED_MS / this.pace)) return null
    const notBefore = now + (idea.afterMinutes * 60_000) / this.pace
    const expiresAt = notBefore + (idea.lifetimeMinutes * 60_000) / this.pace
    return { id: crypto.randomUUID(), state: 'planned', kind: idea.kind, peer, because, notBefore, expiresAt, endedAt: null }
  }

  /** What it would like to do where it is, if it is something for the app to see to. */
  private errand(): Errand | null {
    if (!this.thinks) return null
    const now = this.now()
    const stay = this.away()
    for (const { id, kind, peer, expiresAt } of this.thoughts.due(now)) {
      if (kind === 'visit' || kind === 'revisit') continue
      // Nobody else learns whom it has in mind.
      if (stay && (kind === 'explore' || (peer && peer.mascotId !== stay.hostMascotId))) continue
      return { id, kind, with: peer?.mascotId ?? null, forMs: Math.round(expiresAt - now) }
    }
    return null
  }

  private finish({ id, how }: ErrandDone) {
    const goal = this.thoughts.goal(id)
    if (goal?.state !== 'planned' || goal.kind === 'visit' || goal.kind === 'revisit') return
    this.thoughts.end(id, how === 'done' ? 'done' : 'failed', this.now())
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
    const { oldest } = this.sql.exec<{ oldest: number | null }>("select min(created_at) oldest from trips where state = 'closed'").one()
    const isHome = !ticks.length && !!this.self()
    const wish = isHome && !this.isElsewhere ? this.plans().wish : null
    const next = Math.min(...[...ticks, due, wish, oldest && oldest + KEEP_CLOSED_MS, ...(this.self() && this.thinks ? this.thinksAt(isHome) : [])].filter((t) => t !== null))
    if (Number.isFinite(next)) await this.ctx.storage.setAlarm(Math.max(next, this.now()))
    else await this.ctx.storage.deleteAlarm()
  }

  /** When there is something to think about, or something that it has in mind to do. */
  private thinksAt(isHome: boolean): (number | null)[] {
    const { next, running } = this.thinking()
    const goals = this.thoughts.goals().filter(({ state }) => state === 'planned')
    const isShown = this.held().until > this.now()
    const thinks = isShown && !running
    return [
      running ? running.until : thinks ? next : null,
      ...goals.filter(({ kind }) => (kind === 'visit' && isHome) || (kind === 'revisit' && thinks)).map((goal) => goal.notBefore),
      ...goals.map((goal) => goal.expiresAt),
    ]
  }

  private lend({ epoch }: Held): Result<Lease> {
    const now = this.now()
    const stay = this.stay()
    const until = Math.min(now + LEASE_MS, stay?.deadline ?? Infinity)
    this.ctx.storage.kv.put<Held>('held', { epoch, until })
    // At home nothing waits for the lease, so there is no alarm to move.
    if (this.open().length) void this.schedule()
    const errand = this.errand()
    return ok({ epoch, validForMs: until - now, renewAfterMs: RENEW_MS, ...(errand && { errand }) })
  }

  private endLease() {
    this.ctx.storage.kv.put<Held>('held', { epoch: this.held().epoch + 1, until: 0 })
  }

  private held(): Held {
    return this.ctx.storage.kv.get<Held>('held') ?? { epoch: 0, until: 0 }
  }

  private isWith(userId: string) {
    const away = this.away()
    // Until the two PCs have found each other, nobody knows whether it can go at all.
    const isStillHome = !away || (away.state === 'connecting' && !isLinked(away))
    return isStillHome ? this.self()?.ownerId === userId : away.state === 'active' && away.hostId === userId
  }

  /** The trip, once it is there. */
  private stay() {
    const away = this.away()
    return away?.state === 'active' ? away : undefined
  }

  private outingsLeft() {
    const today = dayOf(this.now())
    return MAX_OUTINGS_PER_DAY * this.pace - (this.diary().days.find((d) => d.day === today)?.counts.outings ?? 0)
  }

  /** No two visits have the same number. */
  private nextLine() {
    const next = (this.ctx.storage.kv.get<number>('lines') ?? 0) + 1
    this.ctx.storage.kv.put('lines', next)
    return next
  }

  private hasJustTried() {
    return this.sql
      .exec<{ data: string }>('select data from trips where created_at > ?', this.now() - TRY_AGAIN_MS / this.pace)
      .toArray()
      .some((row) => (JSON.parse(row.data) as Trip).startedAt === null)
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
