import type { Friend, Look, ReceiveMode, State, Turn, VisitAction } from '@anone/contracts'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useState } from 'react'

/** What GNOME needs for the mascot: not there yet, or there from the next time that the person signs in. */
export type Extension = 'missing' | 'waits'

/** See update.rs. */
export interface Update {
  version: string
  /** Whether this app can change to a newer one at all. */
  possible: boolean
  next: string | null
  /** Whether it is said beside the mascot, too. */
  tells: boolean
  /** From 0 to 1. */
  getting: number | null
}

/** See main.rs, and for what comes from the server, `View` of anone-core. */
export interface Snapshot {
  signedIn: boolean
  /** Whether the system keeps the sign-in after the app is closed. */
  saved: boolean
  /** Whoever lives here is not registered: no friends yet, and no server. */
  alone: boolean
  /** The system did not say whether someone has signed in here before. */
  unreadable: boolean
  /** Ambit cannot draw the mascots for now, so they are simple drawings. */
  drawnSimply: boolean
  /** What the own mascot hears and says stays on this PC. */
  ownHead: boolean
  /** The own mascot visits friends when it feels like it. */
  goesByItself: boolean
  /** The mascot that is being made. */
  newborn: Newborn | null
  online: boolean
  rejected: boolean
  outdated: boolean
  state: State | null
  here: string[]
  turns: Record<string, Turn[]>
}

/** See newborn.rs. */
export interface Newborn {
  mascotId: string
  look: Look | null
  /** Empty until it has one. */
  name: string
  /** What its person is called. Empty until they have said so. */
  person: string
  /** The server knows it, and its name stays. */
  registered: boolean
  /** Those whom it has got to know before it moves in. */
  friends: Friend[]
  /** The person has read what friends are told. */
  explained: boolean
  /** The friend that it goes to see first. */
  sentTo: string | null
}

/** What one of them does in one picture. Lengths are in the measure of the window. See crates/stage/src/theater.rs. */
export interface Act {
  who: string
  look?: Look
  thing?: 'magnifier'
  /** Where its feet are. */
  x?: number
  y?: number
  /** How wide the square is that it is drawn in. */
  side?: number
  yaw?: number
  pitch?: number
  lean?: number
  surprise?: number
  smile?: number
  lids?: number
  blush?: number
  stretch?: number
  face?: string
  /** It has just come down this fast. */
  lands?: number
  crouches?: boolean
  /** A motion of Ambit. */
  plays?: string
}

export interface Play {
  acts: Act[]
  size: [width: number, height: number]
  scale: number
  /** Since the last picture. */
  ms: number
  /** The person wants less motion. */
  still: boolean
}

/** Someone who is in the window of the home. See anone-core's `Actor`. */
export interface Inside {
  mascotId: string
  place: 'own' | 'guest'
  name: string
  /** null: the look that everyone starts with. */
  look: Look | null
  /** Empty until the first words come. */
  says: { turn: string; text: string; done: boolean } | null
}

/** What there is to choose from. See wardrobe.rs. */
export interface Wardrobe {
  characterId: Look['characterId']
  slots: { id: string; name: string; first: string | null; required: boolean; parts: { id: string; part: string; name: string }[] }[]
  colors: { id: string; name: string; slot: string | null; swatches: string[] }[]
  faces: { name: string; morphs: Record<string, number> }[]
  wear: { material: string; swatches: string[]; slots: WearSlot[] }
}

/** Something that the mascot has come by, and its person has not been told of. See gift.rs. */
export interface Gift {
  id: string
  /** What the mascot says of it. */
  says: string
}

export interface WearSlot {
  id: string
  name: string
  /** With how the mascot came by it, unless that was there from the first day. */
  assets: { id: string; name: string; from: string | null; isNew: boolean }[]
  /** There are others, which the mascot has not come by yet. */
  hasMore: boolean
}

/** What the own mascot remembers. See diary.rs. */
export interface Diary {
  /** The latest first. */
  lines: DiaryLine[]
}

export interface DiaryLine {
  id: number
  at: number
  text: string
  /** What it takes for so, which is what the person can put right. */
  fact: string
  place: 'home' | 'away' | 'window' | null
  /** The mascot that it has to do with. */
  peer: string | null
  share: { state: 'held'; leftMs: number } | { state: 'shareable' | 'blocked' | 'never' }
  /** The people that it has told. */
  told: string[]
}

/** A model that runs on this PC. See words.rs. */
export interface Offer {
  id: string
  name: string
  madeBy: string
  terms: string
  termsPage: string
  bytes: number
  /** To find the words, or to tell what a text means. */
  job: 'words' | 'meanings'
  inUse: boolean
  /** The bytes that are here, while it is coming. */
  getting: number | null
  /** It comes after another one. */
  waits: boolean
  failed: 'DISK' | 'OFFLINE' | 'GONE' | null
}

/** How much the own mascot talks by itself. That is chosen once, as a part of what it is like. See chatter.rs. */
export type Chattiness = 'chatty' | 'usual' | 'quiet'

/** A way for the own mascot to talk. See manner.rs. */
export interface Manner {
  id: 'gentle' | 'lively' | 'shy' | 'easygoing' | 'blunt' | 'kansai'
  /** The same thing in all of them. */
  sample: string
  chosen: boolean
}

/** What is in the menu beside a mascot, next to the snapshot. See menu.rs. */
export interface Menu {
  /** null: it is the menu of the cushion. */
  mascot: string | null
  roams: 'never' | 'sometimes' | 'often'
  /** null: there is no way to look at windows here. */
  watches: boolean | null
  /** null: it may talk. */
  quiet: 'hour' | 'today' | null
}

/** What menu.rs knows to do. */
export type Choice =
  | 'talk_to_own' | 'talk_to_guest' | 'home' | 'diary' | 'call' | 'dismiss' | 'rest' | 'watch' | 'hide' | 'quit'
  | `roams_${Menu['roams']}` | 'quiet_hour' | 'quiet_today' | 'may_talk'

/** Which windows the own mascot may look at. See watch.rs. */
export interface Watching {
  /** Not on every system. */
  possible: boolean
  /** The system lets the app read what is in windows. */
  mayRead: boolean
  on: boolean
  /** Those that are allowed, and those that have a window open and could be. */
  apps: { id: string; name: string; allowed: boolean; /** It may also read what the person has typed there. */ typed: boolean }[]
}

export const host = {
  snapshot: () => invoke<Snapshot>('snapshot'),
  readAgain: () => invoke<void>('read_again'),
  openHistory: () => invoke<void>('open_history'),
  openDiary: () => invoke<void>('open_diary'),
  readDiary: () => invoke<Diary | null>('read_diary'),
  offers: () => invoke<Offer[]>('offers'),
  getOffer: (id: string) => invoke<void>('get_offer', { id }),
  openTerms: (id: string) => invoke<void>('open_terms', { id }),
  stopOffer: () => invoke<void>('stop_offer'),
  removeOffer: (id: string) => invoke<void>('remove_offer', { id }),
  manners: () => invoke<Manner[]>('manners'),
  setManner: (manner: Manner['id']) => invoke<void>('set_manner', { manner }),
  chattiness: () => invoke<Chattiness>('chattiness'),
  setChattiness: (chattiness: Chattiness) => invoke<void>('set_chattiness', { chattiness }),
  isSharingExplained: () => invoke<boolean>('is_sharing_explained'),
  hasExplainedSharing: () => invoke<void>('has_explained_sharing'),
  setGoesByItself: (on: boolean) => invoke<void>('set_goes_by_itself', { on }),
  /** Sends the mascot to a friend. Before it has moved in, it goes right after that. */
  visit: (friend: string) => invoke<void>('visit', { friend }),
  askToRead: () => invoke<void>('ask_to_read'),
  watching: () => invoke<Watching>('watching'),
  setWatching: (on: boolean) => invoke<void>('set_watching', { on }),
  allowApp: (id: string, name: string, allowed: boolean) => invoke<void>('allow_app', { id, name, allowed }),
  allowTyped: (id: string, allowed: boolean) => invoke<void>('allow_typed', { id, allowed }),
  crossOut: (id: number, on: boolean) => invoke<void>('cross_out', { id, on }),
  correct: (id: number, fact: string) => invoke<void>('correct', { id, fact }),
  forget: (id: number) => invoke<void>('forget', { id }),
  /** How large the mascots are on the desktop, where 1 is as they were at first. See size.rs in crates/stage. */
  mascotSize: () => invoke<number>('mascot_size'),
  setMascotSize: (size: number) => invoke<void>('set_mascot_size', { size }),
  fitBubble: (height: number) => invoke<void>('fit_bubble', { height }),
  gift: () => invoke<Gift | null>('gift'),
  /** So that the mascot stands still with it. */
  reachForGift: () => invoke<void>('reach_for_gift'),
  /** `tries`: to see it on the mascot, in the window of the home. */
  answerGift: (id: string, tries: boolean) => invoke<void>('answer_gift', { id, tries }),
  /** What is to be seen on the mascot. Said once, and there may be one after a `tries`. */
  takeTry: () => invoke<string | null>('take_try'),
  hasSeenThing: (id: string) => invoke<void>('has_seen_thing', { id }),
  chatWith: () => invoke<string | null>('chat_with'),
  menu: () => invoke<Menu>('menu'),
  choose: (id: Choice) => invoke<void>('choose', { id }),
  close: () => invoke<void>('close_window'),
  dressNewborn: (look: Look) => invoke<void>('dress_newborn', { look }),
  callNewborn: (name: string) => invoke<void>('call_newborn', { name }),
  introduce: (name: string) => invoke<void>('introduce', { name }),
  /** The place and the size of a picture, as four numbers, and then its pixels. */
  perform: (play: Play) => invoke<ArrayBuffer>('perform', { play }),
  moveIn: () => invoke<void>('move_in'),
  /** Makes friends with whoever gave the code. Whoever is not registered yet is so from then on. */
  join: (code: string) => invoke<void>('join', { code }),
  /** The server forgets the person and the mascot. Both go on living here. */
  leaveServer: () => invoke<void>('leave_server'),
  extension: () => invoke<Extension | null>('extension'),
  installExtension: () => invoke<Extension | null>('install_extension'),
  openPrivacy: () => invoke<void>('open_privacy'),
  updateState: () => invoke<Update>('update_state'),
  lookForUpdate: () => invoke<void>('look_for_update'),
  /** The app ends with this, and the new one starts. */
  installUpdate: () => invoke<void>('install_update'),
  /** Of the newer version. */
  openReleaseNotes: () => invoke<void>('open_release_notes'),
  /** Nothing of it beside the mascot until the app starts the next time. */
  putOffUpdate: () => invoke<void>('put_off_update'),
  signOut: () => invoke<void>('sign_out'),
  createInvite: () => invoke<{ code: string; expiresAt: number }>('create_invite'),
  redeemInvite: (code: string) => invoke<void>('redeem_invite', { code }),
  /** Which of the friends have their app open right now. */
  friendsOnline: () => invoke<string[]>('friends_online'),
  setReceive: (friend: string, receive: ReceiveMode) => invoke<void>('set_receive', { friend, receive }),
  setNote: (friend: string, note: string | null) => invoke<void>('set_note', { friend, note }),
  setReply: (mascot: string, visit: string, note: string) => invoke<void>('set_reply', { mascot, visit, note }),
  keepSecret: (turn: string) => invoke<void>('keep_secret', { turn }),
  rest: (on: boolean) => invoke<void>('rest', { on }),
  remember: (on: boolean) => invoke<void>('remember', { on }),
  unfriend: (friend: string) => invoke<void>('unfriend', { friend }),
  wardrobe: () => invoke<Wardrobe | null>('wardrobe'),
  indoors: () => invoke<Inside[]>('indoors'),
  /** `seen`: the window of the home is there to be seen. */
  comeIn: (seen: boolean) => invoke<void>('come_in', { seen }),
  talkIndoors: (mascot: string, feet: [x: number, y: number]) => invoke<void>('talk_indoors', { mascot, feet }),
  setLook: (mascot: string, look: Look) => invoke<void>('set_look', { mascot, look }),
  act: (mascot: string, visit: string, action: VisitAction) => invoke<void>('act', { mascot, visit, action }),
  /** `sentTo` is the company that the person has been told it goes to. */
  say: (mascot: string, text: string, sentTo?: string) => invoke<void>('say', { mascot, text, sentTo }),
  clearTurns: (mascot: string) => invoke<void>('clear_turns', { mascot }),
  draft: (mascot: string) => invoke<string>('draft', { mascot }),
  setDraft: (mascot: string, text: string) => invoke<void>('set_draft', { mascot, text }),
  sayToAll: (text: string) => invoke<void>('say_to_all', { text }),
  setDraftToAll: (visit: string, text: string) => invoke<void>('set_draft_to_all', { visit, text }),
}

/** What the Rust side holds under `event`, from now on. */
export function useHost<T>(event: string, read: () => Promise<T>): T | null {
  const [value, setValue] = useState<T | null>(null)
  useEffect(() => {
    let live = true
    let heard = false
    const listening = listen<T>(event, ({ payload }) => {
      heard = true
      if (live) setValue(payload)
    })
    // Read only once events arrive, so that no change falls between the two.
    void listening.then(read).then((first) => {
      if (live && !heard) setValue(first)
    })
    return () => {
      live = false
      void listening.then((stop) => stop())
    }
  }, [event, read])
  return value
}

/** Why a model did not come. */
export const FAILED = {
  DISK: 'PCに保存できませんでした。空き容量を確かめてください',
  OFFLINE: '途中で切れました。続きからインストールできます',
  GONE: 'いまはインストールできません',
}

export const mb = (bytes: number) => `${Math.round(bytes / 1e6)}MB`

const MESSAGES: Record<string, string> = {
  BAD_CODE: 'このコードは使えません',
  CONFLICT: 'もう終わっています',
  LEASE_LOST: '少し待ってからどうぞ',
  NOT_HERE: '少し待ってからどうぞ',
  TOO_MANY: '少し待ってからどうぞ',
  NOBODY: 'いまは聞こえないみたい',
  INVALID: '入力を確かめてください',
  DISK: 'PCに保存できませんでした',
  DIARY: '日記を開けませんでした',
  OFFLINE: 'つながりません',
  PROTOCOL: 'アプリを更新してください',
}

export const messageOf = (error: unknown) => MESSAGES[String(error)] ?? 'うまくいきませんでした'

/** Runs what a person asked for, once at a time, and keeps what went wrong. */
export function useAction() {
  const [busy, setBusy] = useState(false)
  const [code, setCode] = useState<string | null>(null)
  const run = async (action: () => Promise<unknown>) => {
    if (busy) return false
    setBusy(true)
    setCode(null)
    try {
      await action()
      return true
    } catch (e) {
      setCode(String(e))
      return false
    } finally {
      setBusy(false)
    }
  }
  return { busy, error: code && messageOf(code), code, run }
}
