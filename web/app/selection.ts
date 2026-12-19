// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Choosing pictures: one at a time, a run from the last one chosen to this one (Shift), or a whole day.
// Pure: it is given the pictures in the order the page shows them.

/** The ids from `a` to `b` inclusive, either way round; just `b` when `a` isn't in the list. */
export function range(ids: number[], a: number | null, b: number): number[] {
  const j = ids.indexOf(b)
  const i = a === null ? -1 : ids.indexOf(a)
  if (j < 0) return []
  if (i < 0) return [b]
  return ids.slice(Math.min(i, j), Math.max(i, j) + 1)
}

/** The choice with `these` all added; or, when they were all chosen already, all taken away. */
export function flip(chosen: Set<number>, these: number[]): Set<number> {
  const next = new Set(chosen)
  if (these.length && these.every((id) => chosen.has(id))) for (const id of these) next.delete(id)
  else for (const id of these) next.add(id)
  return next
}

/** What is said of the choice, for a screen reader. */
export const said = (n: number) => (n === 0 ? 'Nothing selected' : n === 1 ? '1 picture selected' : `${n.toLocaleString()} pictures selected`)
