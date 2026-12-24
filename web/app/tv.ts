// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// A television: everything is drawn larger (the stylesheet's html.tv-mode) and a remote's arrows move
// the focus. A key the page has already used (preventDefault) is left alone, and so is Back.

export type Box = { left: number; top: number; right: number; bottom: number }
export type Arrow = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown'

const CONTROLS = 'a[href], button, input:not([type=hidden]), select, textarea, summary, [tabindex]'

/** The index of the box to go to from `from` with an arrow, or -1 when none lies that way. */
export function toward(from: Box, boxes: Box[], key: Arrow): number {
  const across = key === 'ArrowLeft' || key === 'ArrowRight'
  const sign = key === 'ArrowLeft' || key === 'ArrowUp' ? -1 : 1
  const mid = (b: Box) => ({ x: (b.left + b.right) / 2, y: (b.top + b.bottom) / 2 })
  const gap = (a0: number, a1: number, b0: number, b1: number) => Math.max(0, b0 - a1, a0 - b1)
  const here = mid(from)
  let best = -1
  let least = Infinity
  boxes.forEach((b, i) => {
    const there = mid(b)
    const ahead = (across ? there.x - here.x : there.y - here.y) * sign
    if (ahead <= 1) return
    const along = across ? gap(from.left, from.right, b.left, b.right) : gap(from.top, from.bottom, b.top, b.bottom)
    const off = across ? gap(from.top, from.bottom, b.top, b.bottom) : gap(from.left, from.right, b.left, b.right)
    // Left and right keep to the row; up and down go to the next row, then the closest across. A
    // control around this one is the last choice, or what lies inside it would be skipped.
    const otherRow = across && Math.min(from.bottom, b.bottom) - Math.max(from.top, b.top) <= 1
    const around = b.left <= from.left && b.right >= from.right && b.top <= from.top && b.bottom >= from.bottom
    const score = along + off * (across ? 8 : 2) + Math.hypot(there.x - here.x, there.y - here.y) / 100 + (otherRow ? 1000 : 0) + (around ? 10000 : 0)
    if (score < least) { least = score; best = i }
  })
  return best
}

/** The controls an arrow can reach now: those of the dialog in front, else of the page. */
export function reachable(doc: Document = document): HTMLElement[] {
  const dialogs = doc.querySelectorAll<HTMLElement>('[aria-modal="true"]')
  const scope = dialogs[dialogs.length - 1] ?? doc.body
  return [...scope.querySelectorAll<HTMLElement>(CONTROLS)].filter((el) =>
    !el.matches(':disabled') && el.getAttribute('tabindex') !== '-1' && !el.closest('[inert], [aria-hidden="true"]') && el.getClientRects().length > 0 && getComputedStyle(el).visibility !== 'hidden')
}

/** Whether the focused control uses the arrow itself: a text box's caret, a slider. */
function keeps(el: Element, key: Arrow): boolean {
  const across = key === 'ArrowLeft' || key === 'ArrowRight'
  if (el instanceof HTMLInputElement && el.type === 'range') return across
  const typed = el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !['checkbox', 'radio', 'button', 'submit'].includes(el.type))
  if (!typed) return false
  const t = el as HTMLInputElement
  const at = key === 'ArrowLeft' || key === 'ArrowUp' ? 0 : t.value.length
  return t.selectionStart !== null && !(t.selectionStart === at && t.selectionEnd === at) && (across || el instanceof HTMLTextAreaElement)
}

function onArrow(e: KeyboardEvent) {
  if (e.defaultPrevented || e.altKey || e.ctrlKey || e.metaKey || e.shiftKey || !['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown'].includes(e.key)) return
  const key = e.key as Arrow
  const all = reachable()
  const now = document.activeElement
  let next: HTMLElement | undefined
  if (now instanceof HTMLElement && now !== document.body && all.length) {
    if (keeps(now, key)) return
    const others = all.filter((el) => el !== now)
    next = others[toward(now.getBoundingClientRect(), others.map((el) => el.getBoundingClientRect()), key)]
  } else {
    next = all.find((el) => el.getBoundingClientRect().bottom > 0) ?? all[0]
  }
  if (!next) return // nothing that way: the page scrolls
  e.preventDefault()
  next.focus({ preventScroll: true })
  next.scrollIntoView({ block: 'nearest', inline: 'nearest' })
}

/** Gives a control the focus when none that counts has it: as the view is entered, when a dialog
 *  opens in front, and when what had the focus has gone. */
export function keepFocus() {
  const dialogs = document.querySelectorAll<HTMLElement>('[aria-modal="true"]')
  const scope = dialogs[dialogs.length - 1] ?? document.body
  const now = document.activeElement
  if (now && now !== document.body && scope.contains(now) && !now.matches(':disabled')) return
  const all = reachable()
  const first = all.find((el) => el.getBoundingClientRect().bottom > 0) ?? all[0]
  first?.focus({ preventScroll: true })
}

/** Sets the page up for a television when the host says it is one. */
export function tvMode(device: unknown) {
  if (device !== 'tv') return
  document.documentElement.classList.add('tv-mode')
  window.addEventListener('keydown', onArrow)
  // The page is drawn after its data comes, so watch for the first control.
  new MutationObserver(keepFocus).observe(document.body, { childList: true, subtree: true })
  window.addEventListener('focus', keepFocus)
  window.focus()
  keepFocus()
}
