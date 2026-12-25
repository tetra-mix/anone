import type { Pin, ReceiveMode, State, Turn, VisitAction } from '@anone/contracts'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { useEffect, useState } from 'react'

// The shapes that only the app's own Rust side sends. See anone-core's `View` and `Scene`.
export interface Snapshot {
  signedIn: boolean
  /** Whether the system keeps the sign-in after the app is closed. */
  saved: boolean
  online: boolean
  rejected: boolean
  outdated: boolean
  state: State | null
  here: string[]
  turns: Record<string, Turn[]>
}

export interface Actor {
  mascotId: string
  place: 'own' | 'guest'
  name: string
  ownerName: string | null
  pin: Pin | null
  thinking: boolean
  cue: { id: number; motion: 'Peek' | 'SlowNod' } | null
}

export interface Scene {
  actors: Actor[]
  cushion: { hostName: string; until: number | null } | null
  notice: { kind: 'wantsToCome'; ownerName: string; mascotName: string } | { kind: 'invited'; hostName: string } | null
}

export type Rect = [x: number, y: number, width: number, height: number]

export const host = {
  snapshot: () => invoke<Snapshot>('snapshot'),
  scene: () => invoke<Scene>('scene'),
  /** Whether Ambit draws the mascots, behind this window's web view. */
  native: () => invoke<boolean>('native'),
  setHits: (hits: Rect[]) => invoke<void>('set_hits', { hits }),
  drag: () => invoke<void>('drag'),
  showMenu: () => invoke<void>('show_menu'),
  openHome: () => invoke<void>('open_home'),
  openChat: (mascotId: string) => invoke<void>('open_chat', { mascotId }),
  chatWith: () => invoke<string | null>('chat_with'),
  close: () => invoke<void>('close_window'),
  join: (name: string, mascotName: string, code: string) => invoke<void>('join', { name, mascotName, code }),
  signOut: () => invoke<void>('sign_out'),
  createInvite: () => invoke<{ code: string; expiresAt: number }>('create_invite'),
  redeemInvite: (code: string) => invoke<void>('redeem_invite', { code }),
  setReceive: (friend: string, receive: ReceiveMode) => invoke<void>('set_receive', { friend, receive }),
  unfriend: (friend: string) => invoke<void>('unfriend', { friend }),
  setWorn: (visit: string, worn: boolean) => invoke<void>('set_worn', { visit, worn }),
  requestVisit: (mascot: string, host: string, minutes: number, note: string | null) =>
    invoke<void>('request_visit', { mascot, host, minutes, note }),
  act: (mascot: string, visit: string, action: VisitAction) => invoke<void>('act', { mascot, visit, action }),
  givePin: (mascot: string, visit: string, pin: Pin) => invoke<void>('give_pin', { mascot, visit, pin }),
  say: (mascot: string, text: string) => invoke<void>('say', { mascot, text }),
  clearTurns: (mascot: string) => invoke<void>('clear_turns', { mascot }),
  draft: (mascot: string) => invoke<string>('draft', { mascot }),
  setDraft: (mascot: string, text: string) => invoke<void>('set_draft', { mascot, text }),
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

const MESSAGES: Record<string, string> = {
  BAD_CODE: 'このコードは使えません。使用済みか、期限が切れているかもしれません。',
  UNAVAILABLE: '今は遊びに行けません。',
  CONFLICT: 'ほかの予定と重なっているか、もう終わっています。',
  LEASE_LOST: '居場所を確認しています。少し待ってからもう一度どうぞ。',
  NOT_HERE: '居場所を確認しています。少し待ってからもう一度どうぞ。',
  TOO_MANY: '少し時間をおいてからどうぞ。',
  INVALID: '入力を確かめてください。',
  OFFLINE: 'サーバーにつながりません。',
  PROTOCOL: 'アプリの更新が必要です。',
}

export const messageOf = (error: unknown) => MESSAGES[String(error)] ?? 'うまくいきませんでした。もう一度どうぞ。'

/** Runs what a person asked for, once at a time, and keeps what went wrong. */
export function useAction() {
  const [busy, setBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const run = async (action: () => Promise<unknown>) => {
    if (busy) return false
    setBusy(true)
    setError(null)
    try {
      await action()
      return true
    } catch (e) {
      setError(messageOf(e))
      return false
    } finally {
      setBusy(false)
    }
  }
  return { busy, error, run }
}
