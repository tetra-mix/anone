export const clamp = (value: number, from = 0, to = 1) => Math.max(from, Math.min(to, value))
export const gently = (p: number) => (p < 0.5 ? 4 * p ** 3 : 1 - (2 - 2 * p) ** 3 / 2)
const quickly = (p: number) => 1 - (1 - p) ** 4

const WAYS = {
  gently,
  evenly: (p: number) => p,
  out: (p: number) => 1 - (1 - p) ** 3,
  in: (p: number) => p * p,
  over: (p: number) => 1 + 2.2 * (p - 1) ** 3 + 1.2 * (p - 1) ** 2,
}

/** A time, the value then, and how it gets there from the one before. */
export type Key = [at: number, value: number, way?: keyof typeof WAYS]

export function along(t: number, keys: Key[]): number {
  if (t <= keys[0]![0]) return keys[0]![1]
  for (let i = 1; i < keys.length; i++) {
    const [from, before] = keys[i - 1]!
    const [at, value, way = 'gently'] = keys[i]!
    if (t < at) return before + (value - before) * WAYS[way]((t - from) / (at - from))
  }
  return keys.at(-1)![1]
}

/** 1 during any of the spans, and 0 otherwise. */
export const during = (t: number, ...spans: [number, number][]) => (spans.some(([from, to]) => from <= t && t < to) ? 1 : 0)

/** How high one is that leaps at `from` and is down again at `to`. */
export function leap(t: number, from: number, to: number, height: number): number {
  const p = (t - from) / (to - from)
  return p > 0 && p < 1 ? 4 * height * p * (1 - p) : 0
}

export const ease = (t: number, from: number, to: number, way = gently) => way(clamp((t - from) / (to - from)))
export const easeOut = (t: number, from: number, to: number) => ease(t, from, to, quickly)
/** From 0 to 1 and a little past it. */
export const spring = (t: number, from: number) => (t <= from ? 0 : 1 - Math.exp(-9 * (t - from)) * Math.cos(15 * (t - from)))
