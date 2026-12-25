import type { Diary } from './growth.ts'
import type { GoalKind, Happening, ThinkInput } from './thinker.ts'

const DAY_MS = 24 * 3_600_000
const KEEP_DAYS = 30
const MOST_EPISODES = 64
/** What is over is known for a while, so that the same thing does not lead to the same wish again and again. */
const KEEP_GOALS_MS = 7 * DAY_MS
const OPEN = "('planned', 'executing')"

/** Something that a mascot would like to do. The rules decide whether it can, as they do without it. */
export interface Goal {
  id: string
  /** `executing` is only for a visit, while the mascot is on its way. What is over never changes again. */
  state: 'planned' | 'executing' | 'done' | 'failed' | 'expired' | 'dropped'
  kind: GoalKind
  peer: Peer | null
  because: string[]
  notBefore: number
  expiresAt: number
  endedAt: number | null
}

export interface Peer {
  mascotId: string
  /** Whose mascot that is. All that has to do with it is forgotten together with the friendship. */
  ownerId: string
}

/** What stays of a visit: with whom, on which day, and what. */
export interface Episode {
  id: string
  kind: 'visit' | 'hosted' | 'day'
  day: number
  peer: Peer | null
  had: Happening[]
}

export const SHAPE = `
  create table if not exists goals (id text primary key, state text not null, expires_at integer not null, data text not null);
  create index if not exists open_goals on goals(expires_at) where state in ${OPEN};
  create table if not exists episodes (id text primary key, day integer not null, owner_id text not null, data text not null);
  create index if not exists recent_episodes on episodes(day);
`

/** What one mascot has been through, and what it would like to do. */
export class Thoughts {
  constructor(private readonly sql: SqlStorage) {}

  goals(): Goal[] {
    return this.read<Goal>(`select data from goals where state in ${OPEN} order by rowid`)
  }

  /** The open ones whose time has come. */
  due(now: number): Goal[] {
    return this.goals().filter((goal) => goal.state === 'planned' && goal.notBefore <= now && now < goal.expiresAt)
  }

  goal(id: string): Goal | undefined {
    return this.read<Goal>('select data from goals where id = ?', id)[0]
  }

  save(goal: Goal) {
    this.sql.exec(
      'insert into goals values (?, ?, ?, ?) on conflict(id) do update set state = excluded.state, expires_at = excluded.expires_at, data = excluded.data',
      goal.id,
      goal.state,
      goal.expiresAt,
      JSON.stringify(goal),
    )
  }

  end(id: string, state: 'done' | 'failed' | 'expired' | 'dropped', now: number) {
    const goal = this.goal(id)
    if (goal && goal.endedAt === null) this.save({ ...goal, state, endedAt: now })
  }

  /** Whether it has just done that with this one, or has just seen that it does not work out. */
  hadEnough(kind: GoalKind, peer: Peer | null, doneSince: number, failedSince: number): boolean {
    return (
      peer !== null &&
      this.read<Goal>(`select data from goals where state in ('done', 'failed', 'expired')`).some(
        (goal) =>
          goal.kind === kind &&
          goal.peer?.mascotId === peer.mascotId &&
          goal.endedAt! > (goal.state === 'done' ? doneSince : failedSince),
      )
    )
  }

  remember(episode: Episode) {
    this.sql.exec(
      'insert or replace into episodes values (?, ?, ?, ?)',
      episode.id,
      episode.day,
      episode.peer?.ownerId ?? '',
      JSON.stringify(episode),
    )
    this.sql.exec('delete from episodes where id not in (select id from episodes order by day desc, rowid desc limit ?)', MOST_EPISODES)
  }

  knows(episodeId: string): boolean {
    return this.sql.exec('select 1 from episodes where id = ?', episodeId).toArray().length > 0
  }

  /** What there is to think about: what is new or what it has plans because of, or else something from before. */
  recall(diary: Diary, today: number, pick: (among: number) => number): Episode[] {
    const visits = this.read<Episode>('select data from episodes order by day desc, rowid desc')
    const all = [...daysOf(diary), ...visits].filter(({ day }) => day > today - KEEP_DAYS).sort((a, b) => b.day - a.day)
    const over = this.read<Goal>(`select data from goals where state not in ${OPEN}`)
    const used = new Set(over.flatMap((goal) => goal.because))
    const fresh = all.filter(({ id, day }) => !used.has(id) && day > today - KEEP_GOALS_MS / DAY_MS)
    const old = all.filter((episode) => !fresh.includes(episode))
    return fresh.length || !old.length ? fresh.slice(0, 12) : [old[pick(old.length)]!]
  }

  tidy(now: number, today: number) {
    for (const goal of this.goals()) if (goal.state === 'planned' && goal.expiresAt <= now) this.end(goal.id, 'expired', now)
    this.sql.exec(`delete from goals where state not in ${OPEN} and expires_at <= ?`, now - KEEP_GOALS_MS)
    this.sql.exec('delete from episodes where day <= ?', today - KEEP_DAYS)
  }

  forget(ownerId: string) {
    this.sql.exec('delete from episodes where owner_id = ?', ownerId)
    this.sql.exec("delete from goals where data ->> '$.peer.ownerId' = ?", ownerId)
  }

  private read<T>(query: string, ...values: SqlStorageValue[]): T[] {
    return this.sql
      .exec<{ data: string }>(query, ...values)
      .toArray()
      .map((row) => JSON.parse(row.data))
  }
}

/** The days at home, as far as the diary still has them. */
const daysOf = ({ days }: Diary): Episode[] =>
  days.map(({ day, counts }) => {
    const had: Happening[] = []
    if (counts.strokes >= 3) had.push('petted')
    if (counts.talks >= 3) had.push('talked')
    if (counts.plays) had.push('played')
    if (counts.moves) had.push('moved')
    if (counts.outings) had.push('went_out')
    return { id: `day:${day}`, kind: 'day', day, peer: null, had: had.length ? had : ['alone'] }
  })

const JAPAN_MS = 9 * 3_600_000

export function daytimeOf(now: number): ThinkInput['daytime'] {
  const hour = Math.floor(((now + JAPAN_MS) % DAY_MS) / 3_600_000)
  if (hour < 5 || hour >= 22) return 'night'
  return hour < 11 ? 'morning' : hour < 17 ? 'day' : 'evening'
}
