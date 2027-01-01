import type { Ways } from '@anone/contracts'
import type { Env } from './env.ts'

const STUN = 'stun:stun.cloudflare.com:3478'
const TURN = 'https://rtc.live.cloudflare.com/v1/turn/keys'
/** The apps are waiting, and can do without. */
const PATIENCE_MS = 3_000
/** What Cloudflare allows, in seconds. */
const SHORTEST = 60
const LONGEST = 48 * 3_600

type Ice = Ways['ice']

/** Where PCs find each other by iroh. */
export const relaysOf = (env: Env) => (env.IROH_RELAYS ?? '').split(' ').filter((url) => url)

/** What only tells a PC its own address. */
function stunOf(env: Env): Ice {
  const urls = (env.STUN ?? STUN).split(' ').filter((url) => url)
  return urls.length ? [{ urls }] : []
}

/** The ways for one PC, of which the relay can be used for `ms`. Without a relay, `isWhole` tells whether there should be one. */
export async function iceOf(env: Env, ms: number): Promise<{ ice: Ice; isWhole: boolean }> {
  const direct = stunOf(env)
  if (!env.TURN_KEY_ID || !env.TURN_KEY_SECRET) return { ice: direct, isWhole: true }
  try {
    const ttl = Math.round(Math.min(Math.max(ms / 1_000, SHORTEST), LONGEST))
    const answer = await fetch(`${env.TURN_API ?? TURN}/${env.TURN_KEY_ID}/credentials/generate-ice-servers`, {
      method: 'POST',
      headers: { authorization: `Bearer ${env.TURN_KEY_SECRET}`, 'content-type': 'application/json' },
      body: JSON.stringify({ ttl }),
      signal: AbortSignal.timeout(PATIENCE_MS),
    })
    if (!answer.ok) throw new Error(`status ${answer.status}`)
    const { iceServers } = await answer.json<{ iceServers: Ice }>()
    const relays = iceServers.filter(({ username, credential }) => username && credential)
    if (!relays.length) throw new Error('no relay in it')
    return { ice: [...direct, ...relays], isWhole: true }
  } catch (error) {
    // Most PCs find each other without.
    console.error('no relay:', error instanceof Error ? error.message : 'unknown')
    return { ice: direct, isWhole: false }
  }
}
