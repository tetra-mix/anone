import { createRoot, hydrateRoot } from 'react-dom/client'
import './style.css'

export function mount(page: React.ReactNode) {
  const root = document.getElementById('root')!
  // `pnpm dev` has nothing in there yet.
  if (root.hasChildNodes()) hydrateRoot(root, page)
  else createRoot(root).render(page)
}
