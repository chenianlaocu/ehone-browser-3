import { useCallback, useEffect, useRef, useState } from 'react'
import { listen } from '@tauri-apps/api/event'
import {
  internalSnapshot, historyClear, historyDelete, bookmarkDelete, bookmarkUpdate, bookmarkImportItems, openInternal,
  restartIntro, settingsSetPatch, shortcutsCheck, permissionReset, downloadAction, downloadRetry, downloadOpen, bookmarkDedupe, bookmarkReorder,
} from '../ipc/commands'
import { DEFAULT_SHORTCUTS, SHORTCUT_DEFS, chordFromEvent, isReservedChord, normalizeShortcuts } from '../lib/shortcuts'
import { decisionLabel, permissionLabel } from '../lib/permissions'
import { downloadBookmarkFile, parseNetscapeBookmarks } from '../lib/bookmarkHtml'

function fmtTime(ts: number) { try { return new Date(ts * 1000).toLocaleString('zh-CN') } catch { return String(ts) } }
function fmtBytes(n: number) { if (!n || n <= 0) return '—'; if (n < 1024) return n + ' B'; if (n < 1048576) return (n / 1024).toFixed(1) + ' KB'; return (n / 1048576).toFixed(1) + ' MB' }

function ShortcutEditor({ value, onSave }: { value: Record<string, string>; onSave: (v: Record<string, string>) => Promise<void> }) {
  const [draft, setDraft] = useState<Record<string, string>>(() => normalizeShortcuts(value))
  const [recording, setRecording] = useState<string | null>(null)
  const [msg, setMsg] = useState('')
  const [saving, setSaving] = useState(false)
  const keyRefs = useRef<Record<string, HTMLButtonElement | null>>({})
  const valueKey = SHORTCUT_DEFS.map((d) => `${d.action}:${String(value?.[d.action] ?? '')}`).join('|')

  useEffect(() => { setDraft(normalizeShortcuts(value)) }, [valueKey])
  useEffect(() => { if (recording) keyRefs.current[recording]?.focus() }, [recording])

  const recordKey = (e: React.KeyboardEvent, action: string) => {
    if (recording !== action) return
    e.preventDefault(); e.stopPropagation()
    if (e.key === 'Escape') { setRecording(null); return }
    if (e.key === 'Backspace' && !e.ctrlKey && !e.altKey && !e.shiftKey) {
      setDraft((d) => ({ ...d, [action]: '' })); setRecording(null); setMsg(''); return
    }
    if (['Control', 'Shift', 'Alt', 'Meta', 'OS', 'Win'].includes(e.key)) return
    const chord = chordFromEvent(e)
    if (isReservedChord(chord)) {
      setRecording(null); setMsg(`“${chord}”是浏览器保留快捷键，请换一个组合。`); return
    }
    setDraft((d) => ({ ...d, [action]: chord })); setRecording(null); setMsg('')
  }
  const apply = async () => {
    setSaving(true); setMsg('')
    try {
      const r = await shortcutsCheck(draft)
      if (!r || r.valid !== true) { setMsg(String(r?.messages?.join('；') ?? '快捷键校验失败')); return }
      await onSave(draft); setMsg('快捷键已保存')
    } catch (e) { setMsg('快捷键保存失败：' + String(e)) }
    finally { setSaving(false) }
  }
  return <div className="eh-shortcut-editor" data-testid="shortcut-editor">
    {SHORTCUT_DEFS.map((d) => (
      <div className="eh-shortcut-row" key={d.action}>
        <span className="eh-shortcut-label"><b>{d.label}</b><small>{d.action}</small></span>
        <button
          ref={(el) => { keyRefs.current[d.action] = el }}
          className="eh-input eh-shortcut-key" data-testid={`set-shortcut-${d.action}`}
          data-shortcut-recording={recording === d.action ? 'true' : undefined}
          onClick={() => { setRecording(d.action); setMsg('') }}
          onKeyDown={(e) => recordKey(e, d.action)}
          onBlur={() => { if (recording === d.action) setRecording(null) }}
        >{recording === d.action ? '请按下快捷键…' : (draft[d.action] || '未设置')}</button>
        <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`record-shortcut-${d.action}`} onClick={() => { setRecording(recording === d.action ? null : d.action); setMsg('') }}>{recording === d.action ? '取消' : '录制'}</button>
      </div>
    ))}
    <div className="eh-shortcut-actions">
      <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="shortcut-reset" onClick={() => { setDraft({ ...DEFAULT_SHORTCUTS }); setRecording(null); setMsg('') }}>恢复默认</button>
      <button className="eh-btn eh-btn-mini" data-testid="shortcut-apply" disabled={saving} onClick={() => void apply()}>{saving ? '保存中…' : '应用快捷键'}</button>
    </div>
    {msg && <div className="eh-shortcut-msg" data-testid="shortcut-msg" role="alert">{msg}</div>}
    <p className="eh-modal-hint">点击键位或“录制”后直接按组合键；Backspace 清空，Esc 取消。F11、F12、Alt+Home、Ctrl+0/±/1–9 为浏览器保留键，不能被覆盖。</p>
  </div>
}

export function InternalPage({ page }: { page: string }) {
  const [data, setData] = useState<any>(null)
  const [err, setErr] = useState('')
  const [editingBookmark, setEditingBookmark] = useState<any | null>(null)
  const [formMsg, setFormMsg] = useState('')
  const [bookmarkFolder, setBookmarkFolder] = useState('all')
  const load = useCallback(async () => {
    try { setData(await internalSnapshot(page)); setErr('') } catch (e) { setErr(String(e)) }
  }, [page])
  useEffect(() => { void load() }, [load])
  useEffect(() => {
    let alive = true
    const uns: Array<() => void> = []
    const add = async (name: string) => {
      try { const un = await listen(name, () => { if (alive) void load() }); if (alive) uns.push(un); else un?.() } catch { /* ignore */ }
    }
    void add('bookmarks://changed'); void add('data://cleared'); void add('downloads://changed')
    return () => { alive = false; for (const un of uns) { try { un() } catch { /* ignore */ } } }
  }, [load])

  if (err) return <div className="eh-internal"><p>加载失败：{err}</p></div>
  if (!data) return <div className="eh-internal"><p>加载中…</p></div>

  if (page === 'settings') {
    const st = data.settings ?? {}
    const save = async (patch: any) => { try { await settingsSetPatch(patch); await load() } catch (e) { setErr(String(e)) } }
    const engs = ['bing', 'baidu', 'google', '360', 'sogou', 'ddg', 'yandex']
    const chk = (key: string, label: string) => <label className="eh-form-row"><input type="checkbox" defaultChecked={!!st[key]} onChange={(e) => void save({ [key]: e.target.checked })} />{label}</label>
    return <div className="eh-internal" data-testid="internal-settings">
      <h1>设置</h1>
      <div className="eh-card"><h2>基础</h2>
        <label className="eh-form-row"><span className="lbl">主页</span><input className="eh-input" data-testid="set-homepage" defaultValue={st.homepage ?? ''} onBlur={(e) => void save({ homepage: e.target.value })} /></label>
        <label className="eh-form-row"><span className="lbl">搜索引擎</span><select data-testid="set-search-engine" value={String(st.search_engine ?? 'bing')} onChange={(e) => void save({ search_engine: e.target.value })}>{engs.map((x) => <option key={x} value={x}>{x}</option>)}</select></label>
        <label className="eh-form-row"><span className="lbl">搜索模板</span><input key={String(st.search_template_custom ?? '')} className="eh-input" data-testid="set-search-template" defaultValue={st.search_template_custom ?? ''} placeholder="留空使用内置；例如 https://example.com/?q={}" onBlur={(e) => { const v = e.target.value.trim(); if (v && (!/^https?:\/\//.test(v) || !v.includes('{}'))) { setFormMsg('模板需为 http(s) 且包含 {}'); return } void save({ search_template_custom: e.target.value }) }} /></label>
        <div className="eh-form-row"><span className="lbl">恢复默认</span><button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="search-template-reset" onClick={() => void save({ search_template_custom: '' })}>清空自定义模板</button></div>
        <label className="eh-form-row"><span className="lbl">默认缩放</span><input className="eh-input" data-testid="set-default-zoom" type="number" step="0.05" defaultValue={st.default_zoom ?? 1.05} onBlur={(e) => void save({ default_zoom: Number(e.target.value) })} /></label>
        <label className="eh-form-row"><span className="lbl">下载位置</span><input className="eh-input" data-testid="set-download-dir" defaultValue={st.download_dir ?? ''} placeholder="留空使用默认下载目录" onBlur={(e) => void save({ download_dir: e.target.value })} /></label>
        <div className="eh-form-row"><span className="lbl">站点权限</span><button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="open-permissions-page" onClick={() => void openInternal('permissions')}>打开站点权限中心</button></div>
      </div>
      <div className="eh-card"><h2>主题与外观</h2>
        <label className="eh-form-row"><span className="lbl">主题模式</span><select data-testid="set-theme-mode" value={String(st.theme_mode ?? 'system')} onChange={(e) => void save({ theme_mode: e.target.value })}><option value="system">跟随系统</option><option value="light">浅色</option><option value="dark">深色</option><option value="schedule">定时</option></select></label>
        <label className="eh-form-row"><span className="lbl">定时开始</span><input className="eh-input" type="time" defaultValue={st.theme_schedule_start ?? '20:00'} onBlur={(e) => void save({ theme_schedule_start: e.target.value })} /></label>
        <label className="eh-form-row"><span className="lbl">定时结束</span><input className="eh-input" type="time" defaultValue={st.theme_schedule_end ?? '07:00'} onBlur={(e) => void save({ theme_schedule_end: e.target.value })} /></label>
        <label className="eh-form-row"><span className="lbl">字号</span><input className="eh-input" data-testid="set-font-size" type="number" defaultValue={st.font_size ?? 14} onBlur={(e) => void save({ font_size: Number(e.target.value) })} /></label>
        <label className="eh-form-row"><span className="lbl">自定义字体</span><input className="eh-input" data-testid="set-font-family" defaultValue={st.custom_font_family ?? ''} onBlur={(e) => void save({ custom_font_family: e.target.value })} /></label>
      </div>
      <div className="eh-card"><h2>标签页</h2>
        {chk('show_bookmark_bar', '显示收藏栏')}
        {chk('vertical_tabs', '垂直标签页')}
        {chk('tab_close_double_click', '双击关闭标签页')}
        {chk('tab_close_middle_click', '中键关闭标签页')}
        {chk('tab_hover_preview', '悬停预览')}
        {chk('tab_sleep_enabled', '标签休眠')}
      </div>
      <div className="eh-card"><h2>开发者工具 / DNS</h2>
        <label className="eh-form-row"><span className="lbl">DevTools 模式</span><select data-testid="set-devtools-mode" value={String(st.devtools_mode ?? 'builtin')} onChange={(e) => void save({ devtools_mode: e.target.value })}><option value="builtin">内建</option><option value="disabled">禁用</option></select></label>
        <label className="eh-form-row"><span className="lbl">DNS 模式</span><select value={String(st.dns_mode ?? 'system')} onChange={(e) => void save({ dns_mode: e.target.value })}><option value="system">系统</option><option value="custom">自定义</option></select></label>
        <label className="eh-form-row"><span className="lbl">DNS 服务器</span><input className="eh-input" defaultValue={st.dns_server ?? ''} onBlur={(e) => void save({ dns_server: e.target.value })} /></label>
        <label className="eh-form-row"><span className="lbl">DoH 服务器</span><input className="eh-input" defaultValue={st.doh_server ?? ''} onBlur={(e) => void save({ doh_server: e.target.value })} /></label>
      </div>
      <div className="eh-card"><h2>会话与隐私</h2>
        {chk('restore_last_session', '启动时恢复上次会话')}
        {chk('save_cookies', '保存登录状态（Cookie）')}
      </div>
      <div className="eh-card"><h2>快捷键</h2>
        <ShortcutEditor value={st.shortcuts ?? {}} onSave={async (v) => { await save({ shortcuts: v }) }} />
      </div>
      <div className="eh-card"><h2>版本信息</h2><div className="eh-kv"><b>WebView2 Runtime</b><span>{data.runtimeVersion}</span></div></div>
      <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="restart-intro" onClick={async () => { await restartIntro(); await load() }}>重新开始引导</button>
    </div>
  }
  if (page === 'permissions') {
    const items: any[] = data.items ?? []
    return <div className="eh-internal" data-testid="internal-permissions">
      <h1>站点权限 <small>{items.length} 条</small></h1>
      <p className="eh-modal-hint">按站点保存的权限决策；未设置的请求默认拒绝。WebView2 的 PermissionRequested 会使用这里的设置。</p>
      <div className="eh-list">{items.map((p) => (
        <div className="eh-row" key={p.origin + '|' + p.feature}>
          <div className="eh-row-main"><div className="t">{permissionLabel(p.feature)} · {decisionLabel(p.decision)}</div><div className="m">{p.origin}</div></div>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" onClick={async () => { await permissionReset(p.origin, p.feature); await load() }}>重置</button>
        </div>))}
        {items.length === 0 && <div className="eh-empty">暂无站点权限记录</div>}
      </div>
    </div>
  }
  if (page === 'history') {
    const items: any[] = data.items ?? []
    return <div className="eh-internal" data-testid="internal-history">
      <h1>历史记录 <small>{items.length} 条</small></h1>
      <button className="eh-btn eh-btn-danger eh-btn-mini" onClick={async () => { await historyClear(); await load() }}>清空</button>
      <div className="eh-list">
        {items.slice(0, 200).map((h) => (
          <div className="eh-row" key={h.id}>
            <div className="eh-row-main"><div className="t">{h.title}</div><div className="m">{h.url}</div></div>
            <span className="m">{fmtTime(h.last_visit_at)} · {h.visit_count} 次</span>
            <button className="eh-btn eh-btn-danger eh-btn-mini" onClick={async () => { await historyDelete(h.id); await load() }}>删除</button>
          </div>
        ))}
        {items.length === 0 && <div className="eh-empty">暂无历史记录</div>}
      </div>
    </div>
  }

  if (page === 'bookmarks') {
    const items: any[] = data.items ?? []
    const folders = Array.from(new Set(items.map((b) => String(b.folder ?? '')).filter(Boolean)))
    const visible = bookmarkFolder === 'all' ? items : items.filter((b) => String(b.folder ?? '') === bookmarkFolder)
    const saveBookmarkOrder = async (ids: number[]) => { await bookmarkReorder(ids); await load() }
    const saveEdit = async () => {
      if (!editingBookmark) return
      const title = String(editingBookmark.title ?? '').trim(), url = String(editingBookmark.url ?? '').trim()
      if (!title || !url) { setFormMsg('收藏标题和网址不能为空'); return }
      try { await bookmarkUpdate(editingBookmark.id, title, url, editingBookmark.folder ?? ''); setEditingBookmark(null); setFormMsg(''); await load() } catch (e) { setFormMsg(String(e)) }
    }
    return <div className="eh-internal" data-testid="internal-bookmarks">
      <h1>收藏 <small>{visible.length}/{items.length} 条</small></h1>
      <div className="eh-bookmark-tools">
        <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="bookmark-dedupe" onClick={async () => { const n = await bookmarkDedupe(); setFormMsg(`已清理 ${n} 条重复收藏`); await load() }}>清理重复</button>
        <label>文件夹 <select data-testid="bookmark-folder-filter" className="eh-input" value={bookmarkFolder} onChange={(e) => setBookmarkFolder(e.target.value)}><option value="all">全部</option>{folders.map((f) => <option key={f} value={f}>{f}</option>)}</select></label>
        <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="bookmark-export-html" onClick={() => downloadBookmarkFile(items)}>导出 HTML</button>
        <label className="eh-btn eh-btn-secondary eh-btn-mini">导入 HTML<input type="file" accept=".html,.htm" data-testid="bookmark-import-file" style={{ display: 'none' }} onChange={async (e) => { const f = e.target.files?.[0]; if (!f) return; if (f.size > 2 * 1024 * 1024) { setFormMsg('文件超过 2MB 上限'); return } const rows = parseNetscapeBookmarks(await f.text()); const r = await bookmarkImportItems(rows); setFormMsg(`已导入 ${r?.imported ?? 0} 条，跳过重复 ${r?.skipped ?? 0} 条，拒绝无效 ${r?.invalid ?? 0} 条`); await load(); e.target.value = '' }} /></label>
      </div>
      {formMsg && <div className="eh-shortcut-msg" data-testid="bookmark-import-msg" role="status">{formMsg}</div>}
      <div className="eh-list">{visible.map((b, idx) => (
        <div className="eh-row" key={b.id} draggable onDragStart={(e) => e.dataTransfer.setData('text/plain', String(idx))} onDragOver={(e) => e.preventDefault()} onDrop={(e) => { e.preventDefault(); const from = Number(e.dataTransfer.getData('text/plain')); const next = [...visible]; if (from >= 0 && from < next.length) { const [m] = next.splice(from, 1); next.splice(idx, 0, m); setFormMsg('排序已应用（本地）'); void saveBookmarkOrder(next.map((x) => x.id)) } }}>
          <div className="eh-row-main"><div className="t">{b.title} <small>{b.folder || ''}</small></div><div className="m">{b.url}</div></div>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`bookmark-edit-${b.id}`} onClick={() => { setFormMsg(''); setEditingBookmark({ ...b }) }}>编辑</button>
          <button className="eh-btn eh-btn-danger eh-btn-mini" onClick={async () => { await bookmarkDelete(b.id); await load() }}>删除</button>
        </div>))}
        {visible.length === 0 && <div className="eh-empty">暂无收藏</div>}
      </div>
      {editingBookmark && (
        <div className="eh-modal-mask" data-testid="internal-bookmark-edit-modal" onMouseDown={(e) => { if (e.target === e.currentTarget) setEditingBookmark(null) }}>
          <div className="eh-modal" role="dialog" aria-modal="true" aria-label="编辑收藏">
            <div className="eh-modal-head"><h2>编辑收藏</h2><button className="eh-iconbtn" aria-label="关闭编辑收藏" onClick={() => setEditingBookmark(null)}>×</button></div>
            <label className="eh-field"><span>标题</span><input className="eh-input" data-testid="internal-bookmark-edit-title" value={editingBookmark.title ?? ''} onChange={(e) => setEditingBookmark({ ...editingBookmark, title: e.target.value })} /></label>
            <label className="eh-field"><span>网址</span><input className="eh-input" data-testid="internal-bookmark-edit-url" value={editingBookmark.url ?? ''} onChange={(e) => setEditingBookmark({ ...editingBookmark, url: e.target.value })} /></label>
            <label className="eh-field"><span>文件夹</span><input className="eh-input" data-testid="internal-bookmark-edit-folder" value={editingBookmark.folder ?? ''} onChange={(e) => setEditingBookmark({ ...editingBookmark, folder: e.target.value })} /></label>
            {formMsg && <div className="eh-shortcut-msg" role="alert">{formMsg}</div>}
            <div className="eh-modal-actions">
              <button className="eh-btn eh-btn-secondary" onClick={() => { setEditingBookmark(null); setFormMsg('') }}>取消</button>
              <button className="eh-btn" data-testid="internal-bookmark-edit-save" onClick={() => void saveEdit()}>保存</button>
            </div>
          </div>
        </div>
      )}
    </div>
  }
  if (page === 'downloads') {
    const items: any[] = data.items ?? []
    const stateLabel: Record<string, string> = { in_progress: '下载中', completed: '已完成', interrupted: '已中断' }
    return <div className="eh-internal" data-testid="internal-downloads">
      <h1>下载 <small>{items.length} 条</small></h1>
      <div className="eh-list">{items.map((d) => {
        const pct = d.total > 0 ? Math.min(100, Math.round(Number(d.received || 0) * 100 / Number(d.total))) : 0
        return <div className="eh-row" key={d.id}>
          <div className="eh-row-main"><div className="t">{d.title || d.url}</div><div className="m">{d.url}</div>
            <div className="eh-dl-meta"><span>{stateLabel[d.state] || d.state}</span> · <span>{fmtBytes(Number(d.received || 0))} / {fmtBytes(Number(d.total || 0))}</span> · <span>{pct}%</span></div>
            <div className="eh-dl-progress"><div style={{ width: pct + '%' }} /></div>
          </div>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`download-pause-${d.id}`} onClick={async () => { await downloadAction(String(d.id), 'pause'); await load() }}>暂停</button>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`download-resume-${d.id}`} onClick={async () => { await downloadAction(String(d.id), 'resume'); await load() }}>继续</button>
          <button className="eh-btn eh-btn-danger eh-btn-mini" data-testid={`download-cancel-${d.id}`} onClick={async () => { await downloadAction(String(d.id), 'cancel'); await load() }}>取消</button>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`download-retry-${d.id}`} onClick={async () => { await downloadRetry(String(d.id)); await load() }}>重试</button>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`download-open-${d.id}`} onClick={async () => { await downloadOpen(String(d.id)); }}>打开</button>
          <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid={`download-folder-${d.id}`} onClick={async () => { await downloadOpen(String(d.id), true); }}>所在目录</button>
        </div>
      })}
        {items.length === 0 && <div className="eh-empty">暂无下载记录</div>}</div>
    </div>
  }
  if (page === 'version') {
    return <div className="eh-internal" data-testid="internal-version">
      <h1>版本信息</h1>
      <div className="eh-kv"><b>应用</b><span>{data.appName} {data.appVersion}</span></div>
      <div className="eh-kv"><b>WebView2 Runtime</b><span>{data.runtimeVersion}</span></div>
      <div className="eh-kv"><b>SQLite schema</b><span>{data.schemaVersion}</span></div>
    </div>
  }
  if (page === 'pages') {
    const items: string[] = data.items ?? []
    return <div className="eh-internal" data-testid="internal-pages"><h1>内部页面列表</h1>
      <div className="eh-list">{items.map((p) => <div className="eh-row" key={p}><span className="t">{p}</span><button className="eh-btn eh-btn-secondary eh-btn-mini" onClick={() => openInternal(p)}>打开</button></div>)}</div></div>
  }
  return <div className="eh-internal"><h1>内部页面</h1><p>{page}</p></div>
}
