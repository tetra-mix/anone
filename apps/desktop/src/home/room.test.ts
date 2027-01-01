import { expect, test } from 'vitest'
import { bubblesOf } from './room.ts'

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
