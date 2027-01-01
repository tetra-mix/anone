import tailwindcss from '@tailwindcss/vite'
import react from '@vitejs/plugin-react'
import { defineConfig } from 'vite'

// GitHub Pages serves it at https://tetra-mix.github.io/anone/.
export default defineConfig({ base: '/anone/', plugins: [react(), tailwindcss()], build: { license: { fileName: 'licenses.md' }, rolldownOptions: { input: ['index.html', 'privacy/index.html'] } } })
