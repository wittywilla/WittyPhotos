// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Knowing when a tile is near the screen, with one observer for all of them (a month of thousands of
// pictures would otherwise make thousands), and not before it has stayed there for a moment, so a
// quick scroll past a month asks the host for none of its pictures.

/** How long a tile must stay near the screen before its picture is asked for. */
export const SETTLE_MS = 70

type Watch = (near: boolean) => void
const observers = new Map<number, { io: IntersectionObserver; watching: Map<Element, Watch> }>()

function observerFor(margin: number) {
  let o = observers.get(margin)
  if (!o) {
    const watching = new Map<Element, Watch>()
    const io = new IntersectionObserver((entries) => { for (const e of entries) watching.get(e.target)?.(e.isIntersecting) }, { rootMargin: `${margin}px` })
    o = { io, watching }
    observers.set(margin, o)
  }
  return o
}

/** Calls `onNear` once `el` has been within `margin` pixels of the screen for SETTLE_MS; returns how to stop. */
export function whenNear(el: Element, margin: number, onNear: () => void, settle = SETTLE_MS): () => void {
  if (typeof IntersectionObserver === 'undefined') { onNear(); return () => {} }
  const { io, watching } = observerFor(margin)
  let timer: ReturnType<typeof setTimeout> | undefined
  let done = false
  const stop = () => { clearTimeout(timer); watching.delete(el); io.unobserve(el) }
  watching.set(el, (near) => {
    if (done) return
    clearTimeout(timer)
    if (near) timer = setTimeout(() => { done = true; stop(); onNear() }, settle)
  })
  io.observe(el)
  return stop
}
