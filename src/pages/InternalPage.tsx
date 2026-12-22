import { useEffect, useState } from 'react'
import { internalSnapshot, historyClear, historyDelete, bookmarkDelete, openInternal, restartIntro, settingsSetPatch, shortcutsCheck } from '../ipc/commands'

function fmtTime(ts: number) { try { return new Date(ts * 1000).toLocaleString('zh-CN') } catch { return String(ts) } }

export function InternalPage({ page }: { page: string }) {
  const [data, setData] = useState<any>(null)
  const [err, setErr] = useState('')
  const load = async () => { try { setData(await internalSnapshot(page)) } catch (e) { setErr(String(e)) } }
  useEffect(() => { void load() }, [page])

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
        <label className="eh-form-row"><span className="lbl">默认缩放</span><input className="eh-input" data-testid="set-default-zoom" type="number" step="0.05" defaultValue={st.default_zoom ?? 1.05} onBlur={(e) => void save({ default_zoom: Number(e.target.value) })} /></label>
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
        {chk('encrypt_user_data', '加密用户数据（旧假加密已停用）')}
      </div>
      <div className="eh-card"><h2>快捷键</h2>
        <textarea data-testid="set-shortcuts-json" className="eh-input" defaultValue={JSON.stringify(st.shortcuts ?? {})} rows={3} style={{ width: '100%' }} />
        <button className="eh-btn eh-btn-secondary eh-btn-mini" onClick={async () => { try { const el = document.querySelector('[data-testid="set-shortcuts-json"]') as HTMLTextAreaElement; const o = JSON.parse(el.value || '{}'); const r = await shortcutsCheck(o); if (!r.valid) { setErr(String(r.messages?.join('；') ?? '快捷键冲突')); return } await save({ shortcuts: o }) } catch (e) { setErr('快捷键 JSON: ' + String(e)) } }}>应用快捷键</button>
      </div>
      <div className="eh-card"><h2>版本信息</h2><div className="eh-kv"><b>WebView2 Runtime</b><span>{data.runtimeVersion}</span></div></div>
      <button className="eh-btn eh-btn-secondary eh-btn-mini" data-testid="restart-intro" onClick={async () => { await restartIntro(); await load() }}>重新开始引导</button>
    </div>
  }  if (page === 'history') {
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
    return <div className="eh-internal" data-testid="internal-bookmarks">
      <h1>收藏 <small>{items.length} 条</small></h1>
      <div className="eh-list">{items.map((b) => (
        <div className="eh-row" key={b.id}>
          <div className="eh-row-main"><div className="t">{b.title}</div><div className="m">{b.url}</div></div>
          <button className="eh-btn eh-btn-danger eh-btn-mini" onClick={async () => { await bookmarkDelete(b.id); await load() }}>删除</button>
        </div>))}
        {items.length === 0 && <div className="eh-empty">暂无收藏</div>}
      </div>
    </div>
  }
  if (page === 'downloads') {
    const items: any[] = data.items ?? []
    return <div className="eh-internal" data-testid="internal-downloads">
      <h1>下载 <small>{items.length} 条</small></h1>
      <div className="eh-list">{items.map((d) => (<div className="eh-row" key={d.id}><div className="eh-row-main"><div className="t">{d.title}</div><div className="m">{d.url}</div></div><span>{d.state}</span></div>))}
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
