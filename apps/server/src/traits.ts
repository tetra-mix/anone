import type { Nature } from '@anone/contracts'

/** What a mascot is like, from 0 to 100. */
export interface Traits {
  extraversion: number
  openness: number
  agreeableness: number
  neuroticism: number
  conscientiousness: number
  sociability: number
}

const FIVE = ['extraversion', 'openness', 'agreeableness', 'neuroticism', 'conscientiousness'] as const
const STANDS_OUT = 20
const OWN_WAY = 8

/** The same as `Traits::of` in crates/anone-behavior. Both are tested with traits.json. */
export function traitsOf(mascotId: string, nature: Nature): Traits {
  const born = bornAs(mascotId)
  const five = Object.fromEntries(FIVE.map((name, i) => [name, limit(born[i]! + nature.shifts[name])])) as Omit<Traits, 'sociability'>
  const dice = diceOf(mascotId, 2n)
  // The first is for curiosity, which nobody here needs.
  dice()
  return { ...five, sociability: limit(five.extraversion + dice() * 2 * OWN_WAY - OWN_WAY) }
}

function bornAs(mascotId: string): number[] {
  const dice = diceOf(mascotId, 0n)
  const five = FIVE.map(() => Math.floor(20 + dice() * 61))
  if (five.every((value) => Math.abs(value - 50) < STANDS_OUT)) {
    const one = Math.floor(dice() * 5)
    five[one] = five[one]! < 50 ? 50 - STANDS_OUT : 50 + STANDS_OUT
  }
  return five
}

const limit = (value: number) => Math.max(0, Math.min(100, value))
const u64 = (value: bigint) => BigInt.asUintN(64, value)

/** Chance that can be repeated, from 0 to 1. This is SplitMix64. */
function diceOf(mascotId: string, purpose: bigint): () => number {
  const id = BigInt(`0x${mascotId.replaceAll('-', '')}`)
  const low = u64(id)
  let state = (id >> 64n) ^ u64((low << 32n) | (low >> 32n)) ^ u64(purpose * 0xd6e8feb86659fd93n)
  return () => {
    state = u64(state + 0x9e3779b97f4a7c15n)
    let mixed = state
    mixed = u64((mixed ^ (mixed >> 30n)) * 0xbf58476d1ce4e5b9n)
    mixed = u64((mixed ^ (mixed >> 27n)) * 0x94d049bb133111ebn)
    return Number((mixed ^ (mixed >> 31n)) >> 40n) / 2 ** 24
  }
}
