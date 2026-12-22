// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Where the library page is: its tab, the album or folder that is open, and what was searched for. They
// are the view's params, which the app keeps in its address, so a reload, Back and a kept link come
// back to the same place.

/** The tabs, by the names the address has. The map is a view of its own. */
export const TABS = [['timeline', 'Timeline'], ['albums', 'Albums'], ['favorites', 'Favorites'], ['folders', 'Folders'], ['map', 'Map'], ['people', 'People & places']] as const
export type Tab = Exclude<(typeof TABS)[number][0], 'map'>

export type Place = {
  tab: Tab
  /** The album that is open. */
  album: number | null
  /** The folder that is open, "" for the top one. */
  folder: string | null
  search: string
}

/** The longest words a search is asked with, and the longest path of a folder the address takes. */
const MOST_SEARCH = 200, MOST_FOLDER = 1000

export const START: Place = { tab: 'timeline', album: null, folder: null, search: '' }

/** Reads the params a view was opened with. What isn't a place is the start. */
export function placeOf(params: unknown): Place {
  const p = (params && typeof params === 'object' ? params : {}) as Record<string, unknown>
  const tab = TABS.find(([k]) => k === p.tab && k !== 'map')?.[0] as Tab | undefined
  const album = Number(p.album)
  if (Number.isSafeInteger(album) && album > 0) return { ...START, tab: 'albums', album }
  if (typeof p.folder === 'string') return { ...START, tab: 'folders', folder: p.folder }
  const search = typeof p.search === 'string' ? p.search.trim().slice(0, MOST_SEARCH) : ''
  return { ...START, tab: tab ?? 'timeline', search: tab === undefined || tab === 'timeline' || tab === 'favorites' ? search : '' }
}

/** The params of a place in a library: only what differs from the start, all of it text. */
export function paramsOf(library: string, p: Place): Record<string, string> {
  const out: Record<string, string> = { library }
  if (p.tab !== START.tab) out.tab = p.tab
  if (p.album !== null) out.album = String(p.album)
  if (p.folder !== null && p.folder.length <= MOST_FOLDER) out.folder = p.folder
  const search = p.search.trim().slice(0, MOST_SEARCH)
  if (search) out.search = search
  return out
}

export const samePlace = (a: Place, b: Place) => a.tab === b.tab && a.album === b.album && a.folder === b.folder && a.search === b.search

/** What a scan says of itself: "Scanning… 40 of 200, 38 found". The total comes once the server has counted. */
export function scanWords(s: { done: number; found: number; total?: number }): string {
  if (!s.done) return 'Scanning…'
  const n = (v: number) => v.toLocaleString()
  return `Scanning… ${n(s.done)}${s.total ? ` of ${n(Math.max(s.total, s.done))}` : ' looked at'}, ${n(s.found)} found`
}
