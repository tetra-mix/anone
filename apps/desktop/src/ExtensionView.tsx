import { useEffect, useState } from 'react'
import { type Extension, host, useAction } from './host.ts'
import { Button, Problem, Row, Rows } from './ui.tsx'

/** Whether GNOME lacks what the mascot needs there. None: it does not, or this is another desktop. */
export function useExtension() {
  const [extension, setExtension] = useState<Extension | null>(null)
  useEffect(() => void host.extension().then(setExtension, () => {}), [])
  return { extension, install: () => host.installExtension().then(setExtension) }
}

/** GNOME lets nobody but its extensions put a window somewhere. */
export function ExtensionView({ name, extension, install }: { name: string; extension: Extension; install: () => Promise<void> }) {
  const { busy, error, run } = useAction()
  const hint = {
    missing: `入れると、${name}がほかの窓に乗ったり、画面の下の端まで降りたりできます。`,
    waits: '入れました。一度ログアウトして、ログインし直すと使えます。',
  }[extension]
  return (
    <Rows>
      <div className="space-y-3">
        <Row title="GNOMEの拡張機能" hint={hint}>
          {extension === 'missing' && (
            <Button disabled={busy} onClick={() => run(install)}>
              入れる
            </Button>
          )}
        </Row>
        <Problem text={error} />
      </div>
    </Rows>
  )
}
