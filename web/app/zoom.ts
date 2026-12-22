// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Zooming the viewer's picture about the point a person points at (the wheel under the pointer, a
// double click or tap, two fingers), and keeping the picture from being dragged out of sight. The
// picture is drawn with its middle as the origin: translate(pan) scale(zoom). Pure.

export type View = { zoom: number; x: number; y: number }
export const MIN_ZOOM = 1
export const MAX_ZOOM = 8

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v))

/** The most the picture may be moved from the middle at this zoom, in a stage of this size. */
export const reach = (zoom: number, stage: { w: number; h: number }) => ({ x: ((zoom - 1) * stage.w) / 2, y: ((zoom - 1) * stage.h) / 2 })

/** Keeps the picture over the stage: at one it is in the middle, zoomed it can't leave a gap bigger than the picture. */
export function keep(v: View, stage: { w: number; h: number }): View {
  const zoom = clamp(v.zoom, MIN_ZOOM, MAX_ZOOM)
  if (zoom === MIN_ZOOM) return { zoom, x: 0, y: 0 }
  const r = reach(zoom, stage)
  return { zoom, x: clamp(v.x, -r.x, r.x), y: clamp(v.y, -r.y, r.y) }
}

/**
 * Zooms by `factor` about the point `at`, given from the middle of the stage, so the spot under it
 * stays put; a zoom back to one centres the picture.
 */
export function zoomAt(v: View, factor: number, at: { x: number; y: number }, stage: { w: number; h: number }): View {
  const zoom = clamp(v.zoom * factor, MIN_ZOOM, MAX_ZOOM)
  const k = zoom / v.zoom
  return keep({ zoom, x: at.x - (at.x - v.x) * k, y: at.y - (at.y - v.y) * k }, stage)
}

/** Where the middle of the stage is, for a point at client coordinates. */
export const fromMiddle = (client: { x: number; y: number }, box: { left: number; top: number; width: number; height: number }) => ({
  x: client.x - (box.left + box.width / 2),
  y: client.y - (box.top + box.height / 2),
})

/** Two fingers: how far apart they are, and where their middle is. */
export function fingers(a: { x: number; y: number }, b: { x: number; y: number }) {
  return { gap: Math.hypot(a.x - b.x, a.y - b.y), mid: { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 } }
}

/** A double click or tap: in at 2.5 where it was, or back out. */
export const toggleAt = (v: View, at: { x: number; y: number }, stage: { w: number; h: number }): View =>
  v.zoom > 1 ? { zoom: 1, x: 0, y: 0 } : zoomAt(v, 2.5, at, stage)
