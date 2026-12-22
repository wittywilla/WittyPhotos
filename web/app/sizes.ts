// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// How wide a picture is asked for. The host cuts a picture to the width asked, so asking for what the
// screen can show, and no more, saves the bytes of a grid of thousands on a small or ordinary screen,
// and still gives a sharp picture on a dense one. Widths come from a few steps so the host and the
// page cache them well.

/** The widths a tile or a map pin is asked for. */
export const THUMB_STEPS = [160, 240, 360, 480, 720, 960] as const
/** The widths the viewer's full picture is asked for; 4096 is the most the host gives. */
/** The widths of the viewer's first, smaller picture. */
export const PREVIEW_STEPS = [...THUMB_STEPS, 1280] as const
export const FULL_STEPS = [1280, 1920, 2560, 3840, 4096] as const

const up = (steps: readonly number[], want: number) => steps.find((s) => s >= want) ?? steps[steps.length - 1]

/** The density the screen has, at least 1 and at most 3 (a higher one buys nothing a person can see). */
export const density = (dpr: number | undefined) => Math.min(3, Math.max(1, Number.isFinite(dpr) ? (dpr as number) : 1))

/** The width to ask for a thumbnail that is `css` pixels wide on the page. */
export const thumbWidth = (css: number, dpr?: number) => up(THUMB_STEPS, Math.ceil(Math.max(1, css) * density(dpr)))

/** A grid tile's width: it grows a little past its basis to fill the row, so ask for room for that. */
export const tileWidth = (aspect: number, rowHeight: number, dpr?: number) => thumbWidth(aspect * rowHeight * 1.15, dpr)

/**
 * The widths of the viewer's two pictures: a sharp preview first (about the screen's width, never
 * over 1280), then the full one; zoomed in past one and a half, the full one is the widest there is.
 */
export function viewerWidths(viewport: { w: number; h: number }, dpr?: number, zoom = 1): { preview: number; full: number } {
  const longest = Math.max(viewport.w, viewport.h)
  const px = Math.ceil(longest * density(dpr))
  const full = zoom > 1.5 ? FULL_STEPS[FULL_STEPS.length - 1] : up(FULL_STEPS, px)
  return { preview: Math.min(1280, up(PREVIEW_STEPS, Math.ceil(px / 2))), full }
}
