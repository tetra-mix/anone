import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

/** The page of all parts of the UI. It is not in the app. */
export default defineConfig({
  root: import.meta.dirname,
  // It can be put into any folder.
  base: './',
  publicDir: '../public',
  build: { outDir: 'dist', assetsInlineLimit: 0 },
  plugins: [react(), tailwindcss()],
})
