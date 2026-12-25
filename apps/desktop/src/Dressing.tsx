import type { Look, State } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { type Wardrobe, host, useAction } from './host.ts'
import { Button, Problem } from './ui.tsx'

const FACE = 'face'

/** What the look says about every slot, also when it is the first one. A later app may have other first parts. */
function complete(wardrobe: Wardrobe, look: Look | null): Look {
  const first = Object.fromEntries(wardrobe.slots.map((slot) => [slot.id, slot.first]))
  return {
    version: 2,
    characterId: wardrobe.characterId,
    parts: { ...first, ...look?.parts },
    morphs: look?.morphs ?? {},
    materials: look?.materials ?? {},
  }
}

const idOf = (part: string | null | undefined) => part?.split('@')[0]
const pick = <T,>(from: readonly T[]) => from[Math.floor(Math.random() * from.length)]!

function surprise(wardrobe: Wardrobe): Look {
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
  }
}

/** Dresses the own mascot. The one on the desktop tries it on, and friends see it once it is saved. */
export function Dressing({ wardrobe, me, done }: { wardrobe: Wardrobe; me: State['me']; done: () => void }) {
  const [look, setLook] = useState(() => complete(wardrobe, me.look))
  const [tab, setTab] = useState(wardrobe.slots[0]?.id ?? FACE)
  const { busy, error, run } = useAction()
  useEffect(() => void host.tryOn(look), [look])
  useEffect(() => () => void host.tryOn(null), [])

  const slot = wardrobe.slots.find((s) => s.id === tab)
  const colors = wardrobe.colors.filter((color) => (color.slot ?? FACE) === tab)
  return (
    <div className="space-y-6">
      <div role="tablist" className="sticky top-0 z-10 -mt-3 mb-3 flex flex-wrap gap-2 bg-paper py-3">
        {[...wardrobe.slots, { id: FACE, name: '顔' }].map(({ id, name }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className="min-h-9 rounded-full border-2 border-ink px-4 text-sm font-bold aria-selected:bg-ink aria-selected:text-paper"
            onClick={() => setTab(id)}
          >
            {name}
          </button>
        ))}
      </div>

      {colors.map(({ id, name, swatches }) => (
        <div key={id} role="group" aria-label={`${name}の色`} className="flex flex-wrap gap-2">
          {swatches.map((color) => (
            <button
              key={color}
              type="button"
              aria-label={color}
              aria-pressed={look.materials[id]?.color === color}
              className="size-8 rounded-full border-2 border-ink aria-pressed:ring-4 aria-pressed:ring-own"
              style={{ background: color }}
              onClick={() => setLook({ ...look, materials: { ...look.materials, [id]: { color } } })}
            />
          ))}
        </div>
      ))}

      <div className="grid grid-cols-[repeat(auto-fill,minmax(88px,1fr))] gap-2">
        {slot && !slot.required && (
          <Choice name="なし" chosen={!look.parts[slot.id]} choose={() => setLook({ ...look, parts: { ...look.parts, [slot.id]: null } })} />
        )}
        {slot?.parts.map(({ id, part, name }) => (
          <Choice
            key={id}
            name={name}
            picture={`${import.meta.env.BASE_URL}parts/${id}.png`}
            chosen={idOf(look.parts[slot.id]) === id}
            choose={() => setLook({ ...look, parts: { ...look.parts, [slot.id]: part } })}
          />
        ))}
        {tab === FACE &&
          wardrobe.faces.map(({ name, morphs }) => (
            <Choice
              key={name}
              name={name}
              chosen={JSON.stringify(morphs) === JSON.stringify(look.morphs)}
              choose={() => setLook({ ...look, morphs })}
            />
          ))}
      </div>

      <Problem text={error} />
      <div className="sticky bottom-0 -mx-8 -mb-8 flex flex-wrap gap-2 border-t-2 border-ink bg-paper px-8 py-4">
        <Button primary disabled={busy} onClick={async () => (await run(() => host.setLook(me.mascotId, look))) && done()}>
          これにする
        </Button>
        <Button onClick={() => setLook(surprise(wardrobe))}>おまかせ</Button>
        <Button className="ml-auto" disabled={busy} onClick={done}>
          やめる
        </Button>
      </div>
    </div>
  )
}

interface ChoiceProps {
  name: string
  picture?: string
  chosen: boolean
  choose: () => void
}

const Choice = ({ name, picture, chosen, choose }: ChoiceProps) => (
  <button
    type="button"
    aria-pressed={chosen}
    className="flex min-h-11 flex-col items-center justify-center gap-1 rounded-xl border-2 border-ink/15 p-1.5 text-xs font-bold hover:border-ink aria-pressed:border-ink aria-pressed:bg-chosen"
    onClick={choose}
  >
    {picture && <img src={picture} alt="" width={72} height={72} loading="lazy" />}
    {name}
  </button>
)
