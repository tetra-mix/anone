import type { Habit, Pastime } from '@anone/contracts'
import type { Traits } from './traits.ts'

/**
 * All that a model ever gets to know. What was said elsewhere is only in `hearsay`, and what is to be kept secret, or was said
 * to a mascot that keeps things to itself, is not even there. Nobody has to ask the model not to tell.
 */
export type Conversation = {
  mascotName: string
  /** What it is like decides how it says things. What it does is decided elsewhere. */
  character: Character
  hearsay: Hearsay[]
  prompt: string
} & ({ place: 'home'; turns: Line[] } | { place: 'visit'; hostTurns: Line[] })

export interface Character {
  traits: Traits
  habits: Habit[]
  /** What it is taken with right now. */
  into?: Pastime[]
}

/** Something that a friend of the listener has said to the mascot in another home. */
export interface Hearsay {
  by: string
  text: string
}

export interface Line {
  prompt: string
  answer: string
}

export interface Responder {
  /** Whether it makes use of `hearsay`. Otherwise nobody looks for any. */
  readonly letsSlip: boolean
  /** To whom it sends what is said. The person has to know that before anything goes there. */
  readonly company?: string
  /** Yields the answer piece by piece. */
  reply(conversation: Conversation, signal: AbortSignal): AsyncIterable<string>
}

const HOME_LINES = ['うん', 'それで？', '見てるよ', 'いいね！']
const VISIT_LINES = ['おじゃましてます', 'いいとこだね', 'うんうん', 'へえ！']

/** Fixed lines, until a model is connected. It claims nothing about anyone. */
export class ScriptedResponder implements Responder {
  readonly letsSlip = false

  async *reply(conversation: Conversation, signal: AbortSignal) {
    const lines = conversation.place === 'home' ? HOME_LINES : VISIT_LINES
    const said = conversation.place === 'home' ? conversation.turns.length : conversation.hostTurns.length
    for (const piece of lines[said % lines.length]!.match(/.{1,4}/gu) ?? []) {
      if (signal.aborted) return
      yield piece
      await new Promise((resolve) => setTimeout(resolve, 60))
    }
  }
}

/** Always the same line, so that it cannot give anything away. */
export const innocent: Responder = {
  letsSlip: false,
  async *reply() {
    yield 'な、なにも聞いてないよ'
  },
}
