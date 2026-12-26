import { createRoot } from 'react-dom/client'
import App from './App'
import { installMiddleClickGuard } from './lib/middleClickGuard'
import './styles/tokens.css'
import './styles/chrome.css'
import './styles/newtab.css'
import './styles/internal.css'

// The main webview is the trusted browser shell: never let Chromium's middle-click
// autoscroll latch it (it pins the settings/internal pages at the edge and ignores the wheel).
// Web pages are unaffected: each page tab runs in its own WebView2 content controller.
installMiddleClickGuard()

createRoot(document.getElementById('root')!).render(<App />)
