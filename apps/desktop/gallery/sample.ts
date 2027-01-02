import type { Friend, State, Visit } from '@anone/contracts'
import type { Diary, DiaryLine, Gift, Newborn, Manner, Snapshot, Update, Offer, Watching } from '../src/host.ts'
import { FIRST } from '../src/setup/looks.ts'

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

const NAMES = ['アキ', 'レン', 'ユウ', 'ソラ', 'ミオ', 'ハル', 'ナギ', 'リク', 'サキ', 'トワ', 'ヒナ', 'カイ']
/** More than fit on the page. */
export const many = NAMES.map((name, i) => ({ ...aki, userId: id(100 + i), mascotId: id(200 + i), name, mascotName: `${name}の子` }))

export const state: State = {
  protocol: 1,
  revision: 1,
  serverTime: now,
  me,
  friends: [aki],
  visits: [going],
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
  alone: false,
  unreadable: false,
  drawnSimply: false,
  ownHead: true,
  goesByItself: true,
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

export const update: Update = { version: '0.1.0', possible: true, next: null, tells: false, getting: null }
export const newer: Update = { ...update, next: '0.2.0', tells: true }

export const newborn: Newborn = { mascotId: me.mascotId, look: FIRST, name: '', person: '', registered: false, friends: [], explained: false, sentTo: null }

/** While ミモ is here. */
export const visited: Snapshot = { ...snapshot, state: { ...state, visits: [coming] } }

const line = (n: number, daysAgo: number, hour: number, text: string, more: Partial<DiaryLine> = {}): DiaryLine => ({
  id: n,
  at: new Date(new Date(now).setHours(hour, n, 0, 0)).getTime() - daysAgo * 24 * 60 * MINUTE,
  text,
  fact: text,
  place: 'home',
  peer: null,
  share: { state: 'shareable' },
  told: [],
  ...more,
})
const withMimo = { place: 'away', peer: aki.mascotId } as const

/** In the words of diary.rs. */
export const diary: Diary = {
  lines: [
    line(1, 4, 10, '好きな色は青。'),
    line(2, 4, 10, 'ミモと友達になった。うれしかった。', { peer: aki.mascotId }),
    line(3, 2, 11, 'レンとカレーの話をした。にこにこした。', { share: { state: 'blocked' }, told: [aki.userId] }),
    line(4, 2, 16, 'ミモが遊びに来た。いい日だ。', { peer: aki.mascotId }),
    line(5, 2, 16, 'ミモと遊んだ。たのしかった。', { peer: aki.mascotId }),
    line(6, 2, 16, 'また、ミモと遊んだ。', { peer: aki.mascotId }),
    line(7, 2, 16, 'ミモとけんかした。しょんぼりした。', { peer: aki.mascotId, share: { state: 'blocked' } }),
    line(8, 2, 17, 'ミモと仲直りした。うれしかった。', { peer: aki.mascotId }),
    line(9, 1, 9, 'レンが「海」の絵を描いていた。ちょっと気になる。', { place: 'window' }),
    line(10, 1, 15, 'ミモの家に遊びに行った。うれしかった。', { ...withMimo, told: [aki.userId] }),
    line(11, 1, 15, 'ミモが、好きな色は緑だと言っていた。へえ、と思った。', { ...withMimo, share: { state: 'never' } }),
    line(12, 1, 15, 'ミモの家で撫でてもらった。にこにこした。', withMimo),
    line(13, 0, 9, 'レンが音楽を聴いていた。もっと知りたいな。', { place: 'window' }),
    line(14, 0, 9, 'レンが、ギターが好きだと言っていた。うれしかった。', { share: { state: 'held', leftMs: 8 * MINUTE } }),
  ].reverse(),
}

const offer = {
  madeBy: 'どこかの会社',
  terms: 'MIT License',
  termsPage: 'https://example.com/model/LICENSE',
  job: 'words' as const,
  inUse: false,
  getting: null,
  failed: null,
  waits: false,
}

export const offers: Offer[] = [
  { ...offer, id: 'small', name: 'ちいさいモデル', bytes: 528_000_000, inUse: true },
  { ...offer, id: 'large', name: 'おおきいモデル', bytes: 731_000_000, getting: 302_000_000 },
]

export const manners: Manner[] = [
  { id: 'gentle', sample: 'ボールで遊んだよ。たのしい', chosen: false },
  { id: 'lively', sample: 'ボールで遊んだよ！たのしい！', chosen: false },
  { id: 'shy', sample: 'ボールで遊んだ。たのしい', chosen: false },
  { id: 'easygoing', sample: 'ボールで遊んだよお。たのしいなあ', chosen: true },
  { id: 'blunt', sample: 'ボールで遊んだぞ。たのしいぞ', chosen: false },
  { id: 'kansai', sample: 'ボールで遊んだで。たのしいわ', chosen: false },
]

export const reader: Offer = { ...offer, id: 'reader', name: '意味のわかるモデル', bytes: 77_000_000, job: 'meanings' }

export const watching: Watching = {
  possible: true,
  mayRead: true,
  on: true,
  apps: [
    { id: 'jp.co.celsys.CLIPSTUDIOPAINT', name: 'CLIP STUDIO PAINT', allowed: true, typed: false },
    { id: 'com.spotify.client', name: 'Spotify', allowed: true, typed: false },
    { id: 'com.google.Chrome', name: 'Google Chrome', allowed: true, typed: true },
    { id: 'com.microsoft.Word', name: 'Microsoft Word', allowed: false, typed: false },
  ],
}

export const gift: Gift = { id: 'scarf', says: 'ポポにマフラーをもらったよ。うれしい！' }
