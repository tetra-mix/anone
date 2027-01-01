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
  /** What helps two PCs to find each other, separated by spaces. A STUN server only tells a PC its own address. */
  STUN?: string
  /** A TURN key of Cloudflare. With it, two PCs that find no direct way get a relay. What goes through it is encrypted. */
  TURN_KEY_ID?: string
  TURN_KEY_SECRET?: string
  /** Only for trying it out: who else hands out the credentials. */
  TURN_API?: string
  /** How often one address may try a code. */
  CODE_TRIES: RateLimit
}

export const homeOf = (env: Env, userId: string) => env.HOMES.get(env.HOMES.idFromName(userId))
export const mascotOf = (env: Env, mascotId: string) => env.MASCOTS.get(env.MASCOTS.idFromName(mascotId))
