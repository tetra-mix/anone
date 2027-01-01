import type { Look } from '@anone/contracts'
import type { Wardrobe, WearSlot } from '../host.ts'

interface Face {
  skin: string
  hair: string
  hairColor: string
  eyes: string
  mouth: string
  cheeks: string
  glasses?: string
}

const DARK = { Main: { color: '#3a3536' } }

const lookOf = ({ skin, hair, hairColor, eyes, mouth, cheeks, glasses }: Face): Look => ({
  version: 2,
  characterId: 'human-v1',
  parts: { hair: `hair-${hair}@1`, eyes: `eyes-${eyes}@1`, mouth: `mouth-${mouth}@1`, cheeks: `cheeks-${cheeks}@1`, brows: null, nose: null },
  morphs: { cheekFull: 0.3 },
  materials: {
    skin: { color: skin },
    hair: { color: hairColor },
    brow: { color: hairColor },
    iris: { color: '#110f10' },
    cheek: { color: '#e87a7a' },
    mouth: { color: '#8a4038' },
  },
  accessories: glasses ? { eyewear: { asset: glasses, ...(glasses.startsWith('star') ? {} : { materials: DARK }) } } : {},
})

/** Who is there to begin with. It is the one on the icon of the app. */
export const FIRST = lookOf({ skin: '#ffe8dc', hair: 'short', hairColor: '#5a4238', eyes: 'oval', mouth: 'tiny', cheeks: 'lines', glasses: 'round-glasses' })

/** What it could look like, before anything is chosen. */
export const SAMPLES = [
  lookOf({ skin: '#f9cdb0', hair: 'blunt-bob', hairColor: '#322d2e', eyes: 'oval-lash', mouth: 'smile', cheeks: 'oval' }),
  lookOf({ skin: '#f0c09c', hair: 'spiky', hairColor: '#c96a30', eyes: 'upturned', mouth: 'fang', cheeks: 'freckles' }),
  lookOf({ skin: '#ad7349', hair: 'braids', hairColor: '#4a78bd', eyes: 'big', mouth: 'grin', cheeks: 'star' }),
  lookOf({ skin: '#8c5a3a', hair: 'curly', hairColor: '#322d2e', eyes: 'round', mouth: 'smile', cheeks: 'round', glasses: 'square-glasses' }),
  FIRST,
]

/** The friend in the introduction. */
export const FRIEND = lookOf({ skin: '#ffe8dc', hair: 'buns', hairColor: '#f09db5', eyes: 'big', mouth: 'small-open', cheeks: 'round' })

/** One thing to choose, and what there is. Everything else can be changed in the home later. */
export interface Part {
  id: string
  name: string
  ask: string
  choices: Choice[]
  /** The colors of what is chosen. */
  paints?: Paints[]
  /** A word on what is chosen. */
  note?: (look: Look) => string | undefined
  /** It is left to chance, and then most have none. */
  isSeldom?: boolean
}

export const hasNews = (part: Part) => part.choices.some((choice) => choice.isNew)

export interface Paints {
  name: string
  swatches: string[]
  /** There is nothing to color. */
  isOff?: (look: Look) => boolean
  now: (look: Look) => string | undefined
  put: (color: string) => (look: Look) => Look
}

interface Choice {
  id: string
  name: string
  color?: string
  /** None is nothing at all. */
  picture?: string
  /** The mascot has come by it, and nobody has looked at it here yet. */
  isNew?: boolean
  has: (look: Look) => boolean
  put: (look: Look) => Look
}

const SKIN = '#ffe8dc #f9cdb0 #f0c09c #e0a878 #c98e60 #ad7349 #8c5a3a #6d432c'
const HAIR_COLORS = '#322d2e #5a4238 #94522f #c96a30 #e3b45c #c5c9d1 #b23a3a #f09db5 #8567b8 #4a78bd #3f9c98 #6d9d57'
const SHOWN = {
  hair: 'short mushroom blunt-bob spiky wavy buns curly wolf braids long',
  eyes: 'oval oval-lash big round upturned droopy sleepy sparkle',
  mouth: 'tiny smile small-open cat fang flat grin pout',
  cheeks: 'round oval lines freckles star',
}

/** How the mascot came by what it wears there, or that there is more to come. */
export const noteOf = (wardrobe: Wardrobe, id: WearSlot['id']) => (look: Look) => {
  const slot = wardrobe.wear.slots.find((slot) => slot.id === id)
  const from = slot?.assets.find((asset) => asset.id === look.accessories?.[id]?.asset)?.from
  return from ?? (slot?.hasMore ? 'ほかのものは、暮らすうちに増えていきます。' : undefined)
}

/** The parts in the order in which they are chosen. What this Ambit does not have is left out. */
export function partsOf(wardrobe: Wardrobe): Part[] {
  const colors = (shown: string, materials: string[]): Choice[] => {
    const known = wardrobe.colors.find((color) => color.id === materials[0])?.swatches ?? []
    const set = (color: string) => Object.fromEntries(materials.map((material) => [material, { color }]))
    return shown
      .split(' ')
      .filter((color) => known.includes(color))
      .map((color) => ({
        id: color,
        name: `${known.indexOf(color) + 1}番目の色`,
        color,
        has: (look) => look.materials[materials[0]!]?.color === color,
        put: (look) => ({ ...look, materials: { ...look.materials, ...set(color) } }),
      }))
  }
  const slot = (id: keyof typeof SHOWN, none = false): Choice[] => {
    const all = wardrobe.slots.find((slot) => slot.id === id)?.parts ?? []
    const put = (part: string | null) => (look: Look) => ({ ...look, parts: { ...look.parts, [id]: part } })
    const found = SHOWN[id].split(' ').flatMap((name) => all.filter((part) => part.id === `${id}-${name}`))
    return [
      ...(none ? [{ id: 'none', name: 'なし', has: (look: Look) => !look.parts[id], put: put(null) }] : []),
      ...found.map(({ id: picture, name, part }) => ({
        id: picture,
        name: name.replace(/（.*）/, ''),
        picture,
        has: (look: Look) => look.parts[id] === part,
        put: put(part),
      })),
    ]
  }
  const wear = (slot: string): Choice[] => {
    const assets = wardrobe.wear.slots.find(({ id }) => id === slot)?.assets ?? []
    const bare = (look: Look) => Object.fromEntries(Object.entries(look.accessories ?? {}).filter(([id]) => id !== slot))
    return [
      { id: 'none', name: 'なし', has: (look) => !look.accessories?.[slot], put: (look) => ({ ...look, accessories: bare(look) }) },
      ...assets.map(({ id, name }) => ({
        id,
        name,
        picture: id,
        has: (look: Look) => look.accessories?.[slot]?.asset === id,
        put: (look: Look) => ({
          ...look,
          accessories: { ...bare(look), [slot]: { asset: id, ...(slot === 'eyewear' && !id.startsWith('star') ? { materials: DARK } : {}) } },
        }),
      })),
    ]
  }
  return [
    { id: 'skin', name: '肌', ask: '肌の色は？', choices: colors(SKIN, ['skin']) },
    { id: 'hair', name: '髪型', ask: '髪型は？', choices: slot('hair') },
    { id: 'hairColor', name: '髪の色', ask: '髪の色は？', choices: colors(HAIR_COLORS, ['hair', 'brow']) },
    { id: 'eyes', name: '目', ask: '目は？', choices: slot('eyes') },
    { id: 'mouth', name: '口', ask: '口は？', choices: slot('mouth') },
    { id: 'cheeks', name: 'ほお', ask: 'ほおは？', choices: slot('cheeks', true) },
    { id: 'glasses', name: 'めがね', ask: 'めがねは？', choices: wear('eyewear') },
    { id: 'headwear', name: '帽子', ask: '帽子は？', choices: wear('headwear'), note: noteOf(wardrobe, 'headwear'), isSeldom: true },
    { id: 'neckwear', name: '首', ask: '首には？', choices: wear('neckwear'), note: noteOf(wardrobe, 'neckwear'), isSeldom: true },
  ]
}

export const surprise = (parts: Part[], look: Look): Look =>
  parts.reduce((look, { choices, isSeldom }) => {
    const at = isSeldom && Math.random() > 0.25 ? 0 : Math.floor(Math.random() * choices.length)
    return choices[at]?.put(look) ?? look
  }, look)
