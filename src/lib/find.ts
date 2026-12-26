export function countMatches(text: string, query: string, caseSensitive = false): number {
  if (!query) return 0
  const t = caseSensitive ? text : text.toLowerCase()
  const q = caseSensitive ? query : query.toLowerCase()
  if (!q) return 0
  let n = 0, i = 0
  while ((i = t.indexOf(q, i)) >= 0) { n++; i += q.length }
  return n
}

/** Select+scroll the nth match inside a DOM container (used only for shell-rendered internal pages). */
export function revealDomMatch(root: HTMLElement, query: string, caseSensitive: boolean, index: number): number {
  const text = typeof root.innerText === 'string' ? root.innerText : (root.textContent ?? '')
  const total = countMatches(text, query, caseSensitive)
  if (!query || total === 0) { window.getSelection()?.removeAllRanges(); return 0 }
  const idx = ((index % total) + total) % total
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT)
  const needle = caseSensitive ? query : query.toLowerCase()
  let seen = 0
  let node = walker.nextNode()
  while (node) {
    const value = node.nodeValue ?? ''
    const hay = caseSensitive ? value : value.toLowerCase()
    let from = 0
    while (true) {
      const at = hay.indexOf(needle, from)
      if (at < 0) break
      if (seen === idx) {
        const range = document.createRange()
        range.setStart(node, at); range.setEnd(node, at + query.length)
        const sel = window.getSelection()
        sel?.removeAllRanges(); sel?.addRange(range)
        const parent = node.parentElement
        if (parent && typeof parent.scrollIntoView === 'function') parent.scrollIntoView({ block: 'center' })
        return total
      }
      seen++
      from = at + Math.max(1, needle.length)
    }
    node = walker.nextNode()
  }
  return total
}
