import { useEffect, useState } from 'react'

const TILES = [
  { name: '必应', ch: '必', url: 'https://www.bing.com' },
  { name: '百度', ch: '百', url: 'https://www.baidu.com' },
  { name: '知乎', ch: '知', url: 'https://www.zhihu.com' },
  { name: 'GitHub', ch: 'G', url: 'https://github.com' },
  { name: '哔哩哔哩', ch: '哔', url: 'https://www.bilibili.com' },
  { name: '微博', ch: '微', url: 'https://weibo.com' },
]

function pad(n: number) { return String(n).padStart(2, '0') }

export function NewTabPage({ onSearch, onOpenPage }: { onSearch: (q: string) => void; onOpenPage?: (page: string) => void }) {
  const [now, setNow] = useState(new Date())
  const [q, setQ] = useState('')

  useEffect(() => {
    const t = window.setInterval(() => setNow(new Date()), 1000)
    return () => window.clearInterval(t)
  }, [])

  const hh = pad(now.getHours())
  const mm = pad(now.getMinutes())
  const date = `${now.getFullYear()}年${now.getMonth() + 1}月${now.getDate()}日 星期${'日一二三四五六'[now.getDay()]}`
  const h = now.getHours()
  const greeting = h < 6 ? '夜深了' : h < 12 ? '早上好' : h < 18 ? '下午好' : '晚上好'

  const submit = (e: React.FormEvent) => {
    e.preventDefault()
    if (q.trim()) onSearch(q.trim())
  }

  return (
    <div className="eh-newtab" data-testid="newtab-page">
      <div className="eh-newtab-clock">{hh}:{mm}</div>
      <div className="eh-newtab-date">{date}</div>
      <div className="eh-newtab-greeting">{greeting}，欢迎回来</div>
      <form className="eh-newtab-search" onSubmit={submit}>
        <input
          data-testid="newtab-search"
          autoFocus
          value={q}
          onChange={(e) => setQ(e.target.value)}
          placeholder="搜索或输入网址"
          aria-label="搜索或输入网址"
        />
        <button type="submit" aria-label="搜索">搜索</button>
      </form>
      <div className="eh-newtab-tiles">
        {TILES.map((t) => (
          <button key={t.name} className="eh-newtab-tile" onClick={() => onSearch(t.url)} title={t.url}>
            <span className="av">{t.ch}</span>
            <span>{t.name}</span>
          </button>
        ))}
      </div>
      <div className="eh-newtab-foot">Ehone Browser 3.0 · S2 数据底座 · <button className="eh-newtab-link" onClick={() => onOpenPage?.('settings')}>设置</button> · <button className="eh-newtab-link" onClick={() => onOpenPage?.('history')}>历史</button> · <button className="eh-newtab-link" onClick={() => onOpenPage?.('bookmarks')}>收藏</button> · <button className="eh-newtab-link" onClick={() => onOpenPage?.('downloads')}>下载</button> · <button className="eh-newtab-link" onClick={() => onOpenPage?.('version')}>版本</button></div>
    </div>
  )
}
