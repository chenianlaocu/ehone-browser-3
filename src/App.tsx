import { useEffect, useMemo, useRef, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import type { BrowserSnapshot } from './ipc/types'
import { browserSnapshot, navBack, navForward, navHome, navReload, navStop, omniboxCommit, tabsActivate, tabsClose, tabsCreate, openInternal } from './ipc/commands'
import { NewTabPage } from './pages/NewTab'
import { InternalPage } from './pages/InternalPage'

/** Tiny inline SVG icons (no remote assets; stroke 1.75 per guide §7.4). */
function Icon({ name }: { name: 'back' | 'forward' | 'reload' | 'stop' | 'home' | 'lock' | 'warn' }) {
  const p: Record<string, string> = {
    back: 'M15 18l-6-6 6-6',
    forward: 'M9 6l6 6-6 6',
    reload: 'M20 11a8 8 0 1 0-2.3 5.7M20 4v7h-7',
    stop: 'M6 6l12 12M18 6L6 18',
    home: 'M3 11l9-7 9 7M5 10v10h14V10',
    lock: 'M7 11V8a5 5 0 0 1 10 0v3M5 11h14v9H5z',
    warn: 'M12 3l10 18H2L12 3zM12 9v5M12 17h.01',
  }
  return <svg viewBox="0 0 24 24" aria-hidden="true"><path d={p[name]} /></svg>
}

export default function App() {
  const [snap, setSnap] = useState<BrowserSnapshot | null>(null)
  const [draft, setDraft] = useState('')
  const [err, setErr] = useState('')
  const [busy, setBusy] = useState(false)
  const editing = useRef(false)

  useEffect(() => {
    let alive = true
    let gotEvent = false
    let unlisten: (() => void) | undefined
    ;(async () => {
      // P2-7: register the listener FIRST, then read the initial snapshot; a live event wins over the initial response.
      unlisten = await listen<BrowserSnapshot>('tabs://snapshot', (ev) => { gotEvent = true; setSnap(ev.payload) })
      try { const s = await browserSnapshot(); if (alive && !gotEvent) setSnap(s) } catch (e) { console.error(e) }
    })()
    return () => { alive = false; unlisten?.() }
  }, [])

  const tabs = snap?.tabs ?? []
  const active = useMemo(() => tabs.find((t) => t.id === snap?.active) ?? null, [tabs, snap?.active])

  useEffect(() => {
    if (!editing.current) setDraft(active?.kind === 'web' ? active.url : '')
  }, [active?.id, active?.kind, active?.url])

  const run = async (f: () => Promise<unknown>) => {
    if (busy) return
    setBusy(true)
    try { await f(); setErr('') } catch (e) { setErr(String(e)); console.error(e) }
    finally { setBusy(false) }
  }
  const openPage = (page: string) => run(() => openInternal(page))

  const commit = async (text: string) => {
    if (!text.trim()) return
    await run(() => omniboxCommit(text))
    editing.current = false
  }

  return (
    <div className="eh-app">
      <div className="eh-tabstrip" role="tablist" aria-label="标签页">
        <button className="eh-newtab-btn" data-testid="tab-add" aria-label="新建标签页" title="新建标签页 (Ctrl+T)" onClick={() => void run(() => tabsCreate(null, false))}>+</button>
        <div className="eh-tabs">
          {tabs.map((t) => (
            <div
              key={t.id}
              role="tab"
              aria-selected={t.id === snap?.active}
              data-testid={`tab-${t.id}`}
              className={'eh-tab' + (t.id === snap?.active ? ' eh-tab-active' : '')}
              title={t.url || t.title}
              onClick={() => void run(() => tabsActivate(t.id))}
            >
              <span className="eh-tab-title">{t.title || (t.kind === 'newtab' ? '新标签页' : t.url) || '新标签页'}</span>
              <button className="eh-tab-close" aria-label="关闭标签页" onClick={(e) => { e.stopPropagation(); void run(() => tabsClose(t.id)) }}>×</button>
            </div>
          ))}
        </div>
        <div className="eh-runtime" title="WebView2 Runtime">WebView2 {snap?.runtimeVersion ?? '…'}</div>
      </div>

      <div className="eh-toolbar">
        <button className="eh-iconbtn" data-testid="nav-back" aria-label="后退" disabled={!active?.canGoBack} onClick={() => active && void run(() => navBack(active.id))}><Icon name="back" /></button>
        <button className="eh-iconbtn" data-testid="nav-forward" aria-label="前进" disabled={!active?.canGoForward} onClick={() => active && void run(() => navForward(active.id))}><Icon name="forward" /></button>
        <button className="eh-iconbtn" data-testid="nav-reload" aria-label={active?.loading ? '停止' : '刷新'} onClick={() => active && void run(() => active.loading ? navStop(active.id) : navReload(active.id))}><Icon name={active?.loading ? 'stop' : 'reload'} /></button>
        <button className="eh-iconbtn" data-testid="nav-home" aria-label="主页" onClick={() => void run(() => navHome())}><Icon name="home" /></button>

        <form className="eh-omnibox" onSubmit={(e) => { e.preventDefault(); commit(draft) }}>
          <span className="eh-omni-security" aria-label={active?.kind === 'web' ? '安全信息' : '搜索'}>
            <Icon name={active?.kind === 'web' && active.url.startsWith('https://') ? 'lock' : 'warn'} />
          </span>
          <input
            className="eh-omni-input"
            data-testid="omnibox"
            value={draft}
            placeholder="搜索或输入网址"
            aria-label="地址栏"
            onFocus={(e) => { editing.current = true; e.currentTarget.select() }}
            onBlur={() => { editing.current = false }}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => { if (e.key === 'Enter') { e.preventDefault(); void commit(draft) } }}
          />
        </form>

        <button className="eh-iconbtn" aria-label="下载" title="下载" onClick={() => openPage('downloads')}>↓</button>
        <button className="eh-iconbtn" aria-label="历史记录" title="历史记录" onClick={() => openPage('history')}>◷</button>
        <button className="eh-iconbtn" aria-label="收藏" title="收藏" onClick={() => openPage('bookmarks')}>☆</button>
        <button className="eh-iconbtn" aria-label="设置" title="设置" onClick={() => openPage('settings')}>⚙</button>
      </div>

      {err ? <div data-testid="error-bar" style={{color: 'var(--error)', fontSize: 12, padding: '2px 8px'}}>命令错误: {err}</div> : null}
      <div className="eh-content">
        {active?.kind === 'newtab' && <NewTabPage onSearch={(q) => commit(q)} onOpenPage={openPage} />}
        {active?.kind === 'web' && <div className="eh-content-placeholder">网站内容由 WebView2 content controller 承载（child HWND 覆盖此区域）</div>}
        {active?.kind === 'internal' && <InternalPage key={active.id} page={active.page ?? 'settings'} />}
      </div>
    </div>
  )
}
