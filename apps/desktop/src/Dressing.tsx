import type { Accessory, Look, State } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { type Wardrobe, host, useAction } from './host.ts'
import { Button, Footer, Problem } from './ui.tsx'

const FACE = 'face'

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

/** In whatever order they name things. */
const inOrder = (look: Look) => JSON.stringify([look.parts, look.morphs, look.materials, look.accessories ?? {}].map((all) => Object.entries(all).sort()))
export const sameLook = (a: Look, b: Look) => inOrder(a) === inOrder(b)

/** Dresses the own mascot. The one on the desktop tries it on, and friends see it once it is saved. */
export function Dressing({ wardrobe, me, done }: { wardrobe: Wardrobe; me: State['me']; done: () => void }) {
  const [look, setLook] = useState(() => complete(wardrobe, me.look))
  const { busy, error, run } = useAction()
  useEffect(() => void host.tryOn(look), [look])
  useEffect(() => () => void host.tryOn(null), [])
  return (
    <div className="space-y-6">
      <Choices wardrobe={wardrobe} look={look} setLook={setLook} />
      <Problem text={error} />
      <Footer>
        <Button primary disabled={busy} onClick={async () => (await run(() => host.setLook(me.mascotId, look))) && done()}>
          これにする
        </Button>
        <Button onClick={() => setLook(surprise(wardrobe))}>おまかせ</Button>
        <Button className="ml-auto" disabled={busy} onClick={done}>
          やめる
        </Button>
      </Footer>
    </div>
  )
}

const FIRST = 'first'

interface ChoicesProps {
  wardrobe: Wardrobe
  look: Look
  setLook: (look: Look) => void
  /** What there is to choose from before all of the parts. */
  first?: { name: string; content: React.ReactNode }
}

export function Choices({ wardrobe, look, setLook, first }: ChoicesProps) {
  const tabs = [...(first ? [{ id: FIRST, name: first.name }] : []), ...wardrobe.slots, { id: FACE, name: '顔' }, ...wardrobe.wear.slots.filter((s) => s.assets.length > 0)]
  const [tab, setTab] = useState(tabs[0]!.id)
  const slot = wardrobe.slots.find((s) => s.id === tab)
  const colors = wardrobe.colors.filter((color) => (color.slot ?? FACE) === tab)
  const wearSlot = wardrobe.wear.slots.find((s) => s.id === tab)
  const worn = wearSlot && look.accessories?.[wearSlot.id]
  const wear = (accessory: Accessory | null) => {
    const { [wearSlot!.id]: _, ...others } = look.accessories ?? {}
    setLook({ ...look, accessories: accessory ? { ...others, [wearSlot!.id]: accessory } : others })
  }
  return (
    <>
      <div role="tablist" className="sticky top-0 z-10 -mt-3 mb-3 flex flex-wrap gap-1 bg-paper py-3">
        {tabs.map(({ id, name }) => (
          <button
            key={id}
            type="button"
            role="tab"
            aria-selected={tab === id}
            className="min-h-9 rounded-lg px-3 text-sm font-medium hover:bg-ink/8 aria-selected:bg-ink aria-selected:text-paper"
            onClick={() => setTab(id)}
          >
            {name}
          </button>
        ))}
      </div>

      {colors.map(({ id, name, swatches }) => (
        <Swatches
          key={id}
          name={name}
          swatches={swatches}
          chosen={look.materials[id]?.color}
          choose={(color) => setLook({ ...look, materials: { ...look.materials, [id]: { color } } })}
        />
      ))}
      {wearSlot && (
        // It keeps its place while there is nothing to color, so that what is below does not jump.
        <div className={worn ? '' : 'invisible'}>
          <Swatches
            name={wearSlot.name}
            swatches={wardrobe.wear.swatches}
            chosen={worn?.materials?.[wardrobe.wear.material]?.color}
            choose={(color) => worn && wear({ asset: worn.asset, materials: { [wardrobe.wear.material]: { color } } })}
          />
        </div>
      )}

      <div className="grid grid-cols-[repeat(auto-fill,minmax(88px,1fr))] gap-2">
        {tab === FIRST && first?.content}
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
        {wearSlot && <Choice name="なし" chosen={!worn} choose={() => wear(null)} />}
        {wearSlot?.assets.map(({ id, name }) => (
          <Choice
            key={id}
            name={name}
            picture={`${import.meta.env.BASE_URL}parts/${id}.png`}
            chosen={worn?.asset === id}
            // The same one again has its own color back.
            choose={() => wear({ asset: id })}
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
  <div role="group" aria-label={`${name}の色`} className="flex flex-wrap gap-2">
    {swatches.map((color) => (
      <button
        key={color}
        type="button"
        aria-label={color}
        aria-pressed={chosen === color}
        className="size-7 rounded-full inset-ring inset-ring-ink/15 ring-offset-2 ring-offset-paper aria-pressed:ring-2 aria-pressed:ring-ink"
        style={{ background: color }}
        onClick={() => choose(color)}
      />
    ))}
  </div>
)

interface ChoiceProps {
  name: string
  picture?: string
  /** The picture says it all. */
  hideName?: boolean
  chosen: boolean
  choose: () => void
}

export const Choice = ({ name, picture, hideName, chosen, choose }: ChoiceProps) => (
  <button
    type="button"
    aria-pressed={chosen}
    aria-label={name}
    className="flex min-h-11 flex-col items-center justify-center gap-1 rounded-lg bg-panel p-1.5 text-xs hover:bg-ink/10 aria-pressed:bg-own"
    onClick={choose}
  >
    {picture && <img src={picture} alt="" width={72} height={72} loading="lazy" />}
    {!hideName && name}
  </button>
)
