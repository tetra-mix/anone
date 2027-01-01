import type { Look } from '@anone/contracts'
import { expect, test } from 'vitest'
import wardrobe from '../gallery/made/wardrobe.json'
import { complete, partsOf, surprise } from './Dressing.tsx'
import type { Wardrobe } from './host.ts'

const all = wardrobe as unknown as Wardrobe
const parts = partsOf(all)
const chosen = (look: Look) => Object.fromEntries(parts.map(({ id, choices }) => [id, choices.find((choice) => choice.has(look))?.id]))

test('chance changes the part one looks at, and no other', () => {
  for (const part of parts) {
    let look = complete(all, null)
    for (let i = 0; i < 50; i++) {
      const next = surprise(part, look)
      const { [part.id]: was, ...others } = chosen(look)
      const { [part.id]: is, ...kept } = chosen(next)
      expect(is, part.id).toBeDefined()
      expect(is, part.id).not.toBe(was)
      expect(kept, part.id).toEqual(others)
      look = next
    }
  }
})

test('the colors of the other parts stay too', () => {
  const look = complete(all, null)
  const eyes = parts.find(({ id }) => id === 'eyes')!
  const { iris: _, ...others } = surprise(eyes, { ...look, materials: { skin: { color: '#ffe8dc' }, hair: { color: '#5a4238' } } }).materials
  expect(others).toEqual({ skin: { color: '#ffe8dc' }, hair: { color: '#5a4238' } })
})
