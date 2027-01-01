import type { Plugin } from 'vite'

/** Leaves out the files of the fonts that only older web views would read. They are as large as all others. */
export const woff2 = (): Plugin => ({
  name: 'woff2',
  enforce: 'pre',
  transform: (code, id) => (id.includes('@fontsource') ? code.replaceAll(/, url\([^)]*\.woff\) format\('woff'\)/g, '') : undefined),
})
