// Writes the page into dist/index.html, so that it can be read before any script has run, and by what runs none.
import { readFileSync, writeFileSync } from 'node:fs'
import { createServer } from 'vite'

const file = new URL('dist/index.html', import.meta.url)
const EMPTY = '<div id="root"></div>'

const vite = await createServer({ server: { middlewareMode: true }, appType: 'custom', logLevel: 'error' })
try {
  const { render } = await vite.ssrLoadModule('/src/render.tsx')
  const page = readFileSync(file, 'utf8')
  if (!page.includes(EMPTY)) throw new Error(`there is no ${EMPTY} in dist/index.html`)
  writeFileSync(file, page.replace(EMPTY, () => `<div id="root">${render()}</div>`))
} finally {
  await vite.close()
}
