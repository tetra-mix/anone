import { useEffect, useState } from 'react'
import { type Chattiness, host, useAction } from './host.ts'
import { Problem } from './ui.tsx'

export const AMOUNTS: { id: Chattiness; name: string; means: string }[] = [
  { id: 'chatty', name: 'おしゃべり', means: 'よく話しかけます。' },
  { id: 'usual', name: 'ふつう', means: 'ときどき話しかけます。' },
  { id: 'quiet', name: 'もの静か', means: 'たまに話しかけます。' },
]

/** How often the own mascot begins to talk. */
export function Chattinesses({ name }: { name: string }) {
  const [chosen, setChosen] = useState<Chattiness | null>(null)
  const { busy, error, run } = useAction()
  useEffect(() => void host.chattiness().then(setChosen, () => {}), [])
  const choose = (id: Chattiness) =>
    run(async () => {
      await host.setChattiness(id)
      setChosen(id)
    })
  return (
    <>
      <fieldset data-panel className="divide-y divide-line rounded-[20px] bg-panel px-5" disabled={busy || chosen === null}>
        <legend className="sr-only">{name}が話しかける頻度</legend>
        {AMOUNTS.map(({ id, name, means }) => (
          <label key={id} className="flex items-center justify-between gap-4 py-3">
            <span className="min-w-0">
              <span className="block font-semibold">{name}</span>
              <span className="mt-0.5 block text-[13px] text-sub">{means}</span>
            </span>
            <input type="radio" name="chattiness" className="size-5 shrink-0 accent-ink" checked={id === chosen} onChange={() => choose(id)} />
          </label>
        ))}
      </fieldset>
      <Problem text={error} />
    </>
  )
}
