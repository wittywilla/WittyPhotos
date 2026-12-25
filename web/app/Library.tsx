// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// WittyPhotos' library page: the timeline, albums, favourites, folders, the map and the picture
// viewer. The timeline loads a month at a time as it comes into view, so a library of any size
// costs what is on screen. Everything is asked of WittyPhotos' own routes through the host.
import { useCallback, useEffect, useMemo, useRef, useState, type CSSProperties } from 'react'
import * as api from './api'
import { AddToAlbum, AlbumHeader, AlbumsTab, Cover, RemoveFromAlbum } from './Albums'
import { TABS, paramsOf, placeOf, samePlace, scanWords, START, type Place, type Tab } from './address'
import { why, host } from './bridge'
import { aspect, dayKey, monthName, takenDate, thinYears, yearRail } from './format'
import { Pic } from './Pic'
import { NAV_KEYS, move, type Key } from './gridnav'
import { flip, range, said } from './selection'
import { tileWidth } from './sizes'
import { loadedRun, nextAcross } from './slideshow'
import { toast } from './toast'
import { EmptyState, IconCheck, IconClose, IconPlay, IconPlus, IconRefresh, IconTag, LoadError, Spinner } from './ui'
import Viewer from './Viewer'

const ROW_HEIGHT = 190
const AHEAD = 5 // pictures left on a side before the next month is loaded
const FEW = 2 // a day with no more than this shares its row

export default function Library({ lib, libs, me, onPick }: { lib: api.Library; libs: api.Library[]; me: api.Me; onPick: (id: string) => void }) {
  // Where the page is, as the address says it. Another library starts at its own beginning.
  const opened = useMemo(() => {
    const params = (host().hello.params ?? {}) as { library?: unknown }
    return params.library === undefined || String(params.library) === lib.id ? placeOf(params) : START
  }, [lib.id])
  const [place, setPlace] = useState<Place>(opened)
  const { tab, album: albumId, folder, search } = place
  const [list, setList] = useState<api.Photo[]>([]) // every picture that is loaded, in order
  const [show, setShow] = useState<Show | null>(null) // what the viewer can step through
  const [viewId, setViewId] = useState<string | null>(null)
  const [selecting, setSelecting] = useState(false)
  const [selected, setSelected] = useState<Set<string>>(new Set())
  const [adding, setAdding] = useState(false)
  const [refresh, setRefresh] = useState(0)
  const bump = () => setRefresh((r) => r + 1)
  const open = useCallback((id: string) => setViewId(id), [])
  // What the viewer changed is read again once it closes, so the pictures it steps through stay put meanwhile.
  const changed = useRef(false)
  const closeViewer = () => {
    const last = viewId
    setViewId(null)
    if (changed.current) { changed.current = false; bump() }
    // Back on the grid, at the picture just seen: where a remote user expects to be.
    setTimeout(() => {
      const tile = document.querySelector<HTMLElement>(`.wp-tile[data-id="${last}"]`)
      tile?.focus({ preventScroll: true })
      tile?.scrollIntoView({ block: 'nearest' })
    }, 60)
  }
  // Going somewhere asks the app to open the page there: the address has the tab, the album, the folder
  // and the search, and Back returns to where it was. An app that keeps this page open, or can't open
  // it, leaves the page to go there by itself.
  const here = useRef(true)
  useEffect(() => { here.current = true; return () => { here.current = false } }, [])
  const go = (to: Partial<Place>) => {
    const next = { ...START, ...to }
    if (samePlace(next, place)) return
    stopSelecting()
    ask(paramsOf(lib.id, next), () => setPlace(next))
  }
  const ask = (params: Record<string, string>, itself: () => void) => {
    const stay = () => { if (here.current) itself() }
    host().navigate({ view: 'timeline', params }).then(() => setTimeout(stay, 250), stay)
  }
  const pick = (id: string) => ask({ library: id }, () => onPick(id))
  // The app's Back closes the viewer first, then leaves an album or a folder this page opened by itself.
  // The host goes back itself unless the view answers true.
  useEffect(() => host().on('back', () => {
    if (viewId !== null) closeViewer()
    else if ((albumId !== null || folder !== null) && !samePlace(place, opened)) setPlace({ ...START, tab })
    else return false
    return true
  }), [viewId, place]) // eslint-disable-line react-hooks/exhaustive-deps
  const anchor = useRef<string | null>(null)
  // One picture; with Shift, the run from the last one chosen to this one.
  const toggle = (id: string, shift = false) => {
    const ids = list.map((p) => p.id)
    const from = anchor.current // read now: the updater runs later
    setSelected((s) => (shift && from !== null ? new Set([...s, ...range(ids, from, id)]) : flip(s, [id])))
    anchor.current = id
  }
  const pickMany = (ids: string[]) => setSelected((s) => flip(s, ids))
  const startSelecting = (id?: string) => { setSelecting(true); if (id !== undefined) { setSelected(new Set([id])); anchor.current = id } }
  const stopSelecting = () => { setSelecting(false); setSelected(new Set()); anchor.current = null }
  const setTab = (k: Tab | 'map') => {
    if (k === 'map') void host().navigate({ view: 'map', params: { library: lib.id } })
    else go({ tab: k })
  }
  const find = (words: string) => go({ tab, search: words.trim() })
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
  const moreRef = useMore()
  const narrow = useNarrow()
  const showGrid = tab === 'timeline' || tab === 'favorites' || albumId !== null || folder !== null
  const searchBox = showGrid && albumId === null && folder === null
  return (
    <div className="wp-lib" onKeyDown={selectKeys}>
      <header className="wp-head">
        {libs.length > 1
          ? <select className="select wp-libpick" aria-label="Library" value={lib.id} onChange={(e) => pick(e.target.value)}>{libs.map((l) => <option key={l.id} value={l.id}>{l.name}</option>)}</select>
          : <h1>{lib.name}</h1>}
        <div ref={moreRef} className="seg wp-tabs" role="tablist" aria-label="View" onKeyDown={tabKeys}>
          {TABS.map(([k, l]) => <button key={k} role="tab" id={`wp-tab-${k}`} aria-controls="wp-panel" tabIndex={tab === k ? 0 : -1} aria-selected={tab === k} className={tab === k ? 'active' : ''} onClick={() => setTab(k)}>{l}</button>)}
        </div>
        <div className="wp-head-end">
          {searchBox && (
            <span className="wp-searchbox">
              <input className="input wp-search" type="search" placeholder={narrow ? 'Search' : 'Search photos'} aria-label="Search this library" key={`${tab}|${search}`} defaultValue={search} maxLength={200} enterKeyHint="search"
                onKeyDown={(e) => { if (e.key === 'Enter') find(e.currentTarget.value); else if (e.key === 'Escape' && search) { e.preventDefault(); find('') } }}
                onChange={(e) => { if (search && !e.target.value) find('') }} />
              <i aria-hidden="true" />
            </span>
          )}
          <div className="wp-actions-bar">
            {showGrid && me.canPost && <button className={'btn sm ' + (selecting ? 'primary' : 'ghost')} onClick={() => (selecting ? stopSelecting() : startSelecting())}>{selecting ? 'Done' : 'Select'}</button>}
            {me.admin && <ScanButton lib={lib} onDone={bump} />}
          </div>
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
      {tab === 'albums' && albumId === null && <AlbumsTab lib={lib} me={me} refresh={refresh} onOpen={(id) => go({ tab: 'albums', album: id })} />}
      {albumId !== null && <AlbumHeader id={albumId} lib={lib} me={me} onBack={() => go({ tab: 'albums' })} onChanged={bump} />}
      {tab === 'folders' && folder === null && <FoldersTab lib={lib} onOpen={(f) => go({ tab: 'folders', folder: f })} />}
      {folder !== null && <div className="wp-sub"><button className="btn sm ghost" onClick={() => go({ tab: 'folders' })}>‹ Folders</button><h2>{folder || 'Top folder'}</h2></div>}
      {tab === 'people' && <PeoplePlaces />}
      {showGrid && <Timeline key={JSON.stringify(filter) + '|' + lib.id + '|' + refresh} lib={lib} filter={filter} open={open} selecting={selecting} selected={selected} toggle={toggle} pickMany={pickMany} longPress={me.canPost ? startSelecting : undefined} onList={setList} viewing={viewId} onShow={setShow}
        empty={tab === 'favorites' ? ['No favorites yet', 'Press the heart on a picture to keep it here.']
          : albumId !== null ? ['This album is empty', me.canPost ? 'Choose Select on the timeline, pick pictures, then Add to album.' : 'Pictures appear here once they are added to the album.']
          : search ? ['Nothing matched', "Try other words: a picture's name, folder or camera."]
          : folder !== null ? ['This folder is empty', ''] : ['No pictures yet', "Pictures appear here from this library's folders, after a scan."]} />}
      </div>
      {viewId !== null && <Viewer id={viewId} list={show?.list ?? list} next={show?.next ?? null} before={show?.before ?? 0} total={show?.total ?? list.length} lib={lib} me={me} onOpen={setViewId} onClose={closeViewer} onChanged={() => { changed.current = true }} />}
      {adding && <AddToAlbum lib={lib} me={me} ids={[...selected]} onClose={() => setAdding(false)} onDone={() => { setAdding(false); stopSelecting(); bump() }} />}
    </div>
  )
}

// ---------------------------------------------------------------- timeline

type Show = { list: api.Photo[]; next: string | null; before: number; total: number }

type Choosing = { selecting: boolean; selected: Set<string>; toggle: (id: string, shift?: boolean) => void; pickMany: (ids: string[]) => void; longPress?: (id: string) => void }

function Timeline({ lib, filter, open, selecting, selected, toggle, pickMany, longPress, onList, viewing, onShow, empty }: Choosing & {
  lib: api.Library; filter: api.Filter; open: (id: string) => void; onList: (l: api.Photo[]) => void; viewing: string | null; onShow: (s: Show | null) => void; empty: [string, string]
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
  const loading = useRef(new Map<number, Promise<void>>())
  const fetchMonth = useCallback(async (ym: number) => {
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
  // The page and the viewer may both want a month; it is asked for once.
  const load = useCallback((ym: number) => {
    let p = loading.current.get(ym)
    if (!p) {
      p = fetchMonth(ym).catch((e) => { loading.current.delete(ym); throw e })
      loading.current.set(ym, p)
    }
    return p
  }, [fetchMonth])
  // While a picture is open: what comes after it, and the months near it loaded before they are reached.
  const [again, setAgain] = useState(0) // a month that didn't arrive is asked for again
  useEffect(() => {
    if (!months || viewing === null) return onShow(null)
    const by = months.map((m) => loaded[m.ym])
    const run = loadedRun(by, viewing)
    if (!run) return onShow(null)
    const [a, b] = run
    const shown = by.slice(a, b + 1).flatMap((m) => m || [])
    const after = nextAcross(by, viewing)
    const at = shown.findIndex((p) => p.id === viewing)
    const want = new Set<number>()
    if (after && 'load' in after) want.add(after.load)
    if (at >= shown.length - AHEAD && b + 1 < months.length) want.add(b + 1)
    if (at < AHEAD && a > 0) want.add(a - 1)
    let timer: ReturnType<typeof setTimeout> | undefined
    for (const i of want) load(months[i].ym).catch(() => { timer = setTimeout(() => setAgain((n) => n + 1), 5000) })
    onShow({ list: shown, next: after && 'id' in after ? after.id : null, before: months.slice(0, a).reduce((n, m) => n + m.count, 0), total: months.reduce((n, m) => n + m.count, 0) })
    return () => clearTimeout(timer)
  }, [months, loaded, viewing, load, onShow, again])
  useEffect(() => {
    if (months) onList(months.flatMap((m) => loaded[m.ym] || []))
  }, [months, loaded, onList])
  const gridKeys = useCallback((e: React.KeyboardEvent<HTMLElement>) => {
    if (!NAV_KEYS.includes(e.key) || e.ctrlKey || e.metaKey || e.altKey) return
    const here = (e.target as HTMLElement).closest<HTMLElement>('.wp-tile, .wp-retry')
    if (!here) return
    const tiles = [...e.currentTarget.querySelectorAll<HTMLElement>('.wp-tile, .wp-retry')]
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
      {rail.length > 1 && <YearRail rail={rail} />}
    </div>
  )
}

// The years, thinned so that they never run past the view's foot.
function YearRail({ rail }: { rail: [number, number][] }) {
  const ref = useRef<HTMLElement | null>(null)
  const [room, setRoom] = useState(rail.length)
  useEffect(() => {
    const measure = () => {
      const nav = ref.current, one = nav?.querySelector('button')?.getBoundingClientRect().height
      if (nav && one) setRoom(Math.floor((window.innerHeight - Math.max(0, nav.getBoundingClientRect().top) - 4) / (one + 3)))
    }
    measure()
    window.addEventListener('resize', measure)
    window.addEventListener('scroll', measure, { capture: true, passive: true })
    return () => { window.removeEventListener('resize', measure); window.removeEventListener('scroll', measure, { capture: true }) }
  }, [rail])
  return (
    <nav className="wp-rail" aria-label="Jump to a year" ref={ref}>
      {thinYears(rail, room).map(([y, ym]) => <button key={y} onClick={() => document.getElementById(`gm-${ym}`)?.scrollIntoView({ behavior: 'smooth' })}>{y}</button>)}
    </nav>
  )
}

/** Marks a row that scrolls sideways with where there is more of it: 'start', 'end', 'both' or nothing. */
function useMore() {
  const [el, setEl] = useState<HTMLElement | null>(null)
  useEffect(() => {
    if (!el) return
    const mark = () => {
      const at = Math.abs(el.scrollLeft), start = at > 1, end = at + el.clientWidth < el.scrollWidth - 1
      if (start || end) el.dataset.more = start && end ? 'both' : start ? 'start' : 'end'
      else delete el.dataset.more
    }
    mark()
    const size = new ResizeObserver(mark)
    size.observe(el)
    el.addEventListener('scroll', mark, { passive: true })
    return () => { size.disconnect(); el.removeEventListener('scroll', mark) }
  }, [el])
  return setEl
}

/** Whether the view is narrower than 600 px. */
function useNarrow() {
  const [narrow, setNarrow] = useState(() => window.matchMedia('(max-width: 599px)').matches)
  useEffect(() => {
    const q = window.matchMedia('(max-width: 599px)'), heard = () => setNarrow(q.matches)
    q.addEventListener('change', heard)
    return () => q.removeEventListener('change', heard)
  }, [])
  return narrow
}

function MonthSection({ month, photos, load, open, selecting, selected, toggle, pickMany, longPress }: Choosing & {
  month: api.Month; photos?: api.Photo[]; load: (ym: number) => Promise<void>; open: (id: string) => void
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
      const d = dayKey(p.takenAt, p.datePrecision)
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
      {!photos ? <div className="wp-month-wait" style={{ height: estimate }} /> : <div className="wp-days">{days.map((d) => (
        <div key={d.day} className={'wp-day' + (d.items.length <= FEW && d.items[0].takenAt && !d.items[0].datePrecision ? ' few' : '')}>
          {/* A day has its own heading; a month or a year alone has the section's. */}
          {(!!d.items[0].takenAt && !d.items[0].datePrecision || selecting) && <h3>{d.items[0].takenAt && !d.items[0].datePrecision ? takenDate(d.items[0].takenAt) : null}
            {selecting && <button type="button" className="btn sm ghost wp-day-pick" onClick={() => pickMany(d.items.map((p) => p.id))} aria-label={`${d.items.every((p) => selected.has(p.id)) ? 'Unselect' : 'Select'} all ${d.items.length} on ${takenDate(d.items[0].takenAt, d.items[0].datePrecision)}`}>{d.items.every((p) => selected.has(p.id)) ? 'Unselect day' : 'Select day'}</button>}
          </h3>}
          <div className="wp-grid">{d.items.map((p) => <Tile key={p.id} p={p} open={open} selecting={selecting} on={selected.has(p.id)} toggle={toggle} longPress={longPress} />)}</div>
        </div>
      ))}</div>}
    </section>
  )
}

function Tile({ p, open, selecting, on, toggle, longPress }: { p: api.Photo; open: (id: string) => void; selecting: boolean; on: boolean; toggle: (id: string, shift?: boolean) => void; longPress?: (id: string) => void }) {
  const a = aspect(p.width, p.height)
  const [failed, setFailed] = useState(false)
  const [turn, setTurn] = useState(0) // each try again is one more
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
    <div className="wp-cell" style={{ '--ar': a, '--row': `${ROW_HEIGHT}px` } as CSSProperties}>
    <button type="button" data-id={p.id} className={'wp-tile' + (on ? ' on' : '')} aria-pressed={selecting ? on : undefined}
      aria-label={`${p.kind === 'video' ? 'Video' : 'Picture'} ${p.title}, ${takenDate(p.takenAt, p.datePrecision)}${p.raw ? ', RAW' : ''}${p.favorite ? ', favourite' : ''}`}
      onPointerDown={down} onPointerUp={cancel} onPointerLeave={cancel} onPointerCancel={cancel} onContextMenu={(e) => { if (longPress && !selecting) e.preventDefault() }}
      onClick={(e) => { if (pressed.current) { pressed.current = false; return } if (selecting) toggle(p.id, e.shiftKey); else open(p.id) }}>
      <Pic id={p.id} width={tileWidth(a, ROW_HEIGHT, window.devicePixelRatio)} turn={turn} onFailed={setFailed} />
      {p.kind === 'video' && <span className="wp-badge"><IconPlay size={14} /></span>}
      {p.raw && <span className="wp-badge corner">RAW</span>}
      {p.favorite && <span className="wp-fav" aria-hidden="true">♥</span>}
      {selecting && <span className="wp-check" aria-hidden="true">{on && <IconCheck size={16} />}</span>}
    </button>
    {failed && !selecting && <button type="button" className="btn sm wp-retry" onClick={() => setTurn((n) => n + 1)} aria-label={`Try again to show ${p.title}`}>Try again</button>}
    </div>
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

/** An administrator's Scan: how many files it has looked at and found pictures in while it runs, and what came of it. */
function ScanButton({ lib, onDone }: { lib: api.Library; onDone: () => void }) {
  const [scan, setScan] = useState<api.Scan | null>(null)
  const [turn, setTurn] = useState(0) // starting one asks how it goes at once
  const was = useRef(false)
  useEffect(() => {
    let t: ReturnType<typeof setTimeout> | undefined, live = true
    const poll = async () => {
      try {
        const r = await api.scanning(lib.id)
        if (!live) return
        setScan(r)
        if (was.current && !r.scanning) { toast('The scan is done', 'success'); onDone() }
        was.current = r.scanning
        t = setTimeout(poll, r.scanning ? 2000 : 15000)
      } catch { if (live) t = setTimeout(poll, 15000) }
    }
    // One that was just asked for has a moment to begin.
    t = setTimeout(poll, turn ? 1500 : 0)
    return () => { live = false; clearTimeout(t) }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lib.id, turn])
  const start = async () => {
    try { setScan(await api.scan(lib.id)); was.current = true; setTurn((n) => n + 1) } catch (x) { toast(why(x), 'error') }
  }
  const running = !!scan?.scanning
  return (
    <button className="btn sm ghost" aria-disabled={running} onClick={() => { if (!running) void start() }}>
      <IconRefresh size={16} /> <span aria-live="off">{running ? scanWords(scan) : 'Scan'}</span>
      <span className="sr-only" role="status">{running ? 'A scan is running' : ''}</span>
    </button>
  )
}
