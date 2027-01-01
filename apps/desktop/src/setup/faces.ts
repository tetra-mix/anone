import type { Look } from '@anone/contracts'
import type { Act } from '../host.ts'
import { type Key, along } from './motion.ts'

export interface Face {
  id: string
  look: Look | null
  at: [x: number, y: number, side: number]
}

const COMES: Key[] = [[0.25, 0], [0.55, 1, 'over']]

/** The small ones beside the rows of a list. Each comes up where its row is. */
export class Faces {
  private all: (Face & { since: number })[] = []

  set(faces: Face[], now: number) {
    this.all = faces.map((face) => ({ ...face, since: this.all.find(({ id }) => id === face.id)?.since ?? now }))
  }

  acts(now: number, still: boolean): Act[] {
    return this.all.flatMap(({ id, look, at: [x, y, side], since }) => {
      const size = still ? 1 : along(now - since, COMES)
      return size > 0.02 ? [{ who: `face-${id}`, look: look ?? undefined, x, y, side: side * size, yaw: -10 }] : []
    })
  }
}
