import { useEffect, useMemo, useRef, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import type { BrowserSnapshot } from './ipc/types'
import {
  browserSnapshot, navBack, navForward, navHome, navReload, navStop, omniboxCommit,
  tabsActivate, tabsClose, tabsCreate, openInternal,
  tabsSetPinned, tabsToggleMute, tabsDuplicate, tabsReopenClosed, tabsReorder,
  zoomStep, zoomReset, bookmarkBarItems, bookmarkToggleCurrent, contextMenuModel,
  shortcutsEffective, windowToggleFullscreen,
  settingsSetPatch, setContentHidden, introApply, searchEngines,
} from './ipc/commands'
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

const DEFAULT_SHORTCUTS: Record<string, string> = {
  new_tab: 'Ctrl+T', close_tab: 'Ctrl+W', reopen_closed: 'Ctrl+Shift+T', find: 'Ctrl+F',
  downloads_popup: 'Ctrl+J', history_popup: 'Ctrl+H', private_tab: 'Ctrl+Shift+N',
  address_focus: 'Ctrl+L', tab_search: 'Ctrl+Shift+A', toggle_bookmark_bar: 'Ctrl+Shift+B',
  clear_data: 'Ctrl+Shift+Delete',
}
function chordOf(e: KeyboardEvent): string {
  const p: string[] = []
  if (e.ctrlKey) p.push('Ctrl'); if (e.altKey) p.push('Alt'); if (e.shiftKey) p.push('Shift')
  p.push(e.key.length === 1 ? e.key.toUpperCase() : e.key)
  return p.join('+')
}
function countText(text: string, q: string): number {
  if (!q) return 0
  const t = text.toLowerCase(), s = q.toLowerCase(); let n = 0, i = 0
  while ((i = t.indexOf(s, i)) >= 0) { n++; i += s.length }
  return n
}

const DEFAULT_ENGINES = [
  { key: 'bing', name: '必应' }, { key: 'baidu', name: '百度' }, { key: 'google', name: '谷歌' },
  { key: '360', name: '360 搜索' }, { key: 'sogou', name: '搜狗' }, { key: 'ddg', name: 'DuckDuckGo' }, { key: 'yandex', name: 'Yandex' },
]
function IntroWizard({ settings, engines, onDone }: { settings: Record<string, any>; engines: { key: string; name: string }[]; onDone: () => void }) {
  const [step, setStep] = useState(0)
  const [themeMode, setThemeMode] = useState(String(settings.theme_mode ?? 'system'))
  const [engine, setEngine] = useState(String(settings.search_engine ?? 'bing'))
  const [restore, setRestore] = useState(settings.restore_last_session !== false)
  const [cookies, setCookies] = useState(settings.save_cookies !== false)
  const opts = engines.length ? engines : DEFAULT_ENGINES
  const finish = async () => {
    await introApply({ theme_mode: themeMode, search_engine: engine, restore_last_session: restore, save_cookies: cookies })
    onDone()
  }
  const skip = async () => { await introApply({}); onDone() }
  return <div className="eh-intro-mask" data-testid="intro-wizard">
    <div className="eh-intro">
      <div className="eh-intro-step" data-testid="intro-step">{step + 1} / 4</div>
      {step === 0 && <><h2>欢迎使用 Ehone Browser 3.0</h2><p>接下来我们将进行简单设置，让浏览体验更顺手。</p></>}
      {step === 1 && <><h2>选择主题模式</h2>
        <select data-testid="intro-theme" value={themeMode} onChange={(e) => setThemeMode(e.target.value)}>
          <option value="system">跟随系统</option><option value="light">浅色</option><option value="dark">深色</option>
        </select></>}
      {step === 2 && <><h2>选择默认搜索引擎</h2>
        <select data-testid="intro-engine" value={engine} onChange={(e) => setEngine(e.target.value)}>
          {opts.map((e) => <option key={e.key} value={e.key}>{e.name}</option>)}
        </select></>}
      {step === 3 && <><h2>会话与隐私</h2>
        <label><input type="checkbox" data-testid="intro-restore" checked={restore} onChange={(e) => setRestore(e.target.checked)} /> 启动时恢复上次会话</label>
        <label><input type="checkbox" data-testid="intro-save-cookies" checked={cookies} onChange={(e) => setCookies(e.target.checked)} /> 保存登录状态（本地 Cookie 持久化）</label></>}
      <div className="eh-intro-nav">
        {step > 0 && <button className="eh-btn eh-btn-secondary" data-testid="intro-prev" onClick={() => setStep(step - 1)}>上一步</button>}
        {step < 3 && <button className="eh-btn" data-testid="intro-next" onClick={() => setStep(step + 1)}>下一步</button>}
        {step === 3 && <button className="eh-btn" data-testid="intro-finish" onClick={() => void finish()}>完成</button>}
        <button className="eh-btn eh-btn-secondary" data-testid="intro-skip" onClick={() => void skip()}>跳过</button>
      </div>
    </div>
  </div>
}
export default function App() {
  const [snap, setSnap] = useState<BrowserSnapshot | null>(null)
  const [draft, setDraft] = useState('')
  const [err, setErr] = useState('')
  const [bm, setBm] = useState<any[]>([])
  const [ctx, setCtx] = useState<{ x: number; y: number; kind: string; tabId?: number } | null>(null)
  const [ctxItems, setCtxItems] = useState<string[]>([])
  const [findOpen, setFindOpen] = useState(false)
  const [findText, setFindText] = useState('')
  const [findCount, setFindCount] = useState(0)
  const [shortcutMap, setShortcutMap] = useState<Record<string, string>>({})
  const [engines, setEngines] = useState<{ key: string; name: string }[]>([])
  const editing = useRef(false)
  const omniboxRef = useRef<HTMLInputElement | null>(null)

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
  const settings = (snap?.settings ?? {}) as Record<string, any>
  const showBookmarkBar = settings.show_bookmark_bar !== false
  const introOpen = !!snap && settings.intro_completed === false
  const shortcuts = useMemo(() => ({ ...DEFAULT_SHORTCUTS, ...(shortcutMap || {}) }), [shortcutMap])

  useEffect(() => { if (!editing.current) setDraft(active?.kind === 'web' ? active.url : '') }, [active?.id, active?.kind, active?.url])

  useEffect(() => {
    const mode = String(settings.theme_mode ?? 'system')
    const setTheme = (v: 'light' | 'dark') => document.documentElement.setAttribute('data-theme', v)
    let cleanup: (() => void) | undefined
    if (mode === 'light' || mode === 'dark') setTheme(mode)
    else if (mode === 'schedule') {
      const p = (s: string) => { const [h, m] = String(s || '0:0').split(':').map(Number); return (h || 0) * 60 + (m || 0) }
      const now = new Date(); const n = now.getHours() * 60 + now.getMinutes()
      const a = p(settings.theme_schedule_start || '20:00'), b2 = p(settings.theme_schedule_end || '07:00')
      const dark = a === b2 ? true : a < b2 ? (n >= a && n < b2) : (n >= a || n < b2)
      setTheme(dark ? 'dark' : 'light')
    } else {
      const mq = typeof window !== 'undefined' && typeof window.matchMedia === 'function' ? window.matchMedia('(prefers-color-scheme: dark)') : null
      if (mq) { const f = () => setTheme(mq.matches ? 'dark' : 'light'); f(); mq.addEventListener?.('change', f); cleanup = () => mq.removeEventListener?.('change', f) }
      else setTheme('light')
    }
    document.documentElement.style.setProperty('--eh-font-size', String(settings.font_size ?? 14) + 'px')
    document.documentElement.style.setProperty('--eh-font-family', settings.custom_font_family || '')
    return cleanup
  }, [settings.theme_mode, settings.theme_schedule_start, settings.theme_schedule_end, settings.font_size, settings.custom_font_family])

  useEffect(() => { if (showBookmarkBar) { bookmarkBarItems(60).then((x) => setBm(Array.isArray(x) ? x : [])).catch(() => {}) } else setBm([]) }, [showBookmarkBar, snap?.tabs.length])
  useEffect(() => { shortcutsEffective().then((x) => { if (x && typeof x === 'object' && !Array.isArray(x)) setShortcutMap(x as Record<string, string>) }).catch(() => {}) }, [])
  useEffect(() => { searchEngines().then((x) => setEngines(Array.isArray(x) ? x : [])).catch(() => {}) }, [])
  useEffect(() => { if (!snap) return; void setContentHidden(introOpen).catch((e) => console.error(e)) }, [introOpen])


  // Every shell command runs in order and none is dropped while another IPC is still in flight.
  // A native double-click arrives as click, click, dblclick back-to-back; the trailing close must still run
  // after the activation requests queued by its two clicks instead of being swallowed by a busy flag.
  const queueRef = useRef<Promise<unknown>>(Promise.resolve())
  const run = async (f: () => Promise<unknown>) => {
    const next = queueRef.current.then(f)
    queueRef.current = next.catch(() => undefined)
    try { await next; setErr('') } catch (e) { setErr(String(e)); console.error(e) }
  }
  const openPage = (page: string) => run(() => openInternal(page))
  const commit = async (text: string) => { if (!text.trim()) return; await run(() => omniboxCommit(text)); editing.current = false }

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'F11') { e.preventDefault(); void run(() => windowToggleFullscreen()); return }
      if (e.ctrlKey && (e.key === '+' || e.key === '=')) { e.preventDefault(); if (active) void run(() => zoomStep(active.id, 1)); return }
      if (e.ctrlKey && e.key === '-') { e.preventDefault(); if (active) void run(() => zoomStep(active.id, -1)); return }
      if (e.ctrlKey && e.key === '0') { e.preventDefault(); if (active) void run(() => zoomReset(active.id)); return }
      const hit = Object.entries(shortcuts).find(([, v]) => v === chordOf(e))
      if (!hit) return
      const act = hit[0]
      if (!['new_tab', 'close_tab', 'reopen_closed', 'find', 'downloads_popup', 'history_popup', 'address_focus', 'tab_search', 'toggle_bookmark_bar'].includes(act)) return
      e.preventDefault()
      if (act === 'new_tab') void run(() => tabsCreate(null, false))
      else if (act === 'close_tab' && active) void run(() => tabsClose(active.id))
      else if (act === 'reopen_closed') void run(() => tabsReopenClosed())
      else if (act === 'find') setFindOpen(true)
      else if (act === 'downloads_popup') openPage('downloads')
      else if (act === 'history_popup') openPage('history')
      else if (act === 'address_focus' || act === 'tab_search') omniboxRef.current?.focus()
      else if (act === 'toggle_bookmark_bar') void run(() => settingsSetPatch({ show_bookmark_bar: !showBookmarkBar }))
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [shortcuts, active, showBookmarkBar])

  useEffect(() => { if (!findOpen) { setFindCount(0); return } setFindCount(countText(document.body.innerText, findText)) }, [findText, findOpen])

  useEffect(() => { if (!ctx) return; contextMenuModel(ctx.kind).then((m) => setCtxItems(Array.isArray(m?.items) ? m.items : [])).catch(() => setCtxItems([])) }, [ctx])

  const openCtx = (e: React.MouseEvent, kind: string, tabId?: number) => { e.preventDefault(); setCtx({ x: e.clientX, y: e.clientY, kind, tabId }) }

  return (
    <div className={'eh-app' + (settings.vertical_tabs ? ' eh-vertical' : '')}>
      <div className="eh-tabstrip" role="tablist" aria-label="标签页">
        <button className="eh-newtab-btn" data-testid="tab-add" aria-label="新建标签页" title="新建标签页 (Ctrl+T)" onClick={() => void run(() => tabsCreate(null, false))}>+</button>
        <div className="eh-tabs">
          {tabs.map((t) => (
            <div
              key={t.id}
              role="tab"
              aria-selected={t.id === snap?.active}
              data-testid={`tab-${t.id}`}
              className={'eh-tab' + (t.id === snap?.active ? ' eh-tab-active' : '') + (t.pinned ? ' eh-tab-pinned' : '')}
              title={t.url || t.title}
              onClick={() => void run(() => tabsActivate(t.id))}
              onDoubleClick={(e) => { if (settings.tab_close_double_click !== false && !(e.target as HTMLElement).closest('.eh-tab-close')) void run(() => tabsClose(t.id)) }}
              onAuxClick={(e) => { if (e.button === 1 && settings.tab_close_middle_click !== false) void run(() => tabsClose(t.id)) }}
              onContextMenu={(e) => openCtx(e, 'tab', t.id)}
              draggable
              onDragStart={(e) => { e.dataTransfer.setData('text/plain', String(t.id)) }}
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => { e.preventDefault(); const id = Number(e.dataTransfer.getData('text/plain')); if (id) void run(() => tabsReorder(id, t.index)) }}
            >
              {t.pinned && <span className="eh-tab-pin" aria-label="已固定">★</span>}
              {t.muted && <span className="eh-tab-muted" aria-label="已静音">♪×</span>}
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
            ref={omniboxRef}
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

        <button className="eh-iconbtn" data-testid="bookmark-star" aria-label="收藏当前页" title="收藏当前页" onClick={() => void run(() => bookmarkToggleCurrent())}>☆</button>
        <button className="eh-iconbtn" aria-label="下载" title="下载" onClick={() => openPage('downloads')}>↓</button>
        <button className="eh-iconbtn" aria-label="历史记录" title="历史记录" onClick={() => openPage('history')}>◷</button>
        <button className="eh-iconbtn" aria-label="收藏" title="收藏" onClick={() => openPage('bookmarks')}>☆</button>
        <button className="eh-iconbtn" aria-label="设置" title="设置" onClick={() => openPage('settings')}>⚙</button>
      </div>

      {showBookmarkBar && (
        <div className="eh-bookmarkbar" data-testid="bookmark-bar" role="toolbar" aria-label="收藏栏">
          {bm.slice(0, 60).map((b, i) => (
            <button key={i} className="eh-bm-item" title={b.url} onClick={() => void run(() => omniboxCommit(b.url))} onContextMenu={(e) => openCtx(e, 'bookmark')}>
              <span className="eh-bm-ico">★</span><span className="eh-bm-title">{b.title || b.url}</span>
            </button>
          ))}
          {bm.length === 0 && <span className="eh-bm-empty">暂无收藏</span>}
        </div>
      )}

      {err ? <div data-testid="error-bar" style={{color: 'var(--error)', fontSize: 12, padding: '2px 8px'}}>命令错误: {err}</div> : null}
      <div className="eh-content" style={{ top: showBookmarkBar ? 118 : 88 }}>
        {active?.kind === 'newtab' && <NewTabPage onSearch={(q) => commit(q)} onOpenPage={openPage} />}
        {active?.kind === 'web' && <div className="eh-content-placeholder">网站内容由 WebView2 content controller 承载（child HWND 覆盖此区域）</div>}
        {active?.kind === 'internal' && <InternalPage key={active.id} page={active.page ?? 'settings'} />}
      </div>

      {findOpen && (
        <div className="eh-findbar" data-testid="find-bar">
          <input data-testid="find-input" aria-label="页内查找" value={findText} onChange={(e) => setFindText(e.target.value)} placeholder="在页面中查找" />
          <span data-testid="find-count">{findCount === 0 ? '0/0' : `1/${findCount}`}</span>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" onClick={() => setFindText('')} aria-label="清除">×</button>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" onClick={() => setFindOpen(false)} aria-label="关闭查找">关闭</button>
        </div>
      )}

      {ctx && (<div className="eh-ctxmenu" data-testid="context-menu" style={{ left: ctx.x, top: ctx.y }} onMouseLeave={() => setCtx(null)}>
        {ctxItems.map((it, i) => (
          <button key={i} className="eh-ctxitem" onClick={() => { setCtx(null); if (ctx.kind === 'tab' && ctx.tabId && it.includes('固定')) void run(() => tabsSetPinned(ctx.tabId!, !(tabs.find((t) => t.id === ctx.tabId)?.pinned ?? false))); else if (ctx.kind === 'tab' && ctx.tabId && it.includes('静音')) void run(() => tabsToggleMute(ctx.tabId!)); else if (ctx.kind === 'tab' && ctx.tabId && it.includes('复制标签页')) void run(() => tabsDuplicate(ctx.tabId!)); else if (ctx.kind === 'tab' && it.includes('重新打开')) void run(() => tabsReopenClosed()) }}>{it}</button>
        ))}
      </div>)}

      {introOpen && <IntroWizard settings={settings} engines={engines} onDone={() => {}} />}
    </div>
  )
}