// Writes the pages into dist, so that they can be read before any script has run, and by what runs none.
import { readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'vite'

const EMPTY = '<div id="root"></div>'

const vite = await createServer({ server: { middlewareMode: true }, appType: 'custom', logLevel: 'error' })
try {
  const { pages } = (await vite.ssrLoadModule('/src/render.tsx')) as typeof import('./src/render.tsx')
  for (const [name, render] of Object.entries(pages)) {
    const file = new URL(`dist/${name}`, import.meta.url)
    const page = readFileSync(file, 'utf8')
    if (!page.includes(EMPTY)) throw new Error(`there is no ${EMPTY} in dist/${name}`)
    writeFileSync(file, page.replace(EMPTY, () => `<div id="root">${render()}</div>`))
  }
} finally {
  await vite.close()
}
