export interface BookmarkLike { title: string; url: string; folder?: string }
function esc(s: string): string { return s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;') }
export function bookmarkToNetscapeHtml(items: BookmarkLike[]): string {
  const groups = new Map<string, BookmarkLike[]>()
  for (const b of items) { const k = b.folder || ''; const a = groups.get(k) ?? []; a.push(b); groups.set(k, a) }
  const part = (b: BookmarkLike) => `    <DT><A HREF="${esc(b.url)}">${esc(b.title || b.url)}</A>`
  const rows: string[] = []
  for (const [folder, list] of groups) {
    if (folder) rows.push(`    <DT><H3>${esc(folder)}</H3>`, '    <DL><p>', ...list.map(part), '    </DL><p>')
    else rows.push(...list.map(part))
  }
  return `<!DOCTYPE NETSCAPE-Bookmark-file-1>\n<META HTTP-EQUIV="Content-Type" CONTENT="text/html; charset=UTF-8">\n<TITLE>Ehone Bookmarks</TITLE>\n<H1>Ehone Bookmarks</H1>\n<DL><p>\n${rows.join('\n')}\n</DL><p>\n`
}
export function parseNetscapeBookmarks(html: string): BookmarkLike[] {
  try {
    const doc = new DOMParser().parseFromString(html, 'text/html')
    const out: BookmarkLike[] = []
    let folder = ''
    for (const el of Array.from(doc.querySelectorAll('h3, a[href]'))) {
      if (el.tagName.toLowerCase() === 'h3') { folder = (el.textContent || '').trim(); continue }
      const a = el as HTMLAnchorElement
      const url = a.getAttribute('href') || ''
      if (!url) continue
      out.push({ title: (a.textContent || url).trim(), url, folder })
    }
    return out
  } catch { return [] }
}
export function downloadBookmarkFile(items: BookmarkLike[], filename = 'ehone-bookmarks.html') {
  const blob = new Blob([bookmarkToNetscapeHtml(items)], { type: 'text/html;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url; a.download = filename; a.click()
  URL.revokeObjectURL(url)
}
