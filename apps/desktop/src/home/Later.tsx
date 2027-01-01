import type { State } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { type Offer, type Watching, host } from '../host.ts'
import { Button, Link, Row } from '../ui.tsx'

/** Whether this has not been said yet. From now on it has been. */
export function useOnce(mascotId: string | undefined) {
  const [isFirst, setFirst] = useState(false)
  useEffect(() => {
    if (!mascotId) return
    const key = `later-${mascotId}`
    if (localStorage.getItem(key)) return
    setFirst(true)
    localStorage.setItem(key, 'said')
  }, [mascotId])
  return { isFirst, close: () => setFirst(false) }
}

interface LaterProps {
  state: State
  offers: Offer[] | null
  /** See ExtensionView.tsx. */
  lacksExtension: boolean
  close: () => void
  settings: () => void
  friends: () => void
}

/** What was passed over on the first day, each with the place where it can still be done. */
export function Later({ state, offers, lacksExtension, close, settings, friends }: LaterProps) {
  const [watching, setWatching] = useState<Watching | null>(null)
  useEffect(() => void host.watching().then(setWatching, () => {}), [])
  const words = offers?.filter((offer) => offer.job === 'words') ?? []
  const left = [
    lacksExtension ? { title: 'GNOMEの拡張機能', hint: 'ほかの窓に乗れるようになります', does: '入れる', go: settings } : null,
    words.length > 0 && !words.some((offer) => offer.inUse || offer.getting !== null || offer.waits)
      ? { title: '言語モデル', hint: '会話に合わせて返事ができるようになります', does: 'インストール', go: settings }
      : null,
    state.friends.length === 0 ? { title: '友達', hint: '友達のおうちに遊びに行けます', does: '追加する', go: friends } : null,
    watching?.possible && !watching.apps.some((app) => app.allowed)
      ? { title: '見てもいいアプリ', hint: 'たまに見て、日記に書いたり、話題にしたりします', does: '選ぶ', go: settings }
      : null,
  ].filter((one) => one !== null)
  if (!left.length) return null
  return (
    <section data-panel className="setup-up rounded-[20px] bg-panel px-5 py-2">
      <header className="flex items-center justify-between pt-1">
        <h2 className="font-bold">あとで決めること</h2>
        <Link onClick={close}>とじる</Link>
      </header>
      <div className="divide-y divide-line *:py-3">
        {left.map(({ title, hint, does, go }) => (
          <Row key={title} title={title} hint={hint}>
            <Button onClick={go}>{does}</Button>
          </Row>
        ))}
      </div>
    </section>
  )
}
