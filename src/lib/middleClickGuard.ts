/**
 * Ehone Browser 3.0 — keep Chromium's middle-click autoscroll out of the trusted shell.
 *
 * The main Tauri WebView2 hosts ONLY local React UI: tab strip, toolbar, omnibox and the
 * internal pages (settings / history / bookmarks / downloads / version / pages).
 * Blink's MiddleClickAutoscroll is a web-content feature; inside the shell it latches the
 * whole webview into autoscroll mode: after a middle click the page runs to the scroll
 * edge, the mouse wheel is ignored and the UI looks frozen ("页面就卡住动不了").
 * Web pages are unaffected: each page tab runs in its own WebView2 content controller.
 *
 * Blink starts middle-click autoscroll after dispatching `mousedown` and only when the
 * event was not default-prevented, so cancelling the middle button's mousedown here
 * disables autoscroll for the shell while leaving left/right button behaviour intact.
 */
export function installMiddleClickGuard(target: Window = window): () => void {
  const onMouseDown = (e: MouseEvent) => {
    if (e.button === 1) e.preventDefault()
  }
  target.addEventListener('mousedown', onMouseDown, { capture: true, passive: false })
  return () => target.removeEventListener('mousedown', onMouseDown, true)
}
