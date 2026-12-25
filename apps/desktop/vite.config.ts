import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

export default defineConfig({
  plugins: [react(), tailwindcss()],
  clearScreen: false,
  // Tauri looks for it at this port, see src-tauri/tauri.conf.json.
  server: { port: 1420, strictPort: true, watch: { ignored: ['**/src-tauri/**'] } },
})
