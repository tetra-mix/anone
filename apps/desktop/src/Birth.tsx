import type { Look } from '@anone/contracts'
import { useEffect, useState } from 'react'
import { Choice, Choices, complete, sameLook, surprise } from './Dressing.tsx'
import candidates from './candidates.json'
import { type Newborn, type Wardrobe, host, useAction } from './host.ts'
import { Button, Field, Footer, Guests, Page, Problem } from './ui.tsx'

const CANDIDATES = candidates as unknown as { id: string; look: Look }[]

/** From the invite to the first words. The mascot itself is on the desktop, and here is only what the person does. */
export function Birth({ newborn, unreadable }: { newborn: Newborn | null; unreadable: boolean }) {
  const [wardrobe, setWardrobe] = useState<Wardrobe | null>()
  const [chosen, setChosen] = useState(false)
  useEffect(() => void host.wardrobe().then(setWardrobe, () => setWardrobe(null)), [])
  if (!newborn) return <Code unreadable={unreadable} />
  if (newborn.awake) return <Introduce newborn={newborn} />
  if (wardrobe === undefined) return <Page>{null}</Page>
  // Without Ambit there is nothing to choose.
  if (wardrobe && !chosen) return <Make wardrobe={wardrobe} look={newborn.look} done={() => setChosen(true)} />
  return <Call back={wardrobe ? () => setChosen(false) : null} />
}

function CodeForm({ button, primary }: { button: string; primary?: boolean }) {
  const [code, setCode] = useState('')
  const { busy, error, run } = useAction()
  return (
    <form
      className="space-y-5"
      onSubmit={(e) => {
        e.preventDefault()
        void run(() => host.bring(code))
      }}
    >
      <Field
        label="招待コード"
        hint="くれた人と友達になります"
        required
        maxLength={200}
        autoComplete="off"
        value={code}
        onChange={(e) => setCode(e.target.value)}
      />
      <Guests />
      <Problem text={error} />
      <Button primary={primary} type="submit" disabled={busy}>
        {button}
      </Button>
    </form>
  )
}

/** Whoever starts anew here while the sign-in only could not be read would lose their mascot. */
function Unreadable() {
  const { busy, run } = useAction()
  return (
    <div className="space-y-3">
      <Problem text="前の登録があるか、確かめられませんでした。もう子がいるなら、読み直してください。" />
      <Button disabled={busy} onClick={() => run(host.readAgain)}>
        読み直す
      </Button>
    </div>
  )
}

export const Code = ({ unreadable }: { unreadable?: boolean }) => (
  <Page title="はじめまして">
    {unreadable && <Unreadable />}
    <CodeForm primary button="つぎへ" />
  </Page>
)

export function Make({ wardrobe, look, done }: { wardrobe: Wardrobe; look: Look | null; done: () => void }) {
  const [now, setNow] = useState(() => complete(wardrobe, look ?? CANDIDATES[Math.floor(Math.random() * CANDIDATES.length)]!.look))
  useEffect(() => void host.dressNewborn(now), [now])
  return (
    <Page title="どんな子？">
      <div className="space-y-6">
        <Choices
          wardrobe={wardrobe}
          look={now}
          setLook={setNow}
          first={{
            name: '候補',
            content: CANDIDATES.map(({ id, look }, i) => (
              <Choice
                key={id}
                name={`${i + 1}人目`}
                picture={`${import.meta.env.BASE_URL}candidates/${id}.png`}
                hideName
                chosen={sameLook(complete(wardrobe, look), now)}
                choose={() => setNow(complete(wardrobe, look))}
              />
            )),
          }}
        />
        <Footer>
          <Button primary onClick={done}>
            この子にする
          </Button>
          <Button onClick={() => setNow(surprise(wardrobe))}>おまかせ</Button>
        </Footer>
      </div>
    </Page>
  )
}

export function Call({ back }: { back: (() => void) | null }) {
  const [name, setName] = useState('')
  const { busy, error, run } = useAction()
  return (
    <Page title="名前を呼ぼう">
      <form
        className="space-y-5"
        onSubmit={(e) => {
          e.preventDefault()
          void run(() => host.callNewborn(name))
        }}
      >
        <Field label="この子の名前" hint="呼ぶと目を覚まします" required maxLength={24} value={name} onChange={(e) => setName(e.target.value)} />
        <Problem text={error} />
        <div className="flex gap-2">
          <Button primary type="submit" disabled={busy}>
            呼ぶ
          </Button>
          {back && (
            <Button className="ml-auto" onClick={back}>
              見た目に戻る
            </Button>
          )}
        </div>
      </form>
    </Page>
  )
}

export function Introduce({ newborn }: { newborn: Newborn }) {
  const [name, setName] = useState('')
  const { busy, error, code, run } = useAction()
  // The code has run out or was used since. With a new one, everything else is as it was.
  const [failed, setFailed] = useState<string | null>(null)
  const needsCode = failed === newborn.code
  if (code === 'BAD_CODE' && failed === null) setFailed(newborn.code)
  return (
    <Page title={newborn.name}>
      {needsCode ? (
        <>
          <Problem text="招待コードが使えなくなりました" />
          <CodeForm primary button="入れ直す" />
        </>
      ) : (
        <form
          className="space-y-5"
          onSubmit={(e) => {
            e.preventDefault()
            setFailed(null)
            void run(() => host.moveIn(name))
          }}
        >
          <p className="font-medium">「だれ？」と聞いています</p>
          <Field label="あなたの名前" hint="友達に見えます" required maxLength={24} value={name} onChange={(e) => setName(e.target.value)} />
          <Problem text={code === 'BAD_CODE' ? null : error} />
          <Button primary type="submit" disabled={busy}>
            こたえる
          </Button>
        </form>
      )}
    </Page>
  )
}
