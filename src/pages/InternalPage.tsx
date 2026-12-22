import { useEffect, useState } from 'react'
import { internalSnapshot, historyClear, historyDelete, bookmarkDelete, openInternal, restartIntro } from '../ipc/commands'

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
    return <div className="eh-internal" data-testid="internal-settings">
      <h1>设置</h1>
      <div className="eh-kv"><b>搜索引擎</b><span>{st.search_engine}</span></div>
      <div className="eh-kv"><b>主页</b><span>{st.homepage}</span></div>
      <div className="eh-kv"><b>默认缩放</b><span>{st.default_zoom}</span></div>
      <div className="eh-kv"><b>主题模式</b><span>{st.theme_mode}</span></div>
      <div className="eh-kv"><b>恢复上次会话</b><span>{String(st.restore_last_session)}</span></div>
      <p className="eh-muted">S2 v1：设置页只读展示（编辑控件 S3）。</p>
      <button data-testid="restart-intro" onClick={async () => { await restartIntro(); await load() }}>重新开始引导</button>
    </div>
  }
  if (page === 'history') {
    const items: any[] = data.items ?? []
    return <div className="eh-internal" data-testid="internal-history">
      <h1>历史记录 <small>{items.length} 条</small></h1>
      <button onClick={async () => { await historyClear(); await load() }}>清空</button>
      <div className="eh-list">
        {items.slice(0, 200).map((h) => (
          <div className="eh-row" key={h.id}>
            <div className="eh-row-main"><div className="t">{h.title}</div><div className="m">{h.url}</div></div>
            <span className="m">{fmtTime(h.last_visit_at)} · {h.visit_count} 次</span>
            <button onClick={async () => { await historyDelete(h.id); await load() }}>删除</button>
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
          <button onClick={async () => { await bookmarkDelete(b.id); await load() }}>删除</button>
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
      <div className="eh-list">{items.map((p) => <div className="eh-row" key={p}><span className="t">{p}</span><button onClick={() => openInternal(p)}>打开</button></div>)}</div></div>
  }
  return <div className="eh-internal"><h1>内部页面</h1><p>{page}</p></div>
}
