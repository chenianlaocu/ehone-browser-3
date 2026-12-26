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

  it('rejects dangerous schemes and keeps nested folders', () => {
    const h = '<DL><DT><A HREF="https://root.test">Root</A><DT><H3>Fav</H3><DL><DT><A HREF="https://fav.test">Fav</A><DT><H3>Sub</H3><DL><DT><A HREF="https://sub.test">Sub</A></DL><DT><A HREF="https://fav2.test">Fav2</A></DL><DT><A HREF="javascript:alert(1)">Bad</A><DT><A HREF="data:text/html,x">Bad2</A><DT><A HREF="https://root2.test">Root2</A></DL>'
    expect(parseNetscapeBookmarks(h)).toEqual([
      { title: 'Root', url: 'https://root.test', folder: '' },
      { title: 'Fav', url: 'https://fav.test', folder: 'Fav' },
      { title: 'Sub', url: 'https://sub.test', folder: 'Fav/Sub' },
      { title: 'Fav2', url: 'https://fav2.test', folder: 'Fav' },
      { title: 'Root2', url: 'https://root2.test', folder: '' },
    ])
  })
