import { DurableObject } from 'cloudflare:workers'
import type { Env } from './env.ts'
import { type Result, fail, ok } from './result.ts'

const DAY = 24 * 3_600_000
/** Each account takes room for good, and its app calls all day. So this is how fast it can grow at most, whoever asks. */
export const MOST_PER_DAY = 100

/** Counts who comes in without a code. It knows how many they are and nothing else of them. */
export class Door extends DurableObject<Env> {
  now = () => Date.now()

  async comesIn(): Promise<Result<null>> {
    const today = Math.floor(this.now() / DAY)
    const known = this.ctx.storage.kv.get<{ day: number; count: number }>('came')
    const count = known?.day === today ? known.count : 0
    if (count >= MOST_PER_DAY) return fail('TOO_MANY')
    this.ctx.storage.kv.put('came', { day: today, count: count + 1 })
    return ok(null)
  }
}
