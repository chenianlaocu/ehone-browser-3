import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import type { BrowserSnapshot } from './ipc/types'
import {
  browserSnapshot, navBack, navForward, navHome, navReload, navStop, omniboxCommit, omniboxQuery, suggestionDismiss,
  tabsActivate, tabsClose, tabsCreate, tabsCreatePrivate, openInternal,
  tabsSetPinned, tabsToggleMute, tabsDuplicate, tabsReopenClosed, tabsReorder, tabsCloseOthers, tabsSetGroup, tabsClearGroup,
  zoomStep, zoomReset, bookmarkBarItems, bookmarkToggleCurrent, bookmarkDelete, bookmarkUpdate,
  shortcutsEffective, windowToggleFullscreen, settingsSetPatch, setContentHidden, introApply, searchEngines,
  findStart, findNext, findPrev, findStop, setFindbarVisible, clearBrowsingData, openDevtools,
  clipboardWrite, themeResolved, focusShell, permissionList, permissionSet, permissionReset, ackCrashRecovery, printPage, savePdf,
} from './ipc/commands'
import { NewTabPage } from './pages/NewTab'
import { InternalPage } from './pages/InternalPage'
import { normalizeShortcuts, actionForChord, chordFromEvent } from './lib/shortcuts'
import { resolveThemeLocal, msUntilNextBoundary } from './lib/theme'
import { revealDomMatch } from './lib/find'
import { PERMISSION_DEFS, decisionLabel, originOfUrl } from './lib/permissions'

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

type BookmarkItem = { id?: number; title: string; url: string; folder?: string; created_at?: number; updated_at?: number }
type CtxItem = { id: string; label: string; danger?: boolean; disabled?: boolean }
type CtxState = { x: number; y: number; kind: 'tab' | 'bookmark'; tabId?: number; bookmark?: BookmarkItem; items: CtxItem[] }
type FindResult = { tabId: number; active: number; total: number }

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
  const [acItems, setAcItems] = useState<any[]>([])
  const [acIndex, setAcIndex] = useState(-1)
  const [acOpen, setAcOpen] = useState(false)
  const [dismissedAc, setDismissedAc] = useState<Set<string>>(new Set())
  const [err, setErr] = useState('')
  const [bm, setBm] = useState<BookmarkItem[]>([])
  const [bmVersion, setBmVersion] = useState(0)
  const [ctx, setCtx] = useState<CtxState | null>(null)
  const [findOpen, setFindOpen] = useState(false)
  const [findText, setFindText] = useState('')
  const [findCase, setFindCase] = useState(false)
  const [findResult, setFindResult] = useState<FindResult>({ tabId: 0, active: -1, total: 0 })
  const [findError, setFindError] = useState('')
  const [shortcutMap, setShortcutMap] = useState<Record<string, string>>({})
  const [engines, setEngines] = useState<{ key: string; name: string }[]>([])
  const [tabSearchOpen, setTabSearchOpen] = useState(false)
  const [tabSearchText, setTabSearchText] = useState('')
  const [clearDataOpen, setClearDataOpen] = useState(false)
  const [clearHistory, setClearHistory] = useState(true)
  const [clearDownloads, setClearDownloads] = useState(true)
  const [clearCache, setClearCache] = useState(true)
  const [clearCookies, setClearCookies] = useState(true)
  const [bookmarkEdit, setBookmarkEdit] = useState<BookmarkItem | null>(null)
  const [bmOverflow, setBmOverflow] = useState(false)
  const [siteInfoOpen, setSiteInfoOpen] = useState(false)
  const [sitePermissions, setSitePermissions] = useState<any[]>([])
  const [webCtx, setWebCtx] = useState<any | null>(null)
  const [notice, setNotice] = useState('')
  const editing = useRef(false)
  const omniboxRef = useRef<HTMLInputElement | null>(null)
  const contentRef = useRef<HTMLDivElement | null>(null)
  const findInputRef = useRef<HTMLInputElement | null>(null)
  const activeIdRef = useRef<number | null>(null)
  const prevActiveRef = useRef<number | null>(null)
  const actionRef = useRef<(action: string) => void>(() => {})
  const queueRef = useRef<Promise<unknown>>(Promise.resolve())
  const acSeq = useRef(0)
  const acTimer = useRef<number | undefined>(undefined)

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
  const activeId = snap?.active ?? null
  const activeKind = active?.kind ?? ''
  activeIdRef.current = activeId
  const settings = (snap?.settings ?? {}) as Record<string, any>
  const showBookmarkBar = settings.show_bookmark_bar !== false
  const introOpen = !!snap && settings.intro_completed === false
  const shortcuts = useMemo(() => normalizeShortcuts(shortcutMap), [shortcutMap])
  const shortcutSig = JSON.stringify(settings.shortcuts ?? {})
  const overlayHidesContent = introOpen || tabSearchOpen || clearDataOpen || !!bookmarkEdit || siteInfoOpen || acOpen || !!webCtx || bmOverflow
  const baseContentTop = showBookmarkBar ? 118 : 88
  const contentTop = baseContentTop + (findOpen ? 44 : 0)
  const currentFind = findResult.tabId === activeId ? findResult : { tabId: activeId ?? 0, active: -1, total: 0 }
  // WebView2 ICoreWebView2Find::ActiveMatchIndex is 1-based (-1 when none).
  const findCountText = currentFind.total > 0 ? `${currentFind.active >= 1 ? Math.min(currentFind.active, currentFind.total) : 0}/${currentFind.total}` : '0/0'
  const acVisible = useMemo(() => acItems.filter((it) => !dismissedAc.has(String(it.url || it.key || ''))), [acItems, dismissedAc])
  const siteOrigin = active?.kind === 'web' ? originOfUrl(active.url) : ''

  useEffect(() => { if (!editing.current) setDraft(active?.kind === 'web' ? active.url : '') }, [active?.id, active?.kind, active?.url])

  useEffect(() => {
    const q = draft.trim()
    if (!editing.current || !q) { setAcItems([]); setAcOpen(false); setAcIndex(-1); return }
    const seq = ++acSeq.current
    acTimer.current = window.setTimeout(() => {
      omniboxQuery(q, seq).then((r) => {
        if (seq !== acSeq.current) return
        const items = Array.isArray(r?.items) ? r.items : []
        setAcItems(items); setAcIndex(-1); setAcOpen(items.length > 0)
      }).catch(() => { setAcItems([]); setAcOpen(false) })
    }, 120)
    return () => window.clearTimeout(acTimer.current)
  }, [draft])

  useEffect(() => {
    if (snap?.theme === 'dark' || snap?.theme === 'light') document.documentElement.setAttribute('data-theme', snap.theme)
  }, [snap?.theme])

  useEffect(() => {
    const mode = String(settings.theme_mode ?? 'system')
    const start = String(settings.theme_schedule_start ?? '20:00')
    const end = String(settings.theme_schedule_end ?? '07:00')
    let cancelled = false
    let timer: number | undefined
    let removeMedia: (() => void) | undefined
    let onVisible: (() => void) | undefined
    const apply = (v: string) => {
      if (!cancelled && (v === 'dark' || v === 'light')) document.documentElement.setAttribute('data-theme', v)
    }
    const systemDark = () => (typeof window.matchMedia === 'function' ? !!window.matchMedia('(prefers-color-scheme: dark)').matches : false)
    const local = () => resolveThemeLocal(mode, systemDark(), new Date(), start, end)
    const resolve = async () => {
      let backend: string | undefined
      try { backend = await themeResolved() } catch { /* fall back to the same local rule */ }
      if (cancelled) return
      apply(backend === 'dark' || backend === 'light' ? backend : local())
      if (mode === 'schedule') {
        if (timer !== undefined) window.clearTimeout(timer)
        timer = window.setTimeout(() => { void resolve() }, Math.max(20, msUntilNextBoundary(new Date(), start, end) + 20))
      }
    }
    void resolve()
    if (mode === 'system' && typeof window.matchMedia === 'function') {
      const mq = window.matchMedia('(prefers-color-scheme: dark)')
      const onChange = () => { void resolve() }
      mq.addEventListener?.('change', onChange)
      removeMedia = () => mq.removeEventListener?.('change', onChange)
    }
    if (mode === 'schedule') {
      onVisible = () => { if (document.visibilityState === 'visible') void resolve() }
      document.addEventListener('visibilitychange', onVisible)
    }
    document.documentElement.style.setProperty('--eh-font-size', String(settings.font_size ?? 14) + 'px')
    document.documentElement.style.setProperty('--eh-font-family', settings.custom_font_family || '')
    return () => {
      cancelled = true
      if (timer !== undefined) window.clearTimeout(timer)
      removeMedia?.()
      if (onVisible) document.removeEventListener('visibilitychange', onVisible)
    }
  }, [settings.theme_mode, settings.theme_schedule_start, settings.theme_schedule_end, settings.font_size, settings.custom_font_family])

  useEffect(() => {
    if (!siteInfoOpen || !siteOrigin) { if (!siteOrigin) setSitePermissions([]); return }
    let alive = true
    permissionList(siteOrigin).then((rows) => { if (alive) setSitePermissions(Array.isArray(rows) ? rows : []) }).catch(() => {})
    return () => { alive = false }
  }, [siteInfoOpen, siteOrigin])

  const refreshBookmarks = useCallback(async () => {
    if (!showBookmarkBar) { setBm([]); return }
    try { const x = await bookmarkBarItems(200); setBm(Array.isArray(x) ? x : []) } catch { setBm([]) }
  }, [showBookmarkBar])

  useEffect(() => { void refreshBookmarks() }, [refreshBookmarks, snap?.tabs.length, bmVersion])
  useEffect(() => {
    let alive = true
    shortcutsEffective().then((x) => {
      if (alive) setShortcutMap(normalizeShortcuts(x && typeof x === 'object' && !Array.isArray(x) ? x as Record<string, string> : {}))
    }).catch(() => {})
    return () => { alive = false }
  }, [shortcutSig])
  useEffect(() => { searchEngines().then((x) => setEngines(Array.isArray(x) ? x : [])).catch(() => {}) }, [])
  useEffect(() => { if (!snap) return; void setContentHidden(overlayHidesContent).catch((e) => console.error(e)) }, [overlayHidesContent, !!snap])
  useEffect(() => {
    if (!notice) return
    const t = window.setTimeout(() => setNotice(''), 2600)
    return () => window.clearTimeout(t)
  }, [notice])

  useEffect(() => {
    let alive = true
    const unlisteners: Array<() => void> = []
    const add = async (name: string, cb: (ev: any) => void) => {
      try {
        const un = await listen<any>(name, cb)
        if (alive) unlisteners.push(un); else un?.()
      } catch (e) { console.error(e) }
    }
    void add('bookmarks://changed', () => setBmVersion((v) => v + 1))
    void add('data://cleared', () => { setBmVersion((v) => v + 1); setNotice('已清除所选浏览数据') })
    void add('find://result', (ev) => {
      const p = ev?.payload ?? {}
      if (p.tabId === activeIdRef.current) setFindResult({ tabId: p.tabId, active: Number(p.active ?? -1), total: Number(p.total ?? 0) })
    })
    void add('browser://accelerator', (ev) => { const a = ev?.payload?.action; if (typeof a === 'string') actionRef.current(a) })
    void add('browser://context', (ev) => { const p = ev?.payload ?? {}; if (p.tabId === activeIdRef.current && p.kind !== 'edit') setWebCtx(p) })
    return () => { alive = false; for (const un of unlisteners) { try { un() } catch { /* ignore */ } } }
  }, [])

  // Every shell command runs in order and none is dropped while another IPC is still in flight.
  // A native double-click arrives as click, click, dblclick back-to-back; the trailing close must still run
  // after the activation requests queued by its two clicks instead of being swallowed by a busy flag.
  const run = async (f: () => Promise<unknown>) => {
    const next = queueRef.current.then(f)
    queueRef.current = next.catch(() => undefined)
    try { await next; setErr('') } catch (e) { setErr(String(e)); console.error(e) }
  }
  const openPage = (page: string) => run(() => openInternal(page))
  const commit = async (text: string) => { if (!text.trim()) return; setAcOpen(false); setAcIndex(-1); await run(() => omniboxCommit(text)); editing.current = false }
  const chooseAc = (item: any) => { setAcOpen(false); setAcIndex(-1); if (item.kind === 'engine_hint' && item.hint) { setDraft(String(item.hint)); omniboxRef.current?.focus(); return } void commit(String(item.url || item.title || '')) }
  const removeAc = (e: React.MouseEvent, item: any) => {
    e.preventDefault(); e.stopPropagation()
    const key = String(item.url || item.key || '')
    setDismissedAc((prev) => new Set(prev).add(key))
    if (item.url && item.kind !== 'bookmark') void run(() => suggestionDismiss(String(item.url)))
  }

  const openFind = () => setFindOpen(true)
  const closeFind = () => {
    setFindOpen(false); setFindText(''); setFindCase(false); setFindError('')
    setFindResult({ tabId: 0, active: -1, total: 0 })
    void findStop().catch(() => {})
  }
  const domFind = (index: number) => {
    const root = contentRef.current
    const tabId = activeIdRef.current ?? 0
    if (!root || !findText) { setFindResult({ tabId, active: -1, total: 0 }); return }
    const total = revealDomMatch(root, findText, findCase, index)
    const idx = total > 0 ? ((index % total) + total) % total + 1 : -1
    setFindResult({ tabId, active: idx, total })
  }
  const findStep = (dir: number) => {
    if (!findText) return
    if (activeKind === 'web' && !findError) { void run(() => (dir > 0 ? findNext() : findPrev())) }
    else if (activeKind !== 'web') domFind(currentFind.total > 0 ? currentFind.active - 1 + dir : 0)
  }

  const runAction = (act: string) => {
    if (act === 'fullscreen') void run(() => windowToggleFullscreen())
    else if (act === 'devtools') void run(() => openDevtools())
    else if (act === 'home') void run(() => navHome())
    else if (act === 'zoom_in') { if (active) void run(() => zoomStep(active.id, 1)) }
    else if (act === 'zoom_out') { if (active) void run(() => zoomStep(active.id, -1)) }
    else if (act === 'zoom_reset') { if (active) void run(() => zoomReset(active.id)) }
    else if (/^tab_[1-9]$/.test(act)) { const t = tabs[Number(act.slice(4)) - 1]; if (t) void run(() => tabsActivate(t.id)) }
    else if (act === 'new_tab') void run(() => tabsCreate(null, false))
    else if (act === 'private_tab') void run(() => tabsCreatePrivate(false))
    else if (act === 'close_tab') { if (active) void run(() => tabsClose(active.id)) }
    else if (act === 'reopen_closed') void run(() => tabsReopenClosed())
    else if (act === 'find') openFind()
    else if (act === 'downloads_popup') openPage('downloads')
    else if (act === 'history_popup') openPage('history')
    else if (act === 'address_focus') { omniboxRef.current?.focus(); omniboxRef.current?.select() }
    else if (act === 'tab_search') { setTabSearchText(''); setTabSearchOpen(true) }
    else if (act === 'toggle_bookmark_bar') void run(() => settingsSetPatch({ show_bookmark_bar: !showBookmarkBar }))
    else if (act === 'clear_data') { setClearHistory(true); setClearDownloads(true); setClearCache(true); setClearCookies(true); setClearDataOpen(true) }
  }
  actionRef.current = runAction

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      if (e.isComposing || e.metaKey) return
      const chord = chordFromEvent(e)
      let act = actionForChord(chord, shortcuts)
      if (!act && e.ctrlKey && !e.altKey) {
        if (chord === 'Ctrl+Shift++' || chord === 'Ctrl+Shift+=') act = 'zoom_in'
        else if (chord === 'Ctrl+Shift+-') act = 'zoom_out'
      }
      if (!act) return
      const target = e.target as HTMLElement | null
      if (target?.closest?.('[data-shortcut-recording="true"]')) return
      const tag = target?.tagName
      const editingTarget = tag === 'INPUT' || tag === 'TEXTAREA' || tag === 'SELECT' || !!target?.isContentEditable
      if (editingTarget && !e.ctrlKey && !e.altKey && act !== 'fullscreen' && act !== 'devtools') return
      e.preventDefault()
      actionRef.current(act)
    }
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [shortcuts])

  useEffect(() => {
    const prev = prevActiveRef.current
    prevActiveRef.current = activeId
    if (prev !== null && activeId !== prev && findOpen) {
      setFindOpen(false); setFindText(''); setFindCase(false); setFindError('')
      setFindResult({ tabId: 0, active: -1, total: 0 })
      void findStop().catch(() => {})
    }
  }, [activeId, findOpen])

  useEffect(() => {
    if (!ctx) return
    const onDown = (e: PointerEvent) => { if (!(e.target as HTMLElement | null)?.closest('.eh-ctxmenu')) setCtx(null) }
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') setCtx(null) }
    const onBlur = () => setCtx(null)
    window.addEventListener('pointerdown', onDown, true)
    window.addEventListener('keydown', onKey, true)
    window.addEventListener('blur', onBlur)
    return () => {
      window.removeEventListener('pointerdown', onDown, true)
      window.removeEventListener('keydown', onKey, true)
      window.removeEventListener('blur', onBlur)
    }
  }, [!!ctx])

  useEffect(() => {
    if (!findOpen) return
    let cancelled = false
    let late: number | undefined
    const focusInput = () => { findInputRef.current?.focus(); findInputRef.current?.select() }
    // Ctrl+F from a remote page arrives via AcceleratorKeyPressed while OS focus is still in the
    // WebView2 content child. MoveFocus on the Tauri main controller returns it to the shell.
    ;(async () => {
      try { await focusShell() } catch { /* tests / unsupported host: DOM focus below still works */ }
      if (cancelled) return
      focusInput()
      late = window.setTimeout(focusInput, 80)
    })()
    return () => { cancelled = true; if (late !== undefined) window.clearTimeout(late) }
  }, [findOpen])


  useEffect(() => {
    if (!bmOverflow) return
    const onKey = (e: KeyboardEvent) => { if (e.key === 'Escape') setBmOverflow(false) }
    const onDown = (e: PointerEvent) => { if (!(e.target as HTMLElement | null)?.closest('.eh-bookmarkbar')) setBmOverflow(false) }
    window.addEventListener('keydown', onKey); window.addEventListener('pointerdown', onDown, true)
    return () => { window.removeEventListener('keydown', onKey); window.removeEventListener('pointerdown', onDown, true) }
  }, [bmOverflow])
  useEffect(() => { void setFindbarVisible(findOpen).catch(() => {}) }, [findOpen])

  useEffect(() => {
    if (!findOpen) return
    let cancelled = false
    const tabId = activeId
    if (tabId == null) return
    setFindError('')
    if (activeKind === 'web') {
      if (snap?.findNative === false) {
        setFindError('当前 WebView2 Runtime 不支持原生页内查找')
        setFindResult({ tabId, active: -1, total: 0 })
        return
      }
      if (!findText) {
        setFindResult({ tabId, active: -1, total: 0 })
        void findStart('', findCase).catch(() => {})
        return
      }
      findStart(findText, findCase).then((supported) => {
        if (cancelled) return
        if (supported === false) {
          setFindError('当前标签页不是网页')
          setFindResult({ tabId, active: -1, total: 0 })
        }
      }).catch((e) => {
        if (cancelled) return
        setFindError(String(e).replace(/^Error:\s*/, ''))
        setFindResult({ tabId, active: -1, total: 0 })
      })
      return () => { cancelled = true }
    }
    const root = contentRef.current
    const total = root ? revealDomMatch(root, findText, findCase, 0) : 0
    setFindResult({ tabId, active: total > 0 ? 1 : -1, total })
    return () => { cancelled = true }
  }, [findOpen, findText, findCase, activeId, activeKind, snap?.findNative])

  const openTabCtx = (e: React.MouseEvent, tabId: number) => {
    e.preventDefault()
    const items: CtxItem[] = [
      { id: 'pin', label: '固定/取消固定' }, { id: 'mute', label: '静音/取消静音' },
      { id: 'duplicate', label: '复制标签页' }, { id: 'close_others', label: '关闭其他标签页' }, { id: 'group_add', label: '加入标签组…' }, { id: 'group_remove', label: '从标签组移出' }, { id: 'reopen', label: '重新打开已关闭标签页' },
    ]
    setCtx({ x: Math.max(8, Math.min(e.clientX, window.innerWidth - 220)), y: Math.max(8, Math.min(e.clientY, window.innerHeight - 180)), kind: 'tab', tabId, items })
  }
  const openBookmarkCtx = (e: React.MouseEvent, bookmark: BookmarkItem) => {
    e.preventDefault()
    const items: CtxItem[] = [
      { id: 'b_open_new', label: '在新标签页中打开' }, { id: 'b_copy_url', label: '复制链接地址' },
      { id: 'b_edit', label: '编辑收藏', disabled: bookmark.id == null }, { id: 'b_remove', label: '移除收藏', danger: true, disabled: bookmark.id == null },
    ]
    setCtx({ x: Math.max(8, Math.min(e.clientX, window.innerWidth - 220)), y: Math.max(8, Math.min(e.clientY, window.innerHeight - 190)), kind: 'bookmark', bookmark, items })
  }
  const onCtxItem = (it: CtxItem) => {
    const c = ctx; setCtx(null)
    if (!c || it.disabled) return
    if (c.kind === 'tab' && c.tabId != null) {
      if (it.id === 'pin') void run(() => tabsSetPinned(c.tabId!, !(tabs.find((t) => t.id === c.tabId)?.pinned ?? false)))
      else if (it.id === 'mute') void run(() => tabsToggleMute(c.tabId!))
      else if (it.id === 'duplicate') void run(() => tabsDuplicate(c.tabId!))
      else if (it.id === 'close_others') void run(() => tabsCloseOthers(c.tabId!))
      else if (it.id === 'group_add') { const cur = tabs.find((t) => t.id === c.tabId)?.groupName || '标签组'; const name = window.prompt('标签组名称（留空取消）', cur); if (name) { const color = window.prompt('标签组颜色（CSS 颜色）', tabs.find((t) => t.id === c.tabId)?.groupColor || '#1565c0') || '#1565c0'; void run(() => tabsSetGroup(c.tabId!, name, color)) } }
      else if (it.id === 'group_remove') void run(() => tabsClearGroup(c.tabId!))
      else if (it.id === 'reopen') void run(() => tabsReopenClosed())
      return
    }
    const b = c.bookmark
    if (!b) return
    if (it.id === 'b_open_new') void run(() => tabsCreate(b.url, false))
    else if (it.id === 'b_copy_url') void run(async () => { await clipboardWrite(b.url); setNotice('链接地址已复制') })
    else if (it.id === 'b_edit') setBookmarkEdit({ ...b })
    else if (it.id === 'b_remove' && b.id != null) void run(async () => { await bookmarkDelete(b.id!); setBmVersion((v) => v + 1); setNotice('收藏已移除') })
  }
  const toggleBookmarkStar = () => { void run(async () => { await bookmarkToggleCurrent(); setBmVersion((v) => v + 1) }) }
  const confirmClearData = () => {
    void run(async () => {
      const opts = { history: clearHistory, downloads: clearDownloads, cache: clearCache, cookies: clearCookies }
      const r = await clearBrowsingData(opts) as any
      setClearDataOpen(false); setBmVersion((v) => v + 1)
      if ((opts.cache || opts.cookies) && r && r.profile === false) setNotice('已清本地历史/下载；缓存/Cookie 未清（没有默认网页）')
      else setNotice('已清除所选浏览数据')
    })
  }
  const saveBookmarkEdit = () => {
    const b = bookmarkEdit
    if (!b || b.id == null) return
    const title = b.title.trim(), url = b.url.trim()
    if (!title || !url) { setErr('收藏标题和网址不能为空'); return }
    void run(async () => {
      await bookmarkUpdate(b.id!, title, url, b.folder ?? '')
      setBookmarkEdit(null); setBmVersion((v) => v + 1); setNotice('收藏已更新')
    })
  }
  const changeSitePermission = (feature: string, decision: string) => {
    if (!siteOrigin) return
    void run(async () => {
      await permissionSet(siteOrigin, feature, decision)
      const rows = await permissionList(siteOrigin)
      setSitePermissions(Array.isArray(rows) ? rows : [])
      setNotice('站点权限已保存')
    })
  }
  const clearSitePermission = (feature: string) => {
    if (!siteOrigin) return
    void run(async () => {
      await permissionReset(siteOrigin, feature)
      const rows = await permissionList(siteOrigin)
      setSitePermissions(Array.isArray(rows) ? rows : [])
      setNotice('站点权限已重置')
    })
  }
  const webCtxAction = (act: string) => {
    const c = webCtx; setWebCtx(null); if (!c) return
    if (act === 'open_new' && c.link) void run(() => tabsCreate(c.link, false))
    else if (act === 'copy_link' && c.link) void run(() => clipboardWrite(c.link))
    else if (act === 'copy_text' && c.selection) void run(() => clipboardWrite(c.selection))
    else if (act === 'search_text' && c.selection) void run(() => tabsCreate('https://www.bing.com/search?q=' + encodeURIComponent(c.selection), false))
    else if (act === 'copy_image' && (c.source || c.link)) void run(() => clipboardWrite(c.source || c.link))
    else if (act === 'open_image' && (c.source || c.link)) void run(() => tabsCreate(c.source || c.link, false))
    else if (act === 'back' && active) void run(() => navBack(active.id))
    else if (act === 'forward' && active) void run(() => navForward(active.id))
    else if (act === 'reload' && active) void run(() => navReload(active.id))
    else if (act === 'print') void run(() => printPage())
    else if (act === 'save_pdf') { const target = window.prompt('保存为 PDF 的路径（留空使用下载目录）', ''); if (target !== null) void run(async () => { const p = await savePdf(target || undefined); setNotice('已保存 PDF：' + p) }) }
  }
  const webCtxItems = webCtx ? (webCtx.kind === 'link'
    ? [['open_new', '在新标签页中打开'], ['copy_link', '复制链接地址'], ...(webCtx.selection ? [['copy_text', '复制所选文字'], ['search_text', '搜索选中文字']] : [])]
    : webCtx.kind === 'image' ? [['copy_image', '复制图片地址'], ['open_image', '在新标签页中打开图片']]
    : (webCtx.kind === 'audio' || webCtx.kind === 'video') ? [['copy_image', '复制媒体地址'], ['open_image', '在新标签页中打开媒体']]
    : webCtx.kind === 'selection' ? [['copy_text', '复制文字'], ['search_text', '搜索选中文字']]
    : [['back', '后退'], ['forward', '前进'], ['reload', '重新加载'], ['print', '打印…'], ['save_pdf', '保存为 PDF']]) : []
  const tabQuery = tabSearchText.trim().toLowerCase()
  const filteredTabs = tabs.filter((t) => `${t.title} ${t.url} ${t.page ?? ''}`.toLowerCase().includes(tabQuery))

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
              className={'eh-tab' + (t.id === snap?.active ? ' eh-tab-active' : '') + (t.pinned ? ' eh-tab-pinned' : '') + (t.private ? ' eh-tab-private' : '')}
              title={t.url || t.title}
              onClick={() => void run(() => tabsActivate(t.id))}
              onDoubleClick={(e) => { if (settings.tab_close_double_click !== false && !(e.target as HTMLElement).closest('.eh-tab-close')) void run(() => tabsClose(t.id)) }}
              onAuxClick={(e) => { if (e.button === 1 && settings.tab_close_middle_click !== false) void run(() => tabsClose(t.id)) }}
              onContextMenu={(e) => openTabCtx(e, t.id)}
              draggable
              onDragStart={(e) => { e.dataTransfer.setData('text/plain', String(t.id)) }}
              onDragOver={(e) => e.preventDefault()}
              onDrop={(e) => { e.preventDefault(); const id = Number(e.dataTransfer.getData('text/plain')); if (id) void run(() => tabsReorder(id, t.index)) }}
            >
              {t.pinned && <span className="eh-tab-pin" aria-label="已固定">★</span>}
              {t.muted && <span className="eh-tab-muted" aria-label="已静音">♪×</span>}
              {t.private && <span className="eh-tab-private-mark" title="私密标签页">私</span>}
              {t.groupName && <span className="eh-tab-group" style={{ background: t.groupColor || undefined }}>{t.groupName}</span>}
              {t.duplicate && <span className="eh-tab-dup" title="重复标签页">重复</span>}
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

        <form className="eh-omnibox" onSubmit={(e) => { e.preventDefault(); void commit(draft) }}>
          <button type="button" className="eh-omni-security" data-testid="site-info-btn" aria-label={active?.kind === 'web' ? '站点信息' : '搜索'} title="站点信息" onClick={() => { if (active?.kind === 'web') setSiteInfoOpen(true) }}>
            <Icon name={active?.kind === 'web' && active.url.startsWith('https://') ? 'lock' : 'warn'} />
          </button>
          <input
            ref={omniboxRef}
            className="eh-omni-input"
            data-testid="omnibox"
            value={draft}
            placeholder="搜索或输入网址"
            aria-label="地址栏"
            onFocus={(e) => { editing.current = true; e.currentTarget.select() }}
            onBlur={() => { editing.current = false; window.setTimeout(() => setAcOpen(false), 120) }}
            onChange={(e) => setDraft(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'ArrowDown' && acOpen && acVisible.length > 0) { e.preventDefault(); setAcIndex((i) => Math.min(i + 1, acVisible.length - 1)) }
              else if (e.key === 'ArrowUp' && acOpen && acVisible.length > 0) { e.preventDefault(); setAcIndex((i) => Math.max(i - 1, 0)) }
              else if (e.key === 'Enter') { e.preventDefault(); if (acOpen && acIndex >= 0 && acVisible[acIndex]) chooseAc(acVisible[acIndex]); else void commit(draft) }
              else if (e.key === 'Escape') { setAcOpen(false); setAcIndex(-1) }
            }}
          />
          {acOpen && acVisible.length > 0 && (
            <div className="eh-ac-list" data-testid="omnibox-suggestions" role="listbox" aria-label="地址栏建议">
              {acVisible.map((it, i) => (
                <div key={String(it.key ?? it.url ?? i)} className={'eh-ac-row' + (i === acIndex ? ' eh-ac-row-active' : '')} role="option" aria-selected={i === acIndex} onMouseDown={(e) => { e.preventDefault(); chooseAc(it) }}>
                  <span className="eh-ac-kind">{it.kind || 'suggestion'}</span>
                  <span className="eh-ac-main"><b>{it.title || it.url}</b><small>{it.url}</small></span>
                  <button className="eh-ac-remove" aria-label="删除这条建议" data-testid={`ac-remove-${i}`} onMouseDown={(e) => removeAc(e, it)}>×</button>
                </div>
              ))}
            </div>
          )}
        </form>

        <button className="eh-iconbtn" data-testid="bookmark-star" aria-label="收藏当前页" title="收藏当前页" onClick={toggleBookmarkStar}>☆</button>
        <button className="eh-iconbtn" aria-label="下载" title="下载" onClick={() => openPage('downloads')}>↓</button>
        <button className="eh-iconbtn" aria-label="历史记录" title="历史记录" onClick={() => openPage('history')}>◷</button>
        <button className="eh-iconbtn" aria-label="收藏" title="收藏" onClick={() => openPage('bookmarks')}>☆</button>
        <button className="eh-iconbtn" aria-label="设置" title="设置" onClick={() => openPage('settings')}>⚙</button>
      </div>

      {showBookmarkBar && (
        <div className="eh-bookmarkbar" data-testid="bookmark-bar" role="toolbar" aria-label="收藏栏">
          {bm.slice(0, 30).map((b, i) => (
            <button key={b.id ?? i} className="eh-bm-item" title={b.url} onClick={() => void run(() => omniboxCommit(b.url))} onContextMenu={(e) => openBookmarkCtx(e, b)}>
              <span className="eh-bm-ico">★</span><span className="eh-bm-title">{b.title || b.url}</span>
            </button>
          ))}
          {bm.length > 30 && <button className="eh-bm-item eh-bm-more" data-testid="bookmark-overflow-btn" title="更多收藏" onClick={() => setBmOverflow((x) => !x)}>» {bm.length - 30}</button>}
          {bm.length === 0 && <span className="eh-bm-empty">暂无收藏</span>}
          {bmOverflow && bm.length > 30 && <div className="eh-bm-overflow" data-testid="bookmark-overflow-panel">{bm.slice(30).map((b, i) => <button key={b.id ?? i} className="eh-bm-item" onClick={() => { setBmOverflow(false); void run(() => omniboxCommit(b.url)) }}>{b.title || b.url}</button>)}</div>}
        </div>
      )}

      {snap?.crashedLastRun ? <div className="eh-recovery-bar" data-testid="crash-recovery-bar">
        <span>上次浏览器异常退出，已尝试恢复上次普通会话；私密标签不会恢复。</span>
        <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="crash-recovery-ack" onClick={() => { void ackCrashRecovery().then(() => setSnap((old) => old ? { ...old, crashedLastRun: false } : old)).catch(() => {}) }}>知道了</button>
      </div> : null}
      {err ? <div data-testid="error-bar" style={{ color: 'var(--error)', fontSize: 12, padding: '2px 8px' }}>命令错误: {err}</div> : null}
      <div ref={contentRef} className="eh-content" style={{ top: contentTop }}>
        {active?.kind === 'newtab' && <NewTabPage onSearch={(q) => commit(q)} onOpenPage={openPage} />}
        {active?.kind === 'web' && <div className="eh-content-placeholder">网站内容由 WebView2 content controller 承载（child HWND 覆盖此区域）</div>}
        {active?.kind === 'internal' && <InternalPage key={active.id} page={active.page ?? 'settings'} />}
      </div>

      {findOpen && (
        <div className="eh-findbar" data-testid="find-bar" style={{ top: baseContentTop + 2 }}>
          <input
            ref={findInputRef}
            data-testid="find-input"
            aria-label="页内查找"
            value={findText}
            onChange={(e) => setFindText(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === 'Enter') { e.preventDefault(); findStep(e.shiftKey ? -1 : 1) }
              else if (e.key === 'Escape') { e.preventDefault(); closeFind() }
            }}
            placeholder="在页面中查找"
          />
          <span data-testid="find-count" aria-live="polite">{findCountText}</span>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="find-prev" aria-label="上一个匹配" title="上一个 (Shift+Enter)" disabled={!findText || currentFind.total === 0 || !!findError} onClick={() => findStep(-1)}>↑</button>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="find-next" aria-label="下一个匹配" title="下一个 (Enter)" disabled={!findText || currentFind.total === 0 || !!findError} onClick={() => findStep(1)}>↓</button>
          <button className={'eh-btn eh-btn-secondary eh-btn-mini eh-find-case' + (findCase ? ' eh-find-case-on' : '')} data-testid="find-case" aria-label="区分大小写" aria-pressed={findCase} title="区分大小写" onClick={() => setFindCase((v) => !v)}>Aa</button>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="find-clear" aria-label="清除" onClick={() => setFindText('')}>×</button>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="find-close" aria-label="关闭查找" onClick={closeFind}>关闭</button>
          {findError && <div className="eh-find-error" data-testid="find-error">{findError}</div>}
        </div>
      )}

      {ctx && (
        <div className="eh-ctxmenu" data-testid="context-menu" style={{ left: ctx.x, top: ctx.y }} role="menu">
          {ctx.items.map((it) => (
            <button key={it.id} role="menuitem" disabled={it.disabled} className={'eh-ctxitem' + (it.danger ? ' eh-ctxitem-danger' : '')} onClick={() => onCtxItem(it)}>{it.label}</button>
          ))}
        </div>
      )}

      {tabSearchOpen && (
        <div className="eh-modal-mask" data-testid="tab-search-modal" onMouseDown={(e) => { if (e.target === e.currentTarget) setTabSearchOpen(false) }}>
          <div className="eh-modal eh-tab-search" role="dialog" aria-modal="true" aria-label="标签页搜索">
            <div className="eh-modal-head"><h2>标签页搜索</h2><button className="eh-iconbtn" aria-label="关闭标签页搜索" onClick={() => setTabSearchOpen(false)}>×</button></div>
            <input
              className="eh-input" data-testid="tab-search-input" autoFocus value={tabSearchText}
              placeholder="搜索标签页标题或网址" aria-label="搜索标签页"
              onChange={(e) => setTabSearchText(e.target.value)}
              onKeyDown={(e) => {
                if (e.key === 'Escape') { e.preventDefault(); setTabSearchOpen(false) }
                else if (e.key === 'Enter' && filteredTabs[0]) {
                  e.preventDefault(); const id = filteredTabs[0].id; setTabSearchOpen(false); void run(() => tabsActivate(id))
                }
              }}
            />
            <div className="eh-tab-search-list">
              {filteredTabs.map((t) => (
                <button key={t.id} className="eh-tab-search-row" data-testid={`tab-search-row-${t.id}`} onClick={() => { setTabSearchOpen(false); void run(() => tabsActivate(t.id)) }}>
                  <span className="eh-tab-search-title">{t.private ? '[私密] ' : ''}{t.title || t.url || '新标签页'}</span>
                  <span className="eh-tab-search-url">{t.url || (t.page ? `ehone://${t.page}` : 'ehone://newtab')}</span>
                </button>
              ))}
              {filteredTabs.length === 0 && <div className="eh-empty">没有匹配的标签页</div>}
            </div>
          </div>
        </div>
      )}

      {clearDataOpen && (
        <div className="eh-modal-mask" data-testid="clear-data-modal" onMouseDown={(e) => { if (e.target === e.currentTarget) setClearDataOpen(false) }}>
          <div className="eh-modal" role="dialog" aria-modal="true" aria-label="清除浏览数据">
            <div className="eh-modal-head"><h2>清除浏览数据</h2><button className="eh-iconbtn" aria-label="关闭清除数据" onClick={() => setClearDataOpen(false)}>×</button></div>
            <label className="eh-check-row"><input type="checkbox" data-testid="clear-history" checked={clearHistory} onChange={(e) => setClearHistory(e.target.checked)} />浏览历史</label>
            <label className="eh-check-row"><input type="checkbox" data-testid="clear-downloads" checked={clearDownloads} onChange={(e) => setClearDownloads(e.target.checked)} />下载记录</label>
            <label className="eh-check-row"><input type="checkbox" data-testid="clear-cache" checked={clearCache} onChange={(e) => setClearCache(e.target.checked)} />缓存（Cache Storage + 磁盘缓存）</label>
            <label className="eh-check-row"><input type="checkbox" data-testid="clear-cookies" checked={clearCookies} onChange={(e) => setClearCookies(e.target.checked)} />Cookie</label>
            <p className="eh-modal-hint">Cookie 与缓存只清除默认 WebView2 配置；私密会话使用独立配置目录，退出应用时自动删除。</p>
            <div className="eh-modal-actions">
              <button className="eh-btn eh-btn-secondary" onClick={() => setClearDataOpen(false)}>取消</button>
              <button className="eh-btn eh-btn-danger" data-testid="clear-confirm" disabled={!clearHistory && !clearDownloads && !clearCache && !clearCookies} onClick={confirmClearData}>清除所选数据</button>
            </div>
          </div>
        </div>
      )}

      {bookmarkEdit && (
        <div className="eh-modal-mask" data-testid="bookmark-edit-modal" onMouseDown={(e) => { if (e.target === e.currentTarget) setBookmarkEdit(null) }}>
          <div className="eh-modal" role="dialog" aria-modal="true" aria-label="编辑收藏">
            <div className="eh-modal-head"><h2>编辑收藏</h2><button className="eh-iconbtn" aria-label="关闭编辑收藏" onClick={() => setBookmarkEdit(null)}>×</button></div>
            <label className="eh-field"><span>标题</span><input className="eh-input" data-testid="bookmark-edit-title" value={bookmarkEdit.title} onChange={(e) => setBookmarkEdit({ ...bookmarkEdit, title: e.target.value })} /></label>
            <label className="eh-field"><span>网址</span><input className="eh-input" data-testid="bookmark-edit-url" value={bookmarkEdit.url} onChange={(e) => setBookmarkEdit({ ...bookmarkEdit, url: e.target.value })} /></label>
            <label className="eh-field"><span>文件夹</span><input className="eh-input" data-testid="bookmark-edit-folder" value={bookmarkEdit.folder ?? ''} onChange={(e) => setBookmarkEdit({ ...bookmarkEdit, folder: e.target.value })} /></label>
            <div className="eh-modal-actions">
              <button className="eh-btn eh-btn-secondary" onClick={() => setBookmarkEdit(null)}>取消</button>
              <button className="eh-btn" data-testid="bookmark-edit-save" onClick={saveBookmarkEdit}>保存</button>
            </div>
          </div>
        </div>
      )}

      {siteInfoOpen && (
        <div className="eh-modal-mask" data-testid="site-info-modal" onMouseDown={(e) => { if (e.target === e.currentTarget) setSiteInfoOpen(false) }}>
          <div className="eh-modal" role="dialog" aria-modal="true" aria-label="站点信息">
            <div className="eh-modal-head"><h2>站点信息</h2><button className="eh-iconbtn" aria-label="关闭站点信息" onClick={() => setSiteInfoOpen(false)}>×</button></div>
            <div className="eh-site-origin" data-testid="site-origin">{siteOrigin || '当前页面没有站点来源'}</div>
            <div className="eh-modal-hint">{active?.url.startsWith('https://') ? 'HTTPS — 连接已加密' : 'HTTP — 连接未加密'}</div>
            <h3>站点权限</h3>
            {PERMISSION_DEFS.map((def) => {
              const row = sitePermissions.find((p) => p.feature === def.feature)
              const cur = row?.decision ?? 'ask'
              return <div className="eh-perm-row" key={def.feature}>
                <span className="eh-perm-label">{def.label}<small>{def.feature}</small></span>
                <span className={'eh-perm-state eh-perm-' + cur} data-testid={`perm-state-${def.feature}`}>{decisionLabel(cur)}</span>
                <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`perm-allow-${def.feature}`} onClick={() => changeSitePermission(def.feature, 'allow')}>允许</button>
                <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`perm-deny-${def.feature}`} onClick={() => changeSitePermission(def.feature, 'deny')}>拒绝</button>
                <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`perm-reset-${def.feature}`} onClick={() => clearSitePermission(def.feature)}>重置</button>
              </div>
            })}
            <p className="eh-modal-hint">权限保存在本机 site_permissions 表；WebView2 PermissionRequested 按这里的设置返回 allow/deny，未设置时默认拒绝。弹窗由 NewWindowRequested 接管，始终在新标签页打开。</p>
            <div className="eh-modal-actions">
              <button className="eh-btn eh-btn-secondary" onClick={() => { setSiteInfoOpen(false); void openPage('permissions') }}>站点权限中心</button>
              <button className="eh-btn" onClick={() => setSiteInfoOpen(false)}>关闭</button>
            </div>
          </div>
        </div>
      )}

      {webCtx && (
        <div className="eh-modal-mask" data-testid="web-context-menu" onMouseDown={(e) => { if (e.target === e.currentTarget) setWebCtx(null) }}>
          <div className="eh-webctx" role="menu">
            <div className="eh-webctx-kind">网页菜单 · {webCtx.kind}</div>
            {webCtxItems.map(([id, label]) => <button key={id} className="eh-ctxitem" data-testid={`webctx-${id}`} onClick={() => webCtxAction(String(id))}>{label}</button>)}
            <button className="eh-ctxitem" onClick={() => setWebCtx(null)}>关闭</button>
          </div>
        </div>
      )}
      {notice && <div className="eh-notice" data-testid="notice" role="status">{notice}</div>}
      {introOpen && <IntroWizard settings={settings} engines={engines} onDone={() => {}} />}
    </div>
  )
}
