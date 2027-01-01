import { renderToString } from 'react-dom/server'
import { App } from './App.tsx'
import { PrivacyPage } from './PrivacyPage.tsx'

/** What is in each of the files. */
export const pages: Record<string, () => string> = {
  'index.html': () => renderToString(<App />),
  'privacy/index.html': () => renderToString(<PrivacyPage />),
}
