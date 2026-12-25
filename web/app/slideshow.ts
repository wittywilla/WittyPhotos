// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The slideshow's rules (PHO-029): the choices of seconds per picture, the one it starts at, and
// which picture comes next. The viewer only draws them.

/** The seconds a picture stays, as the menu offers them. */
export const SLIDE_SECONDS = [2, 3, 5, 8, 15]
/** What starting a slideshow without choosing gives. */
export const DEFAULT_SLIDE = 5

/** Start (at the default) or stop: `seconds` is 0 when stopped. */
export const toggleSlide = (seconds: number) => (seconds ? 0 : DEFAULT_SLIDE)

/** How long to wait, in milliseconds. A value that isn't one of the choices is the default. */
export const slideDelay = (seconds: number) => (SLIDE_SECONDS.includes(seconds) ? seconds : DEFAULT_SLIDE) * 1000

/**
 * The picture after `id` through the months in order, then round to the start; a clip is skipped
 * over (it plays in the app's player, which a slideshow does not wait for). `months` holds each
 * month's pictures, or nothing while it hasn't been loaded: then that month is the one to load.
 * Null when there is nothing else to show.
 */
export function nextAcross<T extends { id: string; kind: string }>(months: (T[] | undefined)[], id: string): { id: string } | { load: number } | null {
  const at = months.findIndex((m) => m?.some((p) => p.id === id))
  if (at < 0) return null
  for (let n = 0; n <= months.length; n++) {
    const k = (at + n) % months.length
    const m = months[k]
    if (!m) return { load: k }
    const here = m.findIndex((p) => p.id === id)
    // The month it is in is looked at twice: after it at the start, before it on coming round.
    const part = k !== at ? m : n === 0 ? m.slice(here + 1) : m.slice(0, here)
    const p = part.find((x) => x.kind !== 'video')
    if (p) return { id: p.id }
  }
  return null
}

/** The loaded months on both sides of the one holding `id` with none left out, as [first, last]; null when none holds it. */
export function loadedRun<T extends { id: string }>(months: (T[] | undefined)[], id: string): [number, number] | null {
  const at = months.findIndex((m) => m?.some((p) => p.id === id))
  if (at < 0) return null
  let a = at, b = at
  while (a > 0 && months[a - 1]) a--
  while (b + 1 < months.length && months[b + 1]) b++
  return [a, b]
}
