import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'
import { pencil } from './pencil.ts'

export default defineConfig({
  plugins: [pencil(), react(), tailwindcss()],
  // The rules of the app let no font in that is written into the styles.
  build: { assetsInlineLimit: 0 },
  clearScreen: false,
  // Tauri looks for it at this port, see src-tauri/tauri.conf.json.
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
})
