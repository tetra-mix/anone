import type { Mood } from '@anone/contracts'

const HOUR = 3_600_000

/** The same as `Drives::default` in crates/anone-behavior. */
const USUAL: Mood = { energy: 65, curiosity: 50, company: 40, space: 0 }

/** Only the last one is kept, so nobody can look up how a day went. */
export interface Felt {
  mood: Mood
  epoch: number
  at: number
}

/** How it feels after a while in which nobody saw it. It has had some rest, and nothing has happened to it. */
export function moodAfter(felt: Felt | undefined, now: number, pace: number): Mood {
  if (!felt) return USUAL
  const stays = Math.exp((-Math.max(0, now - felt.at) * pace) / HOUR)
  const drift = (key: keyof Mood) => Math.round(USUAL[key] + (felt.mood[key] - USUAL[key]) * stays)
  return { energy: drift('energy'), curiosity: drift('curiosity'), company: drift('company'), space: drift('space') }
}
