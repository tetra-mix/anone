import type { Look } from '@anone/contracts'
import type { Act } from '../host.ts'
import { type Key, along } from './motion.ts'

/** A face beside a row, and the upper and lower edge of the list that the row is in. */
export interface FacePlace {
  id: string
  at: [x: number, y: number, side: number]
  within: [top: number, bottom: number]
}

export interface Face extends FacePlace {
  look: Look | null
}

/** A part of the window where nothing is to be seen of the mascots. */
export type Cut = [x: number, y: number, width: number, height: number]

const COMES: Key[] = [[0.25, 0], [0.55, 1, 'over']]
/** What a mascot wears may reach out of its square, by this much of it. */
const OUT = 0.25

/** The small ones beside the rows of a list. Each comes up where its row is. */
export class Faces {
  private all: Face[] = []
  /** Since when each of them is in the list. One that comes back into view is there at once. */
  private since = new Map<string, number>()

  set(faces: Face[], now: number) {
    this.all = faces
    if (!faces.length) this.since.clear()
    for (const { id } of faces) if (!this.since.has(id)) this.since.set(id, now)
  }

  acts(now: number, still: boolean): Act[] {
    return this.all.flatMap(({ id, look, at: [x, y, side] }) => {
      const size = still ? 1 : along(now - this.since.get(id)!, COMES)
      return size > 0.02 ? [{ who: `face-${id}`, look: look ?? undefined, x, y, side: side * size, yaw: -10 }] : []
    })
  }

  /** Where a face reaches over an edge of the list. The picture knows nothing of the list, so that is taken away from it. */
  cuts(): Cut[] {
    return this.all.flatMap(({ at: [x, y, side], within: [top, bottom] }): Cut[] => {
      const [left, width, out] = [x - side * (0.5 + OUT), side * (1 + 2 * OUT), side * OUT]
      const [highest, lowest] = [y - side - out, y + out]
      return [
        ...(highest < top ? [[left, highest, width, top - highest] satisfies Cut] : []),
        ...(lowest > bottom ? [[left, bottom, width, lowest - bottom] satisfies Cut] : []),
      ]
    })
  }
}
