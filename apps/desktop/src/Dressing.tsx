import type { Accessory, Look, State } from '@anone/contracts'
import { useEffect, useState } from 'react'
import type { Room } from './home/room.ts'
import { type Wardrobe, host, useAction } from './host.ts'
import { type Part, type Paints, hasNews, noteOf } from './setup/looks.ts'
import { Big, Foot, Heading, Middle, Note, Soft, Strong, Up } from './setup/pieces.tsx'
import { Problem, Tabs } from './ui.tsx'

/** What the look says about every slot, also when it is the first one. A later app may have other first parts. */
export function complete(wardrobe: Wardrobe, look: Look | null): Look {
  const first = Object.fromEntries(wardrobe.slots.map((slot) => [slot.id, slot.first]))
  return {
    version: 2,
    characterId: wardrobe.characterId,
    parts: { ...first, ...look?.parts },
    morphs: look?.morphs ?? {},
    materials: look?.materials ?? {},
    accessories: look?.accessories ?? {},
  }
}

const idOf = (part: string | null | undefined) => part?.split('@')[0]
const pick = <T,>(from: readonly T[]) => from[Math.floor(Math.random() * from.length)]!

export function surprise(wardrobe: Wardrobe): Look {
  // The same swatches, such as those of hair and brows, give the same color.
  const chosen = new Map<string, string>()
  const colorFor = (swatches: string[]) => {
    const key = swatches.join()
    if (!chosen.has(key)) chosen.set(key, pick(swatches))
    return chosen.get(key)!
  }
  return {
    version: 2,
    characterId: wardrobe.characterId,
    parts: Object.fromEntries(
      wardrobe.slots.map(({ id, parts, required }) => [id, pick([...parts.map((p) => p.part), ...(required ? [] : [null])])]),
    ),
    morphs: pick(wardrobe.faces).morphs,
    materials: Object.fromEntries(wardrobe.colors.map(({ id, swatches }) => [id, { color: colorFor(swatches) }])),
    // Most of them wear one thing or nothing, so that the face stays the main thing.
    accessories: Object.fromEntries(
      wardrobe.wear.slots.filter(({ assets }) => assets.length > 0 && Math.random() < 0.25).map(({ id, assets }) => [id, { asset: pick(assets).id }]),
    ),
  }
}

/** Everything there is, one thing after the other, as on the first day. */
export function partsOf(wardrobe: Wardrobe): Part[] {
  const colorsOf = (slot: string | null) => wardrobe.colors.filter((color) => color.slot === slot)
  const paint = (materials: string[], color: string) => (look: Look): Look => ({
    ...look,
    materials: { ...look.materials, ...Object.fromEntries(materials.map((id) => [id, { color }])) },
  })
  const swatchesOf = ({ id, name, swatches }: Wardrobe['colors'][number]): Paints => ({
    name,
    swatches,
    now: (look) => look.materials[id]?.color,
    put: (color) => paint([id], color),
  })
  /** A color that one chooses by itself. */
  const colors = (id: string, name: string, ask: string, materials: string[]): Part => {
    const swatches = wardrobe.colors.find((color) => color.id === materials[0])?.swatches ?? []
    const choices = swatches.map((color, i) => ({
      id: color,
      name: `${i + 1}番目の色`,
      color,
      has: (look: Look) => look.materials[materials[0]!]?.color === color,
      put: paint(materials, color),
    }))
    return { id, name, ask, choices }
  }
  const slots = wardrobe.slots.flatMap(({ id, name, parts, required }): Part[] => {
    const put = (part: string | null) => (look: Look): Look => ({ ...look, parts: { ...look.parts, [id]: part } })
    const none = { id: 'none', name: 'なし', has: (look: Look) => !look.parts[id], put: put(null) }
    const choices = [
      ...(required ? [] : [none]),
      ...parts.map((one) => ({ id: one.id, name: one.name, picture: one.id, has: (look: Look) => idOf(look.parts[id]) === one.id, put: put(one.part) })),
    ]
    if (id !== 'hair') return [{ id, name, ask: `${name}は？`, choices, paints: colorsOf(id).map(swatchesOf) }]
    return [{ id, name: '髪型', ask: '髪型は？', choices }, colors('hairColor', '髪の色', '髪の色は？', ['hair', 'brow'])]
  })
  const faces: Part = {
    id: 'face',
    name: '顔',
    ask: '顔の形は？',
    choices: wardrobe.faces.map(({ name, morphs }) => ({
      id: name,
      name,
      has: (look) => JSON.stringify(morphs) === JSON.stringify(look.morphs),
      put: (look) => ({ ...look, morphs }),
    })),
  }
  const wear = wardrobe.wear.slots
    .filter(({ assets }) => assets.length > 0)
    .map(({ id, name, assets }): Part => {
      const put = (accessory: Accessory | null) => (look: Look): Look => {
        const { [id]: _, ...others } = look.accessories ?? {}
        return { ...look, accessories: accessory ? { ...others, [id]: accessory } : others }
      }
      const { material, swatches } = wardrobe.wear
      return {
        id,
        name,
        ask: id === 'eyewear' ? `${name}は？` : `${name}には？`,
        note: noteOf(wardrobe, id),
        choices: [
          { id: 'none', name: 'なし', has: (look) => !look.accessories?.[id], put: put(null) },
          // The same one again has its own color back.
          ...assets.map((one) => ({ id: one.id, name: one.name, picture: one.id, isNew: one.isNew, has: (look: Look) => look.accessories?.[id]?.asset === one.id, put: put({ asset: one.id }) })),
        ],
        paints: [
          {
            name,
            swatches,
            isOff: (look) => !look.accessories?.[id],
            now: (look) => look.accessories?.[id]?.materials?.[material]?.color,
            put: (color) => (look) => {
              const worn = look.accessories?.[id]
              return worn ? put({ asset: worn.asset, materials: { [material]: { color } } })(look) : look
            },
          },
        ],
      }
    })
  return [colors('skin', '肌', '肌の色は？', ['skin']), ...slots, faces, ...wear]
}

/** Its look with that thing on it. */
export const trying = (wardrobe: Wardrobe, look: Look | null, thing: string | null) =>
  partsOf(wardrobe)
    .flatMap((part) => part.choices)
    .find((choice) => choice.id === thing)
    ?.put(complete(wardrobe, look)) ?? complete(wardrobe, look)

interface DressingProps {
  wardrobe: Wardrobe
  me: State['me']
  room: Room
  /** A thing to begin with. */
  tries: string | null
  /** Shows the look on the mascot beside it. */
  wear: (look: Look) => void
  /** Whether it stands in the middle, to be looked at once more. */
  isLast: boolean
  setLast: (isLast: boolean) => void
  done: () => void
}

/** Dresses the own mascot, as on the first day: one thing after the other, and at the end one looks at all of it. Friends see it
 * once it is saved. */
export function Dressing({ wardrobe, me, room, tries, wear, isLast, setLast, done }: DressingProps) {
  const parts = partsOf(wardrobe)
  const [look, setLook] = useState(() => trying(wardrobe, me.look, tries))
  const [at, setAt] = useState(() => Math.max(0, parts.findIndex((part) => tries && part.choices.some((choice) => choice.id === tries))))
  const [seen, setSeen] = useState<string[]>([])
  const { busy, error, run } = useAction()
  const part = parts[at]!
  // What is new stays marked for as long as one looks at it here, and no longer.
  useEffect(() => {
    if (!hasNews(part)) return
    setSeen((seen) => [...seen, part.id])
    for (const choice of part.choices) if (choice.isNew) void host.hasSeenThing(choice.id)
  }, [part.id])
  const change = (next: Look, startles = false) => {
    setLook(next)
    wear(next)
    room.wore(me.mascotId, performance.now() / 1000, startles)
  }
  const save = async () => {
    if (!(await run(() => host.setLook(me.mascotId, look)))) return
    room.cheer(me.mascotId, performance.now() / 1000)
    done()
  }
  const finish = () => {
    setLast(true)
    room.spin(me.mascotId, performance.now() / 1000 + 0.5)
  }

  if (isLast) {
    return (
      <Middle top={392}>
        <Heading size={48}>これでいい？</Heading>
        <div className="mt-7.5 flex gap-3">
          <Big soft disabled={busy} onClick={() => setLast(false)}>
            もう少し直す
          </Big>
          <Big disabled={busy} onClick={save}>
            これでいい
          </Big>
        </div>
        <div className="mt-4">
          <Problem text={error} />
        </div>
      </Middle>
    )
  }
  return (
    <>
      <div className="absolute inset-x-0 top-11.5 z-4">
        <Tabs name="どこを選ぶか" all={parts.map((part) => ({ id: part.id, name: part.name, isNew: hasNews(part) && !seen.includes(part.id) }))} now={part.id} choose={(id) => setAt(parts.findIndex((part) => part.id === id))} />
      </div>
      <div key={part.id} className="absolute top-28 bottom-24 left-104 w-112 overflow-y-auto px-2 pt-3 pb-4">
        <Up>
          <Heading size={36}>{part.ask}</Heading>
          {part.note && <Note>{part.note(look)}</Note>}
        </Up>
        {part.paints?.map((paints) => (
          // It keeps its place while there is nothing to color, so that what is below does not jump.
          <div key={paints.name} className={`mt-4 ${paints.isOff?.(look) ? 'invisible' : ''}`}>
            <Swatches name={paints.name} swatches={paints.swatches} chosen={paints.now(look)} choose={(color) => change(paints.put(color)(look))} />
          </div>
        ))}
        <div className="setup-tiles mt-5 grid grid-cols-4 gap-2.5">
          {part.choices.map((choice) => (
            <Choice
              key={choice.id}
              name={choice.name}
              color={choice.color}
              isNew={choice.isNew}
              picture={choice.picture && `${import.meta.env.BASE_URL}parts/${choice.picture}.png`}
              chosen={choice.has(look)}
              choose={() => change(choice.put(look), part.id === 'hair')}
            />
          ))}
        </div>
      </div>
      <Foot>
        <Soft onClick={done}>やめる</Soft>
        <div className="flex gap-2.5">
          <Soft onClick={() => change(surprise(wardrobe), true)}>おまかせ</Soft>
          {at + 1 < parts.length && <Soft onClick={() => setAt(at + 1)}>つぎへ</Soft>}
          <Strong onClick={finish}>これにする</Strong>
        </div>
      </Foot>
    </>
  )
}

interface SwatchesProps {
  name: string
  swatches: string[]
  chosen: string | undefined
  choose: (color: string) => void
}

const Swatches = ({ name, swatches, chosen, choose }: SwatchesProps) => (
  <div role="group" aria-label={`${name}の色`} className="flex flex-wrap gap-2.5">
    {swatches.map((color) => (
      <button
        key={color}
        type="button"
        aria-label={color}
        aria-pressed={chosen === color}
        className="size-9 rounded-full transition-transform hover:scale-110 motion-reduce:transition-none inset-ring inset-ring-ink/15 ring-offset-2 ring-offset-paper aria-pressed:ring-2 aria-pressed:ring-ink"
        style={{ background: color }}
        onClick={() => choose(color)}
      />
    ))}
  </div>
)

interface ChoiceProps {
  name: string
  picture?: string
  color?: string
  isNew?: boolean
  chosen: boolean
  choose: () => void
}

export const Choice = ({ name, picture, color, isNew, chosen, choose }: ChoiceProps) => (
  <button
    type="button"
    aria-pressed={chosen}
    aria-label={isNew ? `${name}（新しい）` : name}
    title={name}
    className={`relative flex items-center justify-center rounded-[18px] bg-field p-1.5 text-[15px] font-semibold transition duration-200 hover:-translate-y-0.5 active:scale-94 aria-pressed:bg-own motion-reduce:transition-none ${picture || color ? 'min-h-25' : 'min-h-15'}`}
    onClick={choose}
  >
    {isNew && <span className="absolute -top-1.5 -right-1.5 rounded-full bg-cross px-2 py-0.5 text-[11px] text-paper">新しい</span>}
    {picture ? (
      <img src={picture} alt="" width={84} height={84} loading="lazy" className="rounded-xl" />
    ) : color ? (
      <span className="size-15 rounded-full inset-ring inset-ring-ink/15" style={{ background: color }} />
    ) : (
      name
    )}
  </button>
)
