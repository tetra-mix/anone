// The models that one can get, and what one should know before that.
import { type Offer, FAILED, host, mb, useAction } from './host.ts'
import { Button, Problem, Row, Rows } from './ui.tsx'

/** What finds the words. Without one of them, they are taken from a list. `isBusy`: one of all the models is coming already. */
export function Offers({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  const used = offers.find((offer) => offer.inUse)
  return (
    <>
      <p className="px-1 text-sm text-sub">
        {used
          ? `${used.name}が、このPCの中で返事を作ります。`
          : 'インストールすると、会話に合わせて返事ができるようになります。返事は、このPCの中で作ります。'}
        話したことは、モデルの開発元には届きません。
      </p>
      <OfferRows offers={offers} isBusy={isBusy} />
    </>
  )
}

/** What finds a memory by what it means. Without it, only the same letters count. */
export function Readers({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  return (
    <>
      <p className="px-1 text-sm text-sub">
        {offers.some((offer) => offer.inUse)
          ? '言い方が違っても、前のことを思い出せます。'
          : 'インストールすると、言い方が違っても、前のことを思い出せるようになります。'}
        このPCの中だけで動き、画面の文字を読むときにも使います。
      </p>
      <OfferRows offers={offers} isBusy={isBusy} />
    </>
  )
}

function OfferRows({ offers, isBusy }: { offers: Offer[]; isBusy: boolean }) {
  const used = offers.find((offer) => offer.inUse)
  return (
    <Rows>
      {offers.map((offer) => (
        <OfferRow key={offer.id} offer={offer} get={used ? '切り替える' : 'インストール'} primary={!used} waits={isBusy} />
      ))}
    </Rows>
  )
}

/** The license in its own words. The address in it, or else its name, opens it. */
export function Terms({ offer }: { offer: Offer }) {
  const { error, run } = useAction()
  const address = offer.termsPage.replace('https://', '')
  const before = offer.terms.endsWith(address) ? offer.terms.slice(0, -address.length) : ''
  return (
    <>
      <p lang="en" className="break-words select-text">
        {before}
        <button type="button" className="underline underline-offset-2 hover:text-ink" onClick={() => run(() => host.openTerms(offer.id))}>
          {offer.terms.slice(before.length)}
        </button>
      </p>
      <Problem text={error} />
    </>
  )
}

/** One model, with all that the person should know before they get it. */
export function OfferRow({ offer, get, primary, waits }: { offer: Offer; get: string; primary: boolean; waits: boolean }) {
  const { busy, error, run } = useAction()
  return (
    <div className="space-y-3">
      <Row title={offer.name} hint={`${offer.madeBy}・約${mb(offer.bytes)}`}>
        {offer.getting !== null ? (
          <Button onClick={() => run(host.stopOffer)}>中止</Button>
        ) : offer.inUse ? (
          <Button disabled={busy} onClick={() => run(() => host.removeOffer(offer.id))}>
            削除
          </Button>
        ) : (
          <Button primary={primary} disabled={busy || waits} onClick={() => run(() => host.getOffer(offer.id))}>
            {get}
          </Button>
        )}
      </Row>
      {offer.getting !== null && (
        <div
          role="progressbar"
          aria-label={`${offer.name}をインストールしています`}
          aria-valuenow={Math.floor((offer.getting / offer.bytes) * 100)}
          className="h-2.5 overflow-hidden rounded-full bg-line"
        >
          <div className="h-full rounded-full bg-ink transition-[width]" style={{ width: `${(offer.getting / offer.bytes) * 100}%` }} />
        </div>
      )}
      <div className="text-xs text-sub">
        <Terms offer={offer} />
      </div>
      <Problem text={offer.failed && FAILED[offer.failed]} />
      <Problem text={error} />
    </div>
  )
}
