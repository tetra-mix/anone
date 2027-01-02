import { DurableObject } from 'cloudflare:workers'
import { type Env, doorOf } from './env.ts'
import { type Result, fail, ok } from './result.ts'
import { digest, homeIdOf, readCode } from './secret.ts'

const DAY = 24 * 3_600_000
/** Each account takes room for good, and its app calls all day. So this is how fast it can grow at most, whoever asks. */
export const MOST_PER_DAY = 100

/**
 * Counts who comes in without a code: how many they are and nothing else of them. And it knows which home a code is from, because
 * a short code cannot say so itself. Whether the code still works, only that home knows.
 */
export class Door extends DurableObject<Env> {
  now = () => Date.now()
  private sql = this.ctx.storage.sql

  constructor(ctx: DurableObjectState, env: Env) {
    super(ctx, env)
    this.sql.exec('create table if not exists codes (digest text primary key, home_id text not null, expires_at integer not null)')
  }

  async comesIn(): Promise<Result<null>> {
    const today = Math.floor(this.now() / DAY)
    const known = this.ctx.storage.kv.get<{ day: number; count: number }>('came')
    const count = known?.day === today ? known.count : 0
    if (count >= MOST_PER_DAY) return fail('TOO_MANY')
    this.ctx.storage.kv.put('came', { day: today, count: count + 1 })
    return ok(null)
  }

  /** Should there be the same code already, this throws, and the app asks for another one. */
  keepCode(digest: string, homeId: string, expiresAt: number) {
    this.sql.exec('delete from codes where expires_at < ?', this.now())
    this.sql.exec('insert into codes values (?, ?, ?)', digest, homeId, expiresAt)
  }

  homeOfCode(digest: string): string | null {
    return this.sql.exec<{ home_id: string }>('select home_id from codes where digest = ?', digest).toArray()[0]?.home_id ?? null
  }

  forgetCodesOf(homeId: string) {
    this.sql.exec('delete from codes where home_id = ?', homeId)
  }
}

/** Which home an invite is from, and the code as that home knows it. */
export async function inviteOf(env: Env, typed: string): Promise<{ homeId: string; code: string } | null> {
  const long = homeIdOf(typed)
  if (long) return { homeId: long, code: typed }
  const code = readCode(typed)
  const homeId = code && (await doorOf(env).homeOfCode(await digest(code)))
  return homeId ? { homeId, code } : null
}
