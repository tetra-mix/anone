import type { Home } from './home.ts'
import type { Mascot } from './mascot.ts'

export interface Env {
  HOMES: DurableObjectNamespace<Home>
  MASCOTS: DurableObjectNamespace<Mascot>
  /** Lets someone start without a friend. When it is not set, only invites work. */
  SIGNUP_CODE?: string
  /** Only for trying it out: 60 makes an hour of the mascots a minute. */
  PACE?: string
  /** `off`: no mascot thinks or does what it has in mind. All else goes on. */
  THINKING?: string
  /** Lets a model of OpenAI answer. When it is not set, the mascots only say fixed lines. */
  OPENAI_API_KEY?: string
  /** How often one address may try a code. */
  CODE_TRIES: RateLimit
}

export const homeOf = (env: Env, userId: string) => env.HOMES.get(env.HOMES.idFromName(userId))
export const mascotOf = (env: Env, mascotId: string) => env.MASCOTS.get(env.MASCOTS.idFromName(mascotId))
