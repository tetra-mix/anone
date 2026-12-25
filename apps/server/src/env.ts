import type { Home } from './home.ts'
import type { Mascot } from './mascot.ts'

export interface Env {
  HOMES: DurableObjectNamespace<Home>
  MASCOTS: DurableObjectNamespace<Mascot>
  /** Lets someone start without a friend. When it is not set, only invites work. */
  SIGNUP_CODE?: string
  /** How often one address may try a code. */
  CODE_TRIES: RateLimit
}

export const homeOf = (env: Env, userId: string) => env.HOMES.get(env.HOMES.idFromName(userId))
export const mascotOf = (env: Env, mascotId: string) => env.MASCOTS.get(env.MASCOTS.idFromName(mascotId))
