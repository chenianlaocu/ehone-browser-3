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
function decodeHtml(s: string): string {
  return s.replace(/&amp;/g, '&').replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&#39;/g, "'")
}
export function isSafeBookmarkUrl(raw: string): boolean {
  try { const u = new URL(raw); return u.protocol === 'http:' || u.protocol === 'https:' } catch { return false }
}
export function parseNetscapeBookmarks(html: string): BookmarkLike[] {
  const out: BookmarkLike[] = []
  const re = /<dl[^>]*>|<\/dl>|<h3[^>]*>([\s\S]*?)<\/h3>|<a\b[^>]*href\s*=\s*(?:"([^"]*)"|'([^']*)'|([^\s>]+))[^>]*>([\s\S]*?)<\/a>/gi
  const stack: string[] = []
  let pending = ''
  let m: RegExpExecArray | null
  while ((m = re.exec(html)) !== null) {
    const tok = m[0].toLowerCase()
    if (tok.startsWith('<dl')) stack.push(pending)
    else if (tok.startsWith('</dl')) stack.pop()
    else if (tok.startsWith('<h3')) pending = decodeHtml((m[1] || '').replace(/<[^>]+>/g, '')).trim()
    else {
      const href = decodeHtml(m[2] ?? m[3] ?? m[4] ?? '').trim()
      const title = decodeHtml((m[5] || '').replace(/<[^>]+>/g, '')).trim()
      if (isSafeBookmarkUrl(href)) out.push({ title: title || href, url: href, folder: stack.filter(Boolean).join('/') })
      pending = ''
    }
  }
  return out
}
export function downloadBookmarkFile(items: BookmarkLike[], filename = 'ehone-bookmarks.html') {
  const blob = new Blob([bookmarkToNetscapeHtml(items)], { type: 'text/html;charset=utf-8' })
  const url = URL.createObjectURL(blob)
  const a = document.createElement('a')
  a.href = url; a.download = filename; a.click()
  URL.revokeObjectURL(url)
}
