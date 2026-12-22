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
 * The picture after `id`: the next in the list, or the first once the end is reached. A clip is
 * skipped over (it plays in the app's player, which a slideshow does not wait for). Null when
 * there is nothing else to show.
 */
export function nextInShow<T extends { id: string; kind: string }>(list: T[], id: string): string | null {
  const at = list.findIndex((p) => p.id === id)
  for (let n = 1; n <= list.length; n++) {
    const p = list[(at + n + list.length) % list.length]
    if (p.kind !== 'video' && p.id !== id) return p.id
  }
  return null
}
