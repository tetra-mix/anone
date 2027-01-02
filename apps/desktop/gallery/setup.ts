import { mockIPC } from '@tauri-apps/api/mocks'
import wardrobe from './made/wardrobe.json'
import { aki, gift, many, manners, offers, reader, state, update, watching } from './sample.ts'

// The parts ask the Rust side of the app. Here nothing is behind them, so whatever is asked for just works.
const answers: Record<string, unknown> = {
  wardrobe,
  manners,
  chattiness: 'usual',
  offers: [...offers, { ...reader, waits: true }],
  watching: { ...watching, mayRead: false },
  gift,
  update_state: update,
  mascot_size: 1,
  extension: 'missing',
  install_extension: 'waits',
  draft: '',
  indoors: [{ mascotId: state.me.mascotId, place: 'own', name: state.me.mascotName, look: null, says: null }],
  friends_online: [aki.userId, ...many.filter((_, i) => i % 3 !== 1).map((friend) => friend.userId)],
  is_sharing_explained: true,
  create_invite: { code: '7K3M-Q9XT', expiresAt: Date.now() + 86_400_000 },
}
mockIPC((command) => {
  // There is no Ambit either, and the face on the icon stands in.
  if (command === 'perform') throw 'UNAVAILABLE'
  return answers[command] ?? null
}, { shouldMockEvents: true })

// What is said only once is said each time the page is opened. A page in a frame may also have no storage at all.
const kept = new Map<string, string>()
Object.defineProperty(window, 'localStorage', {
  value: { getItem: (key: string) => kept.get(key) ?? null, setItem: (key: string, value: string) => void kept.set(key, value) },
})

// A window of the app starts in its text field. A page would scroll there.
HTMLTextAreaElement.prototype.focus = () => {}
