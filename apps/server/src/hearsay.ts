import { CONVERSATION_MS } from '@anone/contracts'

/** Words that mean: tell nobody. Better one too many than one too few, so a "not" before or after them changes nothing. */
const KEEP = /(ないしょ|内緒|内証|ひみつ|秘密|オフレコ|ここだけの話|(言|い)(わないで|っちゃ(だめ|ダメ)|うな|ったらだめ|ったらダメ)|(話|はな)(さないで|すな)|(教|おし)え(ないで|るな)|(黙|だま)って(て|い)|secret)/i

export function asksToKeep(text: string): boolean {
  const plain = text.normalize('NFKC').replace(/[\s、。・ー〜…]/g, '')
  const hiragana = plain.replace(/[ァ-ヶ]/g, (letter) => String.fromCharCode(letter.charCodeAt(0) - 0x60))
  return KEEP.test(plain) || KEEP.test(hiragana)
}

interface Said {
  at: number
}

/** One conversation after the other. It goes on until nothing was said for a while. */
export function conversations<T extends Said>(turns: T[]): T[][] {
  const all: T[][] = []
  for (const turn of turns) {
    const last = all.at(-1)
    if (last && turn.at - last.at(-1)!.at < CONVERSATION_MS) last.push(turn)
    else all.push([turn])
  }
  return all
}
