import { getCurrentWebviewWindow } from '@tauri-apps/api/webviewWindow'
import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { BubbleView } from './BubbleView.tsx'
import { DiaryView } from './DiaryView.tsx'
import { GiftView } from './GiftView.tsx'
import { HistoryView } from './HistoryView.tsx'
import { HomeView } from './HomeView.tsx'
import { MenuView } from './MenuView.tsx'
import { SetupView } from './setup/SetupView.tsx'
import './style.css'

const views: Record<string, () => React.ReactNode> = { bubble: BubbleView, diary: DiaryView, gift: GiftView, history: HistoryView, home: HomeView, menu: MenuView, setup: SetupView }
const View = views[getCurrentWebviewWindow().label] ?? HomeView

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <View />
  </StrictMode>,
)
