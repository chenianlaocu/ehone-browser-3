import { describe, it, expect, afterEach } from 'vitest'
import { installMiddleClickGuard, shouldAllowNativeAutoscroll } from '../lib/middleClickGuard'

let uninstall: (() => void) | undefined
afterEach(() => { uninstall?.(); uninstall = undefined; document.body.innerHTML = '' })

function makeScrollableContent(scrollHeight: number, clientHeight: number) {
  const scroller = document.createElement('div')
  scroller.className = 'eh-content'
  Object.defineProperty(scroller, 'scrollHeight', { value: scrollHeight, configurable: true })
  Object.defineProperty(scroller, 'clientHeight', { value: clientHeight, configurable: true })
  const child = document.createElement('div')
  child.className = 'eh-internal'
  scroller.appendChild(child)
  document.body.appendChild(scroller)
  return { scroller, child }
}

function middleDown(el: Element) {
  const ev = new MouseEvent('mousedown', { button: 1, bubbles: true, cancelable: true })
  el.dispatchEvent(ev)
  return ev
}

describe('installMiddleClickGuard (main webview middle-click autoscroll)', () => {
  it('cancels middle-button mousedown on browser chrome so Blink never latches the shell', () => {
    uninstall = installMiddleClickGuard(window)
    const tabstrip = document.createElement('div')
    tabstrip.className = 'eh-tabstrip'
    document.body.appendChild(tabstrip)
    expect(middleDown(tabstrip).defaultPrevented).toBe(true)
    expect(middleDown(document.body).defaultPrevented).toBe(true)
  })

  it('lets native middle-click autoscroll start inside a scrollable internal page (.eh-content)', () => {
    uninstall = installMiddleClickGuard(window)
    const { scroller, child } = makeScrollableContent(1502, 682)
    expect(shouldAllowNativeAutoscroll(child)).toBe(true)
    expect(middleDown(child).defaultPrevented).toBe(false)
    expect(middleDown(scroller).defaultPrevented).toBe(false)
  })

  it('cancels middle-button mousedown inside an internal page that does not overflow', () => {
    uninstall = installMiddleClickGuard(window)
    const { child } = makeScrollableContent(682, 682)
    expect(shouldAllowNativeAutoscroll(child)).toBe(false)
    expect(middleDown(child).defaultPrevented).toBe(true)
  })

  it('stays conservative for non-element or detached targets', () => {
    expect(shouldAllowNativeAutoscroll(null)).toBe(false)
    expect(shouldAllowNativeAutoscroll(window)).toBe(false)
  })

  it('leaves left and right button mousedown default actions intact', () => {
    uninstall = installMiddleClickGuard(window)
    const { child } = makeScrollableContent(1502, 682)
    for (const el of [document.body, child]) {
      for (const button of [0, 2]) {
        const ev = new MouseEvent('mousedown', { button, bubbles: true, cancelable: true })
        el.dispatchEvent(ev)
        expect(ev.defaultPrevented).toBe(false)
      }
    }
  })

  it('stops guarding after uninstall', () => {
    const off = installMiddleClickGuard(window)
    off()
    expect(middleDown(document.body).defaultPrevented).toBe(false)
  })
})
