import { useEffect, useState } from 'react'
import { type Manner, host, useAction } from './host.ts'
import { Problem } from './ui.tsx'

export const NAMES: Record<Manner['id'], string> = {
  gentle: 'おだやか',
  lively: '元気',
  shy: '口数が少ない',
  easygoing: 'のんびり',
  blunt: 'ぶっきらぼう',
  kansai: '関西弁',
}

/** How the own mascot talks. What it says does not depend on that. */
export function Manners({ name }: { name: string }) {
  const [manners, setManners] = useState<Manner[]>([])
  const { busy, error, run } = useAction()
  useEffect(() => void host.manners().then(setManners, () => {}), [])
  const choose = (id: Manner['id']) =>
    run(async () => {
      await host.setManner(id)
      setManners((all) => all.map((one) => ({ ...one, chosen: one.id === id })))
    })
  return (
    <>
      <fieldset data-panel className="divide-y divide-line rounded-[20px] bg-panel px-5" disabled={busy}>
        <legend className="sr-only">{name}の話し方</legend>
        {manners.map(({ id, sample, chosen }) => (
          <label key={id} className="flex items-center justify-between gap-4 py-3">
            <span className="min-w-0">
              <span className="block font-semibold">{NAMES[id]}</span>
              <span className="mt-0.5 block text-[13px] text-sub">「{sample}」</span>
            </span>
            <input type="radio" name="manner" className="size-5 shrink-0 accent-ink" checked={chosen} onChange={() => choose(id)} />
          </label>
        ))}
      </fieldset>
      <p className="px-1 text-[13px] text-sub">次に話すときから変わります。</p>
      <Problem text={error} />
    </>
  )
}
