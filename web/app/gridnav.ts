// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Moving between the tiles of the grid with the arrow keys, a TV remote's D-pad and the like: Left and
// Right go to the neighbour in reading order, Up and Down to the tile above or below, the nearest in
// its row and the closest across. Pure: it is given where the tiles are.

export type Rect = { left: number; top: number; right: number; bottom: number }
export type Key = 'ArrowLeft' | 'ArrowRight' | 'ArrowUp' | 'ArrowDown' | 'Home' | 'End'
export const NAV_KEYS: readonly string[] = ['ArrowLeft', 'ArrowRight', 'ArrowUp', 'ArrowDown', 'Home', 'End']

const mid = (r: Rect) => ({ x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 })

/**
 * The index of the tile to move to from `from`, or -1 when there is none that way (the caller then
 * lets the key do what it does). `rects` are in reading order.
 */
export function move(rects: Rect[], from: number, key: Key): number {
  if (from < 0 || from >= rects.length) return -1
  switch (key) {
    case 'ArrowLeft': return from > 0 ? from - 1 : -1
    case 'ArrowRight': return from + 1 < rects.length ? from + 1 : -1
    case 'Home': return from > 0 ? 0 : -1
    case 'End': return from + 1 < rects.length ? rects.length - 1 : -1
  }
  const me = mid(rects[from])
  const dir = key === 'ArrowUp' ? -1 : 1
  // The tiles wholly above (or below), by the row they are in: the nearest row first.
  let rowY = Infinity
  for (let i = 0; i < rects.length; i++) {
    const m = mid(rects[i])
    const dy = (m.y - me.y) * dir
    const clear = dir < 0 ? rects[i].bottom <= rects[from].top + 1 : rects[i].top >= rects[from].bottom - 1
    if (clear && dy > 0 && dy < rowY) rowY = dy
  }
  if (rowY === Infinity) return -1
  let best = -1
  let bestGap = Infinity
  for (let i = 0; i < rects.length; i++) {
    const m = mid(rects[i])
    const dy = (m.y - me.y) * dir
    if (dy <= 0 || Math.abs(dy - rowY) > Math.max(8, rowY * 0.45)) continue // another row
    const gap = Math.abs(m.x - me.x)
    if (gap < bestGap) { bestGap = gap; best = i }
  }
  return best
}
