import { useAction } from './host.ts'
import { Problem, Row, Rows, Toggle } from './ui.tsx'

interface SwitchProps {
  label: string
  hint?: string
  on: boolean
  change: (on: boolean) => Promise<void>
}

export const Switch = (props: SwitchProps) => (
  <Rows>
    <SwitchRow {...props} />
  </Rows>
)

export function SwitchRow({ label, hint, on, change }: SwitchProps) {
  const { busy, error, run } = useAction()
  return (
    <div className="space-y-3">
      <Row title={label} hint={hint}>
        <Toggle on={on} aria-label={label} disabled={busy} onClick={() => run(() => change(!on))} />
      </Row>
      <Problem text={error} />
    </div>
  )
}
