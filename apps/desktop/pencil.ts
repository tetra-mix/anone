import type { Plugin } from 'vite'

/** Leaves out the files of the font of the diary that only older web views would read. They are as large as all others. */
export const pencil = (): Plugin => ({
  name: 'pencil',
  enforce: 'pre',
  transform: (code, id) => (id.includes('klee-one') ? code.replaceAll(/, url\([^)]*\.woff\) format\('woff'\)/g, '') : undefined),
})
