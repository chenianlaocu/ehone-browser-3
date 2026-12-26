import { describe, it, expect } from 'vitest'
import { bookmarkToNetscapeHtml, parseNetscapeBookmarks } from '../lib/bookmarkHtml'

describe('bookmark HTML import/export', () => {
  it('roundtrips Netscape bookmark format', () => {
    const html = bookmarkToNetscapeHtml([{ title: 'A & B', url: 'https://a.test/x?a=1&b=2', folder: 'work' }])
    expect(html).toContain('NETSCAPE-Bookmark-file-1')
    const rows = parseNetscapeBookmarks(html)
    expect(rows).toEqual([{ title: 'A & B', url: 'https://a.test/x?a=1&b=2', folder: 'work' }])
  })
  it('parses standard Chrome bookmark export', () => {
    const h = '<DL><DT><H3>Fav</H3><DL><DT><A HREF="https://x.test">X</A></DL></DL>'
    expect(parseNetscapeBookmarks(h)).toEqual([{ title: 'X', url: 'https://x.test', folder: 'Fav' }])
  })
})
