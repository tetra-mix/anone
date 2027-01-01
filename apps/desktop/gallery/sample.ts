import type { Friend, Memory, State, Visit } from '@anone/contracts'
import type { Diary, DiaryLine, Newborn, Snapshot, Offer, Watching } from '../src/host.ts'

const id = (n: number) => `00000000-0000-4000-8000-${String(n).padStart(12, '0')}`
const MINUTE = 60_000
const now = Date.now()

const nature = {
  shifts: { extraversion: 0, openness: 0, agreeableness: 0, neuroticism: 0, conscientiousness: 0 },
  habits: [],
}
const me = { userId: id(1), name: 'レン', mascotId: id(2), mascotName: 'ポポ', look: null, nature, fondness: 'plain' as const, loose: false, restUntil: null, remembers: true }
export const aki: Friend = { userId: id(3), name: 'アキ', mascotId: id(4), mascotName: 'ミモ', receive: 'auto', note: null }

/** ミモ is with me. */
export const coming: Visit = {
  id: id(10),
  mascotId: aki.mascotId,
  mascotName: aki.mascotName,
  look: null,
  nature,
  ownerId: aki.userId,
  ownerName: aki.name,
  hostId: me.userId,
  hostName: me.name,
  state: 'active',
  note: '紙飛行機の続き、気になってるんだって',
  deadline: now + 24 * MINUTE,
  loose: true,
  bond: 'close',
  reply: null,
  called: null,
  reason: null,
  pin: null,
  version: 1,
}
/** ポポ is with アキ. */
export const going: Visit = {
  ...coming,
  id: id(11),
  mascotId: me.mascotId,
  mascotName: me.mascotName,
  ownerId: me.userId,
  ownerName: me.name,
  hostId: aki.userId,
  hostName: aki.name,
  note: null,
  deadline: null,
  bond: null,
}

export const pin: Memory = {
  visitId: id(20),
  mascotId: me.mascotId,
  mascotName: me.mascotName,
  giverId: aki.userId,
  giverName: aki.name,
  ownerId: me.userId,
  pin: 'star',
  worn: true,
  at: now - 3 * 24 * 60 * MINUTE,
}

export const state: State = {
  protocol: 1,
  revision: 1,
  serverTime: now,
  me,
  friends: [aki],
  visits: [going],
  memories: [pin, { ...pin, visitId: id(21), pin: 'coffee', worn: false }],
  tales: [],
}

const turn = (n: number, mascotId: string, prompt: string, answer: string) => ({
  id: id(n),
  mascotId,
  prompt,
  answer,
  status: 'done' as const,
  secret: n === 31,
  at: now + (n - 31) * 60 * MINUTE,
})

export const snapshot: Snapshot = {
  signedIn: true,
  saved: true,
  unreadable: false,
  drawnSimply: false,
  ownHead: true,
  relayOnly: false,
  newborn: null,
  online: true,
  rejected: false,
  outdated: false,
  state,
  here: [me.mascotId, aki.mascotId],
  turns: {
    [me.mascotId]: [
      turn(30, me.mascotId, 'おかえり', 'ただいま。ミモのところ、楽しかったよ。'),
      turn(31, me.mascotId, '何してたの？', '紙飛行機を飛ばしてた。思ったより遠くまで行ったんだ。'),
    ],
    [aki.mascotId]: [turn(32, aki.mascotId, 'いらっしゃい', 'おじゃまします！')],
  },
}

export const newborn: Newborn = { mascotId: me.mascotId, code: 'anone', look: null, name: 'ポポ', awake: true }

/** While ミモ is here. */
export const visited: Snapshot = { ...snapshot, state: { ...state, visits: [coming] } }
export const given: Snapshot = { ...snapshot, state: { ...state, visits: [{ ...coming, pin: 'star' }] } }

const line = (n: number, daysAgo: number, text: string, more: Partial<DiaryLine>): DiaryLine => ({
  id: n,
  at: now - daysAgo * 24 * 60 * MINUTE - n * MINUTE,
  text,
  fact: text,
  place: 'home',
  peer: null,
  share: { state: 'shareable' },
  told: [],
  ...more,
})

export const diary: Diary = {
  shares: true,
  more: true,
  lines: [
    line(1, 0, 'レンが「海」の絵を描いてた。青かった。', { fact: 'レンが「海」の絵を描いていた', place: 'window', share: { state: 'held', leftMs: 8 * MINUTE } }),
    line(2, 0, 'ミモは緑が好きって言ってた。', { place: 'away', peer: aki.mascotId, share: { state: 'never' } }),
    line(3, 0, 'ミモのところで、ボールで遊んだ。', { place: 'away', peer: aki.mascotId, told: [aki.userId] }),
    line(4, 1, 'レンは、夜ふかしをしたらしい。', { share: { state: 'blocked' } }),
    line(5, 1, 'レンと、カレーの話をした。', { share: { state: 'blocked' }, told: [aki.userId] }),
    line(6, 4, '昼寝をした。', {}),
  ],
}

const offer = {
  madeBy: 'どこかの会社',
  page: 'https://example.com/model',
  terms: 'MIT License',
  termsPage: 'https://example.com/model/LICENSE',
  needsMb: 900,
  inUse: false,
  getting: null,
  failed: null,
}

export const offers: Offer[] = [
  { ...offer, id: 'small', name: 'ちいさいモデル', bytes: 528_000_000, inUse: true },
  { ...offer, id: 'large', name: 'おおきいモデル', bytes: 731_000_000, getting: 302_000_000 },
]

export const watching: Watching = {
  possible: true,
  mayRead: true,
  maySee: true,
  pictures: { ...offer, id: 'pictures', name: '絵を見分けるモデル', bytes: 89_000_000, needsMb: 220 },
  on: true,
  apps: [
    { id: 'jp.co.celsys.CLIPSTUDIOPAINT', name: 'CLIP STUDIO PAINT', allowed: true },
    { id: 'com.spotify.client', name: 'Spotify', allowed: true },
    { id: 'com.google.Chrome', name: 'Google Chrome', allowed: false },
  ],
}
