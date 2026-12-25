/** What the mascot may know at home and on a visit. A visit has no field for what was said at the owner's home. */
export type Conversation =
  | { place: 'home'; mascotName: string; turns: Line[]; prompt: string }
  | { place: 'visit'; mascotName: string; hostTurns: Line[]; prompt: string }

export interface Line {
  prompt: string
  answer: string
}

export interface Responder {
  /** Yields the answer piece by piece. */
  reply(conversation: Conversation, signal: AbortSignal): AsyncIterable<string>
}

const HOME_LINES = ['うん', 'それで？', '見てるよ', 'いいね！']
const VISIT_LINES = ['おじゃましてます', 'いいとこだね', 'うんうん', 'へえ！']

/** Fixed lines, until a model is connected. It claims nothing about anyone. */
export class ScriptedResponder implements Responder {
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
