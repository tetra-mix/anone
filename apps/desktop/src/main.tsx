import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { ChatView } from './ChatView.tsx'
import { HomeView } from './HomeView.tsx'
import { StageView } from './StageView.tsx'
import './style.css'

const views: Record<string, () => React.ReactNode> = { stage: StageView, chat: ChatView, home: HomeView }
const View = views[getCurrentWebviewWindow().label] ?? HomeView

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <View />
  </StrictMode>,
)
