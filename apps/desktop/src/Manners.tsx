import { useEffect, useState } from 'react'
import { type Manner, host, useAction } from './host.ts'
import { Problem } from './ui.tsx'

const NAMES: Record<Manner['id'], string> = {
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
    <fieldset className="space-y-1 rounded-xl bg-panel p-4" disabled={busy}>
      <legend className="sr-only">{name}の話し方</legend>
      {manners.map(({ id, sample, chosen }) => (
        <label key={id} className="flex min-h-10 items-center gap-2">
          <input type="radio" name="manner" className="size-4 accent-ink" checked={chosen} onChange={() => choose(id)} />
          <span>
            <span className="font-medium">{NAMES[id]}</span>
            <span className="block text-sm">「{sample}」</span>
          </span>
        </label>
      ))}
      <p className="text-sm">次のひとことから変わります。</p>
      <Problem text={error} />
    </fieldset>
  )
}
