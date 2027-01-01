import type { DiaryLine } from './host.ts'

// How much fits on a page. It has to go with `.paper-lines` in style.css.
const LINES = 13
/** One less than there is room for, as no line begins with a full stop. */
const LETTERS = 19
const HEADING_LINES = 3
/** After so long without anything to write, a new paragraph begins. */
const PAUSE_MS = 2 * 3_600_000

/** A paragraph, or as much of it as is on one page. */
export interface Sheet {
  /** When the day begins. */
  day: number
  /** It is the first of the day, and has the date before it. */
  begins: boolean
  /** It began on the page before. */
  goesOn: boolean
  lines: DiaryLine[]
}

export interface Leaf {
  sheets: Sheet[]
}

const dayOf = (at: number) => new Date(at).setHours(0, 0, 0, 0)

const height = ({ begins, goesOn, lines }: Sheet) => {
  const letters = lines.reduce((sum, line) => sum + [...line.text].length, goesOn ? 0 : 1)
  return (begins ? HEADING_LINES : 0) + Math.ceil(letters / LETTERS)
}

/** Puts the diary on pages, from the first day on. Each day begins on a new one. The lines come with the latest first. */
export function pagesOf(lines: DiaryLine[]): Leaf[] {
  const pages: Leaf[] = []
  let before: DiaryLine | undefined
  for (const line of lines.toReversed()) {
    const day = dayOf(line.at)
    const page = pages.at(-1)
    const sheet = page?.sheets.at(-1)
    const isSameDay = before !== undefined && dayOf(before.at) === day
    const isSameParagraph = isSameDay && line.at - before!.at < PAUSE_MS
    const used = page ? page.sheets.reduce((sum, each) => sum + height(each), 0) : 0
    before = line
    if (page && sheet && isSameParagraph) {
      const longer = { ...sheet, lines: [...sheet.lines, line] }
      if (used - height(sheet) + height(longer) <= LINES) {
        page.sheets[page.sheets.length - 1] = longer
        continue
      }
    }
    const next: Sheet = { day, begins: !isSameDay, goesOn: isSameParagraph, lines: [line] }
    if (page && isSameDay && !isSameParagraph && used + height(next) <= LINES) page.sheets.push(next)
    else pages.push({ sheets: [next] })
  }
  return pages
}

/** Two pages lie open at a time, the left one first. There is always a place to open the book at. */
export function spreadsOf(pages: Leaf[]): [Leaf?, Leaf?][] {
  const spreads: [Leaf?, Leaf?][] = []
  for (let i = 0; i < pages.length; i += 2) spreads.push([pages[i], pages[i + 1]])
  return spreads.length > 0 ? spreads : [[]]
}
