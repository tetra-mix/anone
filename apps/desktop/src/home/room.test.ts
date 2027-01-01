import { expect, test } from 'vitest'
import { type Place, Room, bubblesOf } from './room.ts'

test('short sentences share a bubble', () => {
  expect(bubblesOf('おかえり。きょうは何してたの？')).toEqual(['おかえり。きょうは何してたの？'])
  expect(bubblesOf('')).toEqual([])
})

test('a long answer is cut after a sentence, and nothing is lost', () => {
  const sentence = `${'あ'.repeat(29)}。`
  expect(bubblesOf(sentence.repeat(2))).toEqual([sentence, sentence])
  const endless = 'い'.repeat(100)
  expect(bubblesOf(endless).join('')).toBe(endless)
  expect(bubblesOf(endless).length).toBe(3)
})

test('it follows the slider at once, and glides to anywhere else', () => {
  const room = new Room(false)
  const sideAt = (side: number, isLifeSize: boolean, now: number, after: number) => {
    room.set([{ id: 'mimo', look: null, at: [222, 452, side] as Place, yaw: 0, isLifeSize }], now)
    return room.frame(now + after).acts[0]!.side!
  }
  expect(sideAt(385, false, 1, 1)).toBe(385)
  const glides = sideAt(166, true, 3, 0.1)
  expect(glides).toBeGreaterThan(166)
  expect(glides).toBeLessThan(385)
  expect(sideAt(166, true, 4, 0)).toBe(166)
  expect(sideAt(200, true, 5, 0)).toBe(200)
})
