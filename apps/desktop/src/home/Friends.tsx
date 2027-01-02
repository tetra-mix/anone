import type { Friend, Look, State } from '@anone/contracts'
import { useEffect, useRef } from 'react'
import { AddFriend, EnterCode, Houses, InviteCode, TellsFriends, useFaces, type useInvite } from '../friends.tsx'
import { type Snapshot, host } from '../host.ts'
import { Foot, Soft, Strong } from '../setup/pieces.tsx'
import { Button } from '../ui.tsx'
import type { Room } from './room.ts'

/** What there is to see about friends. Besides these, there is a page for each of them. */
export type FriendsPage = 'houses' | 'adds' | 'tells-invite' | 'tells-enter' | 'invite' | 'enter'

/** The pages are those of the first day, this much further down, below the tabs. */
export const LOWER = 30

interface FriendsProps {
  page: FriendsPage
  go: (to: FriendsPage) => void
  open: (friend: string) => void
  snapshot: Snapshot
  state: State
  room: Room
  invites: ReturnType<typeof useInvite>
  isExplained: boolean
  explained: () => void
  lookOf: (friend: Friend) => Look | null
  /** null: that is not known. */
  online: string[] | null
}

export function Friends({ page, go, open, snapshot, state, room, invites, isExplained, explained, lookOf, online }: FriendsProps) {
  const { me, friends, visits } = state
  const list = useRef<HTMLDivElement>(null)
  const faces = useFaces(list, [page, ...friends.map((friend) => friend.userId)].join(' '))
  useEffect(() => {
    const looks = faces.flatMap(({ id, at }) => {
      const friend = friends.find((one) => one.userId === id)
      return friend ? [{ id, at, look: lookOf(friend) }] : []
    })
    room.list(page === 'houses' ? looks : [], performance.now() / 1000)
  }, [room, page, faces, friends])
  useEffect(() => () => room.list([], 0), [room])

  const first = friends.length ? 'houses' : 'adds'
  const wants = page === 'tells-invite' ? 'invite' : 'enter'
  const out = visits.find((visit) => visit.mascotId === me.mascotId && visit.state !== 'closed')
  const isHome = snapshot.here.includes(me.mascotId)

  return (
    // Below the picture, which has the faces in the list.
    <div className="absolute inset-0 z-1">
      <div key={page} className="absolute inset-x-0 bottom-0" style={{ top: LOWER }}>
        {page === 'adds' && (
          <AddFriend
            invite={() => go(isExplained ? 'invite' : 'tells-invite')}
            enter={() => go(isExplained ? 'enter' : 'tells-enter')}
          />
        )}
        {page.startsWith('tells') && <TellsFriends />}
        {page === 'invite' && (
          <InviteCode invites={invites} copied={() => room.cheer(me.mascotId, performance.now() / 1000)} />
        )}
        {page === 'enter' && (
          <EnterCode
            redeem={snapshot.alone ? host.join : host.redeemInvite}
            befriended={() => go('houses')}
          />
        )}
        {page === 'houses' && (
          <Houses
            homes={friends.map((friend) => ({
              id: friend.userId,
              person: friend.name,
              mascot: friend.mascotName,
              isOnline: online?.includes(friend.userId),
              now: visits.some((visit) => visit.mascotId === friend.mascotId && visit.hostId === me.userId && visit.state === 'active')
                ? `${friend.mascotName}は、ここに遊びに来ています`
                : `${friend.mascotName}と暮らしています`,
            }))}
            byItself={snapshot.ownHead ? snapshot.goesByItself : null}
            // Where it went by itself is for it to tell. Only the cushion gives that away.
            canGo={(id) => (out?.hostId === id && !snapshot.goesByItself ? 'おでかけ中' : isHome && !out)}
            isOut={out && snapshot.goesByItself ? `${me.mascotName}は、おでかけ中です。` : undefined}
            go={host.visit}
            open={open}
            scroller={list}
            bottom={18}
            more={
              <Button onClick={() => go('adds')}>
                ＋ 友達を追加する
              </Button>
            }
          />
        )}
      </div>
      {page !== 'houses' && !(page === 'adds' && first === 'adds') && (
        <Foot>
          <Soft onClick={() => go(page === 'adds' ? first : 'adds')}>{page.startsWith('tells') ? 'やめる' : '戻る'}</Soft>
          {page.startsWith('tells') && (
            <div className="flex gap-2.5">
              <Soft onClick={() => void host.openDiary()}>これまでの日記を見る</Soft>
              <Strong
                onClick={async () => {
                  // If that is not kept, it is only explained once more.
                  await host.hasExplainedSharing().catch(() => {})
                  explained()
                  go(wants)
                }}
              >
                つぎへ
              </Strong>
            </div>
          )}
          {page === 'invite' && invites.error && !invites.invite && (
            <Strong disabled={invites.busy} onClick={() => void invites.make()}>
              もう一度
            </Strong>
          )}
        </Foot>
      )}
    </div>
  )
}
