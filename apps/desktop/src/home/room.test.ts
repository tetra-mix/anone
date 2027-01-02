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

test('it rests only once nothing moves any more', () => {
  const room = new Room(false)
  const cast = { id: 'mimo', look: null, at: [222, 452, 385] as Place, yaw: 0, falls: true, attends: true }
  let now = 1
  const restsAfter = (seconds: number) => {
    for (const end = now + seconds; now < end; now += 1 / 30) room.frame(now)
    return room.rests
  }
  room.set([cast], now)
  expect(restsAfter(0.8)).toBe(false)
  expect(restsAfter(2)).toBe(true)
  // It blinks and breathes meanwhile.
  expect(restsAfter(20)).toBe(true)
  for (const disturb of [
    () => room.look([800, 100]),
    () => room.cheer('mimo', now),
    () => room.spin('mimo', now),
    () => room.say('mimo', { turn: 'a', text: 'おかえり。', done: true }, now),
    () => room.set([{ ...cast, at: [450, 452, 385] }], now),
  ]) {
    disturb()
    expect(restsAfter(0.2)).toBe(false)
    expect(restsAfter(12)).toBe(true)
  }
})

test('a face at the edge of the list stays, and is cut off there', () => {
  const room = new Room(false)
  const face = (y: number) => ({ id: 'aki', look: null, at: [196, y, 74] as Place, within: [377, 569] as [number, number] })
  const sideAt = (now: number) => room.frame(now).acts[0]?.side
  room.list([face(480)], 1)
  expect([sideAt(1), sideAt(2), room.frame(2).cuts]).toEqual([undefined, 74, []])
  room.list([face(400)], 3)
  const [[, y, , height]] = room.frame(3).cuts as [[number, number, number, number]]
  expect(y + height).toBe(377)
  // It has been there before, so it does not come up anew.
  room.list([{ ...face(450), id: 'ren' }], 4)
  room.list([face(450), { ...face(520), id: 'ren' }], 5)
  expect(sideAt(5)).toBe(74)
})
