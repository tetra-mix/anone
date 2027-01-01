import { expect, test } from 'vitest'
import { pagesOf, spreadsOf } from './book.ts'
import type { DiaryLine } from './host.ts'

const MINUTE = 60_000
const morning = new Date(2027, 0, 1, 9).getTime()

const line = (id: number, at: number, text = 'ポポと遊んだ。'): DiaryLine => ({
  id,
  at,
  text,
  fact: text,
  place: null,
  peer: null,
  share: { state: 'shareable' },
  told: [],
})

test('each day begins on a new page, and a pause begins a paragraph', () => {
  const lines = [line(1, morning), line(2, morning + MINUTE), line(3, morning + 300 * MINUTE), line(4, morning + 1440 * MINUTE)]
  const pages = pagesOf(lines.toReversed())
  const ids = pages.map((page) => page.sheets.map((sheet) => sheet.lines.map((each) => each.id)))
  expect(ids).toEqual([[[1, 2], [3]], [[4]]])
  expect(pages.map((page) => page.sheets.map((sheet) => sheet.begins))).toEqual([[true, false], [true]])
})

test('a long day goes on on the next page, and nothing is lost', () => {
  const lines = Array.from({ length: 200 }, (_, i) => line(i, morning + i * 1000, 'あ'.repeat(1 + ((i * 7) % 60))))
  const pages = pagesOf(lines.toReversed())
  expect(pages.length).toBeGreaterThan(10)
  expect(pages.flatMap((page) => page.sheets.flatMap((sheet) => sheet.lines.map((each) => each.id)))).toEqual(lines.map((each) => each.id))
  expect(pages.filter((page) => page.sheets[0]!.begins)).toHaveLength(1)
  expect(pages.slice(1).every((page) => page.sheets[0]!.goesOn)).toBe(true)
})

test('there is a place to open the book at, even before anything is in it', () => {
  expect(spreadsOf(pagesOf([]))).toEqual([[]])
  expect(spreadsOf(pagesOf([line(1, morning)]))).toHaveLength(1)
})
