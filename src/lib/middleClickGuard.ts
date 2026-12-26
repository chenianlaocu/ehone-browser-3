/**
 * Ehone Browser 3.0 — scope native middle-click autoscroll to scrollable internal pages.
 *
 * The main Tauri WebView2 hosts the trusted React shell: tab strip, toolbar, omnibox and the
 * internal pages (settings / history / bookmarks / downloads / version / pages), rendered in
 * `.eh-content`. Blink starts MiddleClickAutoscroll after an unprevented middle-button
 * `mousedown`. On chrome UI — or on an internal page that does not overflow — that would latch
 * the whole shell into autoscroll mode with nothing legitimate to scroll, so we cancel it.
 * Inside an actually scrollable `.eh-content` we let the event through: built-in pages then get
 * the same native middle-click scroll as regular web pages (each page tab is its own WebView2).
 *
 * Blink only checks whether the mousedown was default-prevented, so a capture-phase handler is
 * enough. Left/right buttons, tab middle-click close (auxclick) and text selection are untouched.
 */
const INTERNAL_SCROLLER_SELECTOR = '.eh-content'

/** True only when the middle click landed inside an internal page that can really scroll. */
export function shouldAllowNativeAutoscroll(target: EventTarget | null): boolean {
  if (!(target instanceof Element)) return false
  const scroller = target.closest(INTERNAL_SCROLLER_SELECTOR)
  return !!scroller && scroller.scrollHeight > scroller.clientHeight + 1
}

export function installMiddleClickGuard(target: Window = window): () => void {
  const onMouseDown = (e: MouseEvent) => {
    if (e.button !== 1) return
    if (shouldAllowNativeAutoscroll(e.target)) return
    e.preventDefault()
  }
  target.addEventListener('mousedown', onMouseDown, { capture: true, passive: false })
  return () => target.removeEventListener('mousedown', onMouseDown, true)
}
