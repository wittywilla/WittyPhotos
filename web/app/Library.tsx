// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// WittyPhotos' library page: the timeline, albums, favourites, folders, the map and the picture
// viewer. The timeline loads a month at a time as it comes into view, so a library of any size
// costs what is on screen. Everything is asked of WittyPhotos' own routes through the host.
import { useCallback, useEffect, useMemo, useRef, useState } from 'react'
import * as api from './api'
import { AddToAlbum, AlbumHeader, AlbumsTab, Cover, RemoveFromAlbum } from './Albums'
import { why, host } from './bridge'
import { aspect, dayKey, monthName, takenDate, yearRail } from './format'
import { Pic } from './Pic'
import { NAV_KEYS, move, type Key } from './gridnav'
import { flip, range, said } from './selection'
import { tileWidth } from './sizes'
import { toast } from './toast'
import { EmptyState, IconCheck, IconClose, IconPlay, IconPlus, IconRefresh, IconTag, LoadError, Spinner } from './ui'
import Viewer from './Viewer'

const TABS: [string, string][] = [['timeline', 'Timeline'], ['albums', 'Albums'], ['favorites', 'Favorites'], ['folders', 'Folders'], ['map', 'Map'], ['people', 'People & places']]
const ROW_HEIGHT = 190

export default function Library({ lib, libs, me, onPick }: { lib: api.Library; libs: api.Library[]; me: api.Me; onPick: (id: number) => void }) {
  const [tab, setTabState] = useState('timeline')
  const [albumId, setAlbumId] = useState<number | null>(null)
  const [folder, setFolder] = useState<string | null>(null)
  const [list, setList] = useState<api.Photo[]>([]) // what the viewer can step through
  const [viewId, setViewId] = useState<number | null>(null)
  const [selecting, setSelecting] = useState(false)
  const [selected, setSelected] = useState<Set<number>>(new Set())
  const [adding, setAdding] = useState(false)
  const [refresh, setRefresh] = useState(0)
  const [search, setSearch] = useState('')
  const bump = () => setRefresh((r) => r + 1)
  const open = useCallback((id: number) => setViewId(id), [])
  const closeViewer = () => {
    const last = viewId
    setViewId(null)
    // Back on the grid, at the picture just seen: where a remote user expects to be.
    setTimeout(() => {
      const tile = document.querySelector<HTMLElement>(`.wp-tile[data-id="${last}"]`)
      tile?.focus({ preventScroll: true })
      tile?.scrollIntoView({ block: 'nearest' })
    }, 60)
  }
  // The app's Back closes the viewer first, then leaves an album or a folder.
  // The host goes back itself unless the view answers true.
  useEffect(() => host().on('back', () => {
    if (viewId !== null) closeViewer()
    else if (albumId !== null) setAlbumId(null)
    else if (folder !== null) setFolder(null)
    else return false
    return true
  }), [viewId, albumId, folder]) // eslint-disable-line react-hooks/exhaustive-deps
  const anchor = useRef<number | null>(null)
  // One picture; with Shift, the run from the last one chosen to this one.
  const toggle = (id: number, shift = false) => {
    const ids = list.map((p) => p.id)
    const from = anchor.current // read now: the updater runs later
    setSelected((s) => (shift && from !== null ? new Set([...s, ...range(ids, from, id)]) : flip(s, [id])))
    anchor.current = id
  }
  const pickMany = (ids: number[]) => setSelected((s) => flip(s, ids))
  const startSelecting = (id?: number) => { setSelecting(true); if (id !== undefined) { setSelected(new Set([id])); anchor.current = id } }
  const stopSelecting = () => { setSelecting(false); setSelected(new Set()); anchor.current = null }
  const setTab = (k: string) => {
    if (k === 'map') { void host().navigate({ view: 'map', params: { library: String(lib.id) } }); return }
    stopSelecting(); setSearch(''); setAlbumId(null); setFolder(null); setTabState(k)
  }
  // Arrow keys move between the tabs, Home and End go to the ends (the tabs pattern); a tab is chosen on Enter or Space.
  const tabKeys = (e: React.KeyboardEvent) => {
    const i = TABS.findIndex(([k]) => `wp-tab-${k}` === (e.target as HTMLElement).id)
    if (i < 0) return
    const j = e.key === 'ArrowRight' ? (i + 1) % TABS.length : e.key === 'ArrowLeft' ? (i + TABS.length - 1) % TABS.length : e.key === 'Home' ? 0 : e.key === 'End' ? TABS.length - 1 : -1
    if (j < 0) return
    e.preventDefault()
    document.getElementById(`wp-tab-${TABS[j][0]}`)?.focus()
  }
  // Selecting: Escape stops, Ctrl or Command with A takes every picture that is loaded.
  const selectKeys = (e: React.KeyboardEvent) => {
    if (!selecting || (e.target as HTMLElement).closest('input, textarea, select, .wp-dialog')) return
    if (e.key === 'Escape') { e.preventDefault(); stopSelecting() }
    else if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'a') { e.preventDefault(); setSelected(new Set(list.map((p) => p.id))) }
  }
  const filter: api.Filter = useMemo(
    () => ({ favorites: tab === 'favorites' || undefined, album: albumId ?? undefined, folder: folder ?? undefined, search: search || undefined }),
    [tab, albumId, folder, search],
  )
  const showGrid = tab === 'timeline' || tab === 'favorites' || albumId !== null || folder !== null
  const searchBox = showGrid && albumId === null && folder === null
  return (
    <div className="wp-lib" onKeyDown={selectKeys}>
      <header className="wp-head">
        {libs.length > 1
          ? <select className="select wp-libpick" aria-label="Library" value={lib.id} onChange={(e) => onPick(Number(e.target.value))}>{libs.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}</select>
          : <h1>{lib.name}</h1>}
        {searchBox && (
          <input className="input wp-search" type="search" placeholder="Search names, folders, cameras" aria-label="Search this library" defaultValue={search}
            onKeyDown={(e) => { if (e.key === 'Enter') setSearch((e.target as HTMLInputElement).value.trim()) }} onBlur={(e) => setSearch(e.target.value.trim())} />
        )}
        <div className="wp-actions-bar">
          {showGrid && me.canPost && <button className={'btn sm ' + (selecting ? 'primary' : 'ghost')} onClick={() => (selecting ? stopSelecting() : startSelecting())}>{selecting ? 'Done' : 'Select'}</button>}
          {me.admin && <ScanButton lib={lib} onDone={bump} />}
        </div>
        <div className="seg wp-tabs" role="tablist" aria-label="View" onKeyDown={tabKeys}>
          {TABS.map(([k, l]) => <button key={k} role="tab" id={`wp-tab-${k}`} aria-controls="wp-panel" tabIndex={tab === k ? 0 : -1} aria-selected={tab === k && k !== 'map'} className={tab === k ? 'active' : ''} onClick={() => setTab(k)}>{l}</button>)}
        </div>
      </header>
      {selecting && (
        <div className="wp-selbar" role="toolbar" aria-label="Selected pictures">
          <b>{selected.size} selected</b>
          <span className="sr-only" role="status" aria-live="polite">{said(selected.size)}</span>
          <button className="btn sm" disabled={!selected.size} onClick={() => setAdding(true)}><IconPlus size={16} /> Add to album</button>
          {albumId !== null && <RemoveFromAlbum album={albumId} ids={[...selected]} onDone={() => { stopSelecting(); bump() }} />}
          <button className="btn sm ghost" onClick={stopSelecting}><IconClose size={16} /> Clear</button>
        </div>
      )}
      <div id="wp-panel" role="tabpanel" aria-labelledby={`wp-tab-${tab}`}>
      {tab === 'albums' && albumId === null && <AlbumsTab lib={lib} me={me} refresh={refresh} onOpen={setAlbumId} />}
      {albumId !== null && <AlbumHeader id={albumId} lib={lib} me={me} onBack={() => setAlbumId(null)} onChanged={bump} />}
      {tab === 'folders' && folder === null && <FoldersTab lib={lib} onOpen={setFolder} />}
      {folder !== null && <div className="wp-sub"><button className="btn sm ghost" onClick={() => setFolder(null)}>‹ Folders</button><h2>{folder || 'Top folder'}</h2></div>}
      {tab === 'people' && <PeoplePlaces />}
      {showGrid && <Timeline key={JSON.stringify(filter) + '|' + lib.id + '|' + refresh} lib={lib} filter={filter} open={open} selecting={selecting} selected={selected} toggle={toggle} pickMany={pickMany} longPress={me.canPost ? startSelecting : undefined} onList={setList}
        empty={tab === 'favorites' ? ['No favorites yet', 'Press the heart on a picture to keep it here.']
          : albumId !== null ? ['This album is empty', me.canPost ? 'Choose Select on the timeline, pick pictures, then Add to album.' : 'Pictures appear here once they are added to the album.']
          : search ? ['Nothing matched', "Try other words: a picture's name, folder or camera."]
          : folder !== null ? ['This folder is empty', ''] : ['No pictures yet', "Pictures appear here from this library's folders, after a scan."]} />}
      </div>
      {viewId !== null && <Viewer id={viewId} list={list} lib={lib} me={me} onOpen={setViewId} onClose={closeViewer} onChanged={bump} />}
      {adding && <AddToAlbum lib={lib} me={me} ids={[...selected]} onClose={() => setAdding(false)} onDone={() => { setAdding(false); stopSelecting(); bump() }} />}
    </div>
  )
}

// ---------------------------------------------------------------- timeline

type Choosing = { selecting: boolean; selected: Set<number>; toggle: (id: number, shift?: boolean) => void; pickMany: (ids: number[]) => void; longPress?: (id: number) => void }

function Timeline({ lib, filter, open, selecting, selected, toggle, pickMany, longPress, onList, empty }: Choosing & {
  lib: api.Library; filter: api.Filter; open: (id: number) => void; onList: (l: api.Photo[]) => void; empty: [string, string]
}) {
  const [months, setMonths] = useState<api.Month[] | null>(null)
  const [failed, setFailed] = useState(false)
  const [tries, setTries] = useState(0)
  const [loaded, setLoaded] = useState<Record<number, api.Photo[]>>({})
  useEffect(() => {
    let live = true
    setFailed(false)
    api.months(lib.id, filter).then((m) => { if (live) setMonths(m || []) }).catch(() => { if (live) setFailed(true) })
    return () => { live = false }
  }, [lib.id, filter, tries])
  const load = useCallback(async (ym: number) => {
    const all: api.Photo[] = []
    let cursor = ''
    // A month is at most a few thousand pictures; it arrives in pages.
    do {
      const r = await api.photos(lib.id, filter, { ym, limit: 500, ...(cursor ? { cursor } : {}) })
      all.push(...r.photos)
      cursor = r.nextCursor
    } while (cursor)
    setLoaded((l) => ({ ...l, [ym]: all }))
  }, [lib.id, filter])
  useEffect(() => {
    if (months) onList(months.flatMap((m) => loaded[m.ym] || []))
  }, [months, loaded, onList])
  const gridKeys = useCallback((e: React.KeyboardEvent<HTMLElement>) => {
    if (!NAV_KEYS.includes(e.key) || e.ctrlKey || e.metaKey || e.altKey) return
    const here = (e.target as HTMLElement).closest<HTMLElement>('.wp-tile')
    if (!here) return
    const tiles = [...e.currentTarget.querySelectorAll<HTMLElement>('.wp-tile')]
    const at = tiles.indexOf(here)
    // Only the tiles near this one are measured: a library may have tens of thousands.
    const lo = Math.max(0, at - 150), hi = Math.min(tiles.length, at + 151)
    const rects = tiles.slice(lo, hi).map((t) => t.getBoundingClientRect())
    const to = move(rects, at - lo, e.key as Key)
    if (to < 0) return
    e.preventDefault()
    const t = tiles[lo + to]
    t.focus({ preventScroll: true })
    t.scrollIntoView({ block: 'nearest', behavior: 'instant' as ScrollBehavior })
  }, [])
  const rail = useMemo(() => yearRail(months || []), [months])
  if (failed) return <LoadError what="These pictures" onRetry={() => setTries((t) => t + 1)} />
  if (!months) return <Spinner />
  if (!months.length) return <EmptyState title={empty[0]} text={empty[1] || undefined} />
  return (
    <div className="wp-timeline">
      <div className="wp-months" onKeyDown={gridKeys}>
        {months.map((m) => <MonthSection key={m.ym} month={m} photos={loaded[m.ym]} load={load} open={open} selecting={selecting} selected={selected} toggle={toggle} pickMany={pickMany} longPress={longPress} />)}
      </div>
      {rail.length > 1 && (
        <nav className="wp-rail" aria-label="Jump to a year">
          {rail.map(([y, ym]) => <button key={y} onClick={() => document.getElementById(`gm-${ym}`)?.scrollIntoView({ behavior: 'smooth' })}>{y}</button>)}
        </nav>
      )}
    </div>
  )
}

function MonthSection({ month, photos, load, open, selecting, selected, toggle, pickMany, longPress }: Choosing & {
  month: api.Month; photos?: api.Photo[]; load: (ym: number) => Promise<void>; open: (id: number) => void
}) {
  const ref = useRef<HTMLElement | null>(null)
  const asked = useRef(false)
  // A month that didn't arrive is asked for again the next time it scrolls into view.
  const ask = useCallback(() => { if (!asked.current) { asked.current = true; load(month.ym).catch(() => { asked.current = false }) } }, [load, month.ym])
  useEffect(() => {
    const el = ref.current
    if (!el || photos) return
    const io = new IntersectionObserver((e) => { if (e[0].isIntersecting) ask() }, { rootMargin: '800px' })
    io.observe(el)
    return () => io.disconnect()
  }, [photos, ask])
  const days = useMemo(() => {
    const out: { day: number; items: api.Photo[] }[] = []
    for (const p of photos || []) {
      const d = dayKey(p.takenAt)
      if (out.length && out[out.length - 1].day === d) out[out.length - 1].items.push(p)
      else out.push({ day: d, items: [p] })
    }
    return out
  }, [photos])
  // Until it loads, the month holds about the room it will take, so the scroll bar means
  // something. The heading doubles as a way in with a D-pad.
  const estimate = Math.ceil(month.count / 6) * (ROW_HEIGHT + 4)
  return (
    <section className="wp-month" id={`gm-${month.ym}`} ref={ref} aria-label={monthName(month.ym)}>
      <h2 className="wp-month-h"><button className="wp-month-btn" onClick={ask} onFocus={ask}>{monthName(month.ym)}</button><span className="muted">{month.count.toLocaleString()}</span></h2>
      {!photos ? <div className="wp-month-wait" style={{ height: estimate }} /> : days.map((d) => (
        <div key={d.day} className="wp-day">
          <h3>{takenDate(d.items[0].takenAt)}
            {selecting && <button type="button" className="btn sm ghost wp-day-pick" onClick={() => pickMany(d.items.map((p) => p.id))} aria-label={`${d.items.every((p) => selected.has(p.id)) ? 'Unselect' : 'Select'} all ${d.items.length} on ${takenDate(d.items[0].takenAt)}`}>{d.items.every((p) => selected.has(p.id)) ? 'Unselect day' : 'Select day'}</button>}
          </h3>
          <div className="wp-grid">{d.items.map((p) => <Tile key={p.id} p={p} open={open} selecting={selecting} on={selected.has(p.id)} toggle={toggle} longPress={longPress} />)}</div>
        </div>
      ))}
    </section>
  )
}

function Tile({ p, open, selecting, on, toggle, longPress }: { p: api.Photo; open: (id: number) => void; selecting: boolean; on: boolean; toggle: (id: number, shift?: boolean) => void; longPress?: (id: number) => void }) {
  const a = aspect(p.width, p.height)
  const held = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  const pressed = useRef(false) // the press that started selecting ends with a click that must not choose again
  const cancel = () => clearTimeout(held.current)
  // Touch: pressing and holding starts choosing, with this picture chosen.
  const down = (e: React.PointerEvent) => {
    if (e.pointerType !== 'touch' || selecting || !longPress) return
    held.current = setTimeout(() => { pressed.current = true; longPress(p.id) }, 450)
  }
  // Row-filling without measuring: each tile grows in proportion to its shape.
  return (
    <button type="button" data-id={p.id} className={'wp-tile' + (on ? ' on' : '')} style={{ flexGrow: a, flexBasis: a * ROW_HEIGHT }} aria-pressed={selecting ? on : undefined}
      aria-label={`${p.kind === 'video' ? 'Video' : 'Picture'} ${p.title}, ${takenDate(p.takenAt)}${p.raw ? ', RAW' : ''}${p.favorite ? ', favourite' : ''}`}
      onPointerDown={down} onPointerUp={cancel} onPointerLeave={cancel} onPointerCancel={cancel} onContextMenu={(e) => { if (longPress && !selecting) e.preventDefault() }}
      onClick={(e) => { if (pressed.current) { pressed.current = false; return } if (selecting) toggle(p.id, e.shiftKey); else open(p.id) }}>
      <Pic id={p.id} width={tileWidth(a, ROW_HEIGHT, window.devicePixelRatio)} label={p.title} />
      {p.kind === 'video' && <span className="wp-badge"><IconPlay size={14} /></span>}
      {p.raw && <span className="wp-badge corner">RAW</span>}
      {p.favorite && <span className="wp-fav" aria-hidden="true">♥</span>}
      {selecting && <span className="wp-check" aria-hidden="true">{on && <IconCheck size={16} />}</span>}
    </button>
  )
}

// ---------------------------------------------------------------- folders

function FoldersTab({ lib, onOpen }: { lib: api.Library; onOpen: (f: string) => void }) {
  const [list, setList] = useState<api.Folder[] | null>(null)
  const [failed, setFailed] = useState(false)
  const [tries, setTries] = useState(0)
  useEffect(() => { setFailed(false); api.folders(lib.id).then((l) => setList(l || [])).catch(() => setFailed(true)) }, [lib.id, tries])
  if (failed) return <LoadError what="Folders" onRetry={() => setTries((t) => t + 1)} />
  if (!list) return <Spinner />
  if (!list.length) return <EmptyState title="No folders yet" text="Folders show here after the library is scanned." />
  return <div className="wp-album-grid">{list.map((f) => <Cover key={f.folder} id={f.coverId} name={f.folder || 'Top folder'} sub={`${f.count} ${f.count === 1 ? 'item' : 'items'}`} onClick={() => onOpen(f.folder)} />)}</div>
}

// ---------------------------------------------------------------- local AI placeholder

// Marked plainly as not there yet: nothing here looks at anyone's pictures.
function PeoplePlaces() {
  return (
    <div className="wp-planned" role="note">
      <span className="wp-planned-tag"><IconTag size={15} /> Planned</span>
      <h2>People &amp; places need the local AI</h2>
      <p>Finding the people and places in your photos will come with the local AI: it will run on this machine, and nothing will be sent anywhere. It doesn't exist yet, so nothing here looks at your pictures today.</p>
      <p className="muted">Pictures with a location already appear on the Map.</p>
    </div>
  )
}

// ---------------------------------------------------------------- scans

/** An administrator's Scan. The page can tell a scan is running, and when it is done, not how far it is. */
function ScanButton({ lib, onDone }: { lib: api.Library; onDone: () => void }) {
  const [running, setRunning] = useState(false)
  const was = useRef(false)
  useEffect(() => {
    let t: ReturnType<typeof setTimeout>, live = true
    const poll = async () => {
      try {
        const r = await api.scanning(lib.id)
        if (!live) return
        setRunning(r.scanning)
        if (was.current && !r.scanning) onDone()
        was.current = r.scanning
        t = setTimeout(poll, r.scanning ? 2000 : 15000)
      } catch { /* ignore */ }
    }
    void poll()
    return () => { live = false; clearTimeout(t) }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lib.id])
  const start = async () => {
    try { await api.scan(lib.id); setRunning(true); was.current = true } catch (x) { toast(why(x), 'error') }
  }
  return <button className="btn sm ghost" disabled={running} onClick={start}><IconRefresh size={16} /> {running ? 'Scanning…' : 'Scan'}</button>
}
