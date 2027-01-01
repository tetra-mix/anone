import type { Door } from './door.ts'
import type { Home } from './home.ts'
import type { Mascot } from './mascot.ts'

export interface Env {
  HOMES: DurableObjectNamespace<Home>
  MASCOTS: DurableObjectNamespace<Mascot>
  DOOR: DurableObjectNamespace<Door>
  /** Whoever starts with it does not count at the door. */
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
  /** The relays of iroh that the PCs may use, separated by spaces. Without any, every new visit is by WebRTC. */
  IROH_RELAYS?: string
  /** What these relays ask for, when not everyone may use them. Both PCs of a visit are told. */
  IROH_RELAY_TOKEN?: string
  /** Only for trying it out: who else hands out the credentials. */
  TURN_API?: string
  /** How often one address may try a code. */
  CODE_TRIES: RateLimit
}

export const homeOf = (env: Env, userId: string) => env.HOMES.get(env.HOMES.idFromName(userId))
/** There is one for everyone. */
export const doorOf = (env: Env) => env.DOOR.get(env.DOOR.idFromName('door'))
export const mascotOf = (env: Env, mascotId: string) => env.MASCOTS.get(env.MASCOTS.idFromName(mascotId))
