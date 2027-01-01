import type { Accessory, Look, State } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { type Wardrobe, host, useAction } from './host.ts'
import { Button, Footer, Page, Problem, Tabs } from './ui.tsx'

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
    <Page>
      <Choices wardrobe={wardrobe} look={look} setLook={setLook} />
      <Problem text={error} />
      <Footer>
        <Button disabled={busy} onClick={done}>
          やめる
        </Button>
        <Button className="ml-auto" onClick={() => setLook(surprise(wardrobe))}>
          おまかせ
        </Button>
        <Button primary disabled={busy} onClick={async () => (await run(() => host.setLook(me.mascotId, look))) && done()}>
          これにする
        </Button>
      </Footer>
    </Page>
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
      <div className="sticky top-0 z-10 -mx-4 -mt-5 bg-paper py-2">
        <Tabs name="どこを選ぶか" all={tabs} now={tab} choose={setTab} />
      </div>
      {tab !== FIRST && <h1 className="text-[30px] leading-snug font-bold tracking-[-0.01em]">{tabs.find((t) => t.id === tab)?.name}は？</h1>}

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

      <div className="grid grid-cols-[repeat(auto-fill,minmax(100px,1fr))] gap-2.5">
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
  chosen: boolean
  choose: () => void
}

export const Choice = ({ name, picture, chosen, choose }: ChoiceProps) => (
  <button
    type="button"
    aria-pressed={chosen}
    aria-label={name}
    title={name}
    className={`flex items-center justify-center rounded-[18px] bg-field p-1.5 text-[15px] font-semibold transition duration-200 hover:-translate-y-0.5 active:scale-94 aria-pressed:bg-own motion-reduce:transition-none ${picture ? 'min-h-25' : 'min-h-15'}`}
    onClick={choose}
  >
    {picture ? <img src={picture} alt="" width={84} height={84} loading="lazy" /> : name}
  </button>
)
