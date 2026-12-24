// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// WittyPhotos' picture viewer: one picture filling the page over the library. Step through the
// list, zoom, slideshow, its details, its albums and its heart. With a remote: Left and Right
// step, Enter starts or stops the slideshow, Down reaches the buttons, Back closes. A video plays
// in the app's own player (witty.play), which a page of its own can't draw; a live photo's clip
// plays on the picture itself.
import { useEffect, useRef, useState } from 'react'
import * as api from './api'
import { AddToAlbum } from './Albums'
import { host, why } from './bridge'
import { fmtSize, takenDate, takenTime } from './format'
import { TOO_LARGE, canSave, saveOriginal } from './original'
import { hold, isLive, motionAddress, planFor } from './motion'
import { Pic, pics } from './Pic'
import { fingers, fromMiddle, keep, toggleAt, zoomAt, type View } from './zoom'
import { viewerWidths } from './sizes'
import { SLIDE_SECONDS, slideDelay, toggleSlide } from './slideshow'
import { toast } from './toast'
import { IconCast, IconClose, IconDownload, IconExternal, IconInfo, IconLeft, IconPause, IconPlay, IconPlus, IconRight } from './ui'


export default function Viewer({ id, list, next: after, before, total, lib, me, onOpen, onClose, onChanged }: {
  id: string; list: api.Photo[]; next: string | null; before: number; total: number; lib: api.Library; me: api.Me; onOpen: (id: string) => void; onClose: () => void; onChanged: () => void
}) {
  const [d, setD] = useState<api.PhotoDetail | null>(null)
  const [err, setErr] = useState('')
  const [info, setInfo] = useState(false)
  const [view, setView] = useState<View>({ zoom: 1, x: 0, y: 0 })
  const { zoom, x: panX, y: panY } = view
  const pan = { x: panX, y: panY }
  const [dir, setDir] = useState<'next' | 'prev' | ''>('')
  const lastI = useRef(-1)
  const [slide, setSlide] = useState(0) // seconds per picture, 0 = stopped
  const [album, setAlbum] = useState(false)
  const [loadedFull, setLoadedFull] = useState(false)
  const stage = useRef<HTMLDivElement | null>(null)
  const i = list.findIndex((p) => p.id === id)
  const here = i >= 0 ? list[i] : null
  const prev = i > 0 ? list[i - 1] : null
  const next = i >= 0 && i + 1 < list.length ? list[i + 1] : null
  useEffect(() => { setDir(lastI.current < 0 || i < 0 ? '' : i > lastI.current ? 'next' : i < lastI.current ? 'prev' : ''); lastI.current = i }, [i])
  const widths = viewerWidths({ w: window.innerWidth, h: window.innerHeight }, window.devicePixelRatio, zoom)

  useEffect(() => {
    setD(null); setErr(''); setView({ zoom: 1, x: 0, y: 0 }); setLoadedFull(false)
    let live = true
    api.photo(id).then((r) => { if (live) setD(r) }).catch((e) => { if (live) setErr(why(e)) })
    stage.current?.focus({ preventScroll: true })
    return () => { live = false }
  }, [id])

  // Having the next picture ready makes stepping feel instant.
  useEffect(() => {
    const ahead = [list[i + 1], list[i - 1], list[i + 2]]
    for (const p of ahead) if (p?.kind === 'photo') void pics.url(p.id, widths.preview, 'thumbnail').then((u) => { new Image().src = u }).catch(() => {})
  }, [i, list]) // eslint-disable-line react-hooks/exhaustive-deps

  const kind = d?.kind ?? here?.kind
  // Slideshow: a stopped one stays put; clips are skipped over.
  useEffect(() => {
    if (!slide) return
    const t = setTimeout(() => { if (after !== null) onOpen(after) }, slideDelay(slide))
    return () => clearTimeout(t)
  }, [slide, id, after]) // eslint-disable-line react-hooks/exhaustive-deps

  // A live photo's motion: inline and muted, from the clip's address. With no clip (the host says so), no Live button.
  const [clip, setClip] = useState<string | null>(null)
  const [moving, setMoving] = useState(false)
  const holder = useRef<ReturnType<typeof hold> | null>(null)
  holder.current ??= hold(setMoving)
  // The Live button plays while it is held; a short press or the keyboard toggles it.
  const held = useRef(false)
  const buttonHolder = useRef<ReturnType<typeof hold> | null>(null)
  buttonHolder.current ??= hold((on) => { if (on) held.current = true; setMoving(on) })
  const askClip = (live: () => boolean) => motionAddress(id, (item, o) => host().image(item, o)).then((a) => { if (live()) setClip(a) }, () => { if (live()) setClip(null) })
  useEffect(() => {
    setClip(null); setMoving(false)
    if (!isLive(d)) return
    let live = true
    void askClip(() => live)
    return () => { live = false }
  }, [id, d?.live]) // eslint-disable-line react-hooks/exhaustive-deps
  const plan = planFor(d, clip)
  const toggleMotion = (e: React.MouseEvent) => {
    if (e.detail > 0 && held.current) { held.current = false; return } // the press that played it ended with this click
    setMoving((m) => !m)
  }
  // The address lasts ten minutes: when the clip won't load, ask for a fresh one once.
  const clipTried = useRef(false)
  useEffect(() => { clipTried.current = false }, [id])

  const size = () => { const r = stage.current?.getBoundingClientRect(); return { w: r?.width || window.innerWidth, h: r?.height || window.innerHeight } }
  // Zoom about the middle (the buttons and keys) or about a point (the wheel, a double tap, two fingers).
  const zoomBy = (f: number, at = { x: 0, y: 0 }) => setView((v) => zoomAt(v, f, at, size()))
  const panBy = (dx: number, dy: number) => setView((v) => keep({ ...v, x: v.x + dx, y: v.y + dy }, size()))
  const point = (e: { clientX: number; clientY: number }) => fromMiddle({ x: e.clientX, y: e.clientY }, stage.current!.getBoundingClientRect())
  const toggleFav = async () => {
    if (!d || !me.canReact) return
    const on = !d.favorite
    setD({ ...d, favorite: on })
    try { await api.setFavorite(d.id, on); onChanged() } catch { setD((x) => (x ? { ...x, favorite: !on } : x)); toast("Couldn't save that", 'error') }
  }
  // Save original: the file as the library holds it, through the bridge's save (a view can't download).
  const [saving, setSaving] = useState(false)
  const save = async () => {
    if (!d || saving) return
    setSaving(true)
    try {
      const r = await saveOriginal(d, { original: api.original, save: (f) => host().save(f) })
      if (r === 'saved') toast('Saved', 'success')
      else if (r === 'large') toast(TOO_LARGE, 'warning')
    } catch (e) { toast(why(e), 'error') } finally { setSaving(false) }
  }
  // Show it on another device: the app's own picker of the devices that can show it.
  const cast = async () => {
    try {
      const r = await host().cast({ item: id })
      if ('device' in r) toast(`Showing on ${r.device.name}`, 'success')
    } catch (e) { toast(why(e), 'error') }
  }
  // Only what the host says it can do is offered; without sharing there is the way into the app.
  const shareIt = () => host().share({ item: id }).catch((e) => toast(why(e), 'error'))
  const onKey = (e: React.KeyboardEvent) => {
    if ((e.target as HTMLElement).closest('.wp-dialog, .wp-info, input, select, textarea')) return
    const onStage = e.target === stage.current
    // On a television the arrows go from button to button; on the picture they step.
    const steps = onStage || (zoom === 1 && !document.documentElement.classList.contains('tv-mode'))
    switch (e.key) {
      case 'ArrowLeft': if (steps) { e.preventDefault(); if (zoom > 1) panBy(80, 0); else if (prev) onOpen(prev.id) } break
      case 'ArrowRight': if (steps) { e.preventDefault(); if (zoom > 1) panBy(-80, 0); else if (next) onOpen(next.id) } break
      case 'ArrowUp': if (onStage && zoom > 1) { e.preventDefault(); panBy(0, 80) } break
      case 'ArrowDown':
        if (onStage) {
          e.preventDefault()
          if (zoom > 1) panBy(0, -80)
          else stage.current?.parentElement?.querySelector<HTMLElement>('.wp-v-bar button')?.focus()
        }
        break
      case '+': case '=': zoomBy(1.5); break
      case '-': zoomBy(1 / 1.5); break
      case 'Home': if (zoom === 1 && list.length) { e.preventDefault(); onOpen(list[0].id) } break
      case 'End': if (zoom === 1 && list.length) { e.preventDefault(); onOpen(list[list.length - 1].id) } break
      case '0': setView({ zoom: 1, x: 0, y: 0 }); break
      case 'i': setInfo((o) => !o); break
      case 'f': void toggleFav(); break
      case ' ': case 'Enter': if (onStage) { e.preventDefault(); if (kind === 'video') void host().play({ item: id }); else setSlide(toggleSlide) } break
      case 'Escape': case 'GoBack': case 'BrowserBack': e.preventDefault(); e.stopPropagation(); if (info) setInfo(false); else if (zoom > 1) setView({ zoom: 1, x: 0, y: 0 }); else onClose(); break
      case 'Tab': trap(e); break
    }
  }
  // The viewer is modal: Tab stays among its own buttons.
  const trap = (e: React.KeyboardEvent) => {
    const root = (e.currentTarget as HTMLElement)
    const f = [...root.querySelectorAll<HTMLElement>('button:not([disabled]), select, [tabindex="0"], input')].filter((x) => x.offsetParent !== null)
    if (!f.length) return
    const first = f[0], last = f[f.length - 1], now = document.activeElement
    if (e.shiftKey && now === first) { e.preventDefault(); last.focus() }
    else if (!e.shiftKey && now === last) { e.preventDefault(); first.focus() }
  }
  // Mouse: drag pans a zoomed picture, the wheel zooms about the pointer. Touch: swipe to step, two fingers zoom.
  const drag = useRef<{ x: number; y: number; px: number; py: number } | null>(null)
  const touches = useRef(new Map<number, { x: number; y: number }>())
  const pinch = useRef<{ gap: number } | null>(null)
  const swipe = useRef<number | null>(null)
  const title = d?.title ?? here?.title
  return (
    <div className="wp-viewer" role="dialog" aria-modal="true" aria-label={title || 'Picture'} onKeyDown={onKey}>
      <div className="wp-stage" ref={stage} tabIndex={0} aria-label="Picture. Left and right step, OK starts a slideshow."
        onWheel={(e) => { if (kind === 'photo') zoomBy(e.deltaY < 0 ? 1.25 : 0.8, point(e)) }}
        onDoubleClick={(e) => { if (kind === 'photo') setView((v) => toggleAt(v, point(e), size())) }}
        onPointerEnter={() => holder.current?.enter()} onPointerLeave={() => holder.current?.leave()}
        onPointerDown={(e) => {
          holder.current?.press()
          touches.current.set(e.pointerId, { x: e.clientX, y: e.clientY })
          if (touches.current.size === 2) { const [a, b] = [...touches.current.values()]; pinch.current = { gap: fingers(a, b).gap }; drag.current = null; return }
          if (zoom > 1) { drag.current = { x: e.clientX, y: e.clientY, px: pan.x, py: pan.y }; (e.target as Element).setPointerCapture?.(e.pointerId) }
        }}
        onPointerMove={(e) => {
          if (touches.current.has(e.pointerId)) touches.current.set(e.pointerId, { x: e.clientX, y: e.clientY })
          if (pinch.current && touches.current.size === 2) {
            const [a, b] = [...touches.current.values()]
            const f = fingers(a, b)
            if (pinch.current.gap > 0 && f.gap > 0) { const k = f.gap / pinch.current.gap; pinch.current = { gap: f.gap }; zoomBy(k, point({ clientX: f.mid.x, clientY: f.mid.y })) }
            return
          }
          if (drag.current) setView((v) => keep({ ...v, x: drag.current!.px + e.clientX - drag.current!.x, y: drag.current!.py + e.clientY - drag.current!.y }, size()))
        }}
        onPointerUp={(e) => { touches.current.delete(e.pointerId); if (touches.current.size < 2) pinch.current = null; drag.current = null; holder.current?.release() }}
        onPointerCancel={(e) => { touches.current.delete(e.pointerId); pinch.current = null; drag.current = null; holder.current?.release() }}
        onTouchStart={(e) => { swipe.current = e.touches.length === 1 ? e.touches[0].clientX : null }}
        onTouchEnd={(e) => {
          if (swipe.current === null || zoom > 1 || pinch.current) return
          const dx = e.changedTouches[0].clientX - swipe.current
          if (dx > 60 && prev) onOpen(prev.id); else if (dx < -60 && next) onOpen(next.id)
        }}>
        {err && <div className="wp-msg" role="alert">{err}</div>}
        {kind === 'video' && (
          <div className="wp-video">
            <Pic id={id} width={widths.preview} className="wp-img" near={0} full />
            <button className="btn primary wp-playbtn" onClick={() => void host().play({ item: id })}><IconPlay size={20} /> Play</button>
          </div>
        )}
        {kind === 'photo' && (
          <div className="wp-img-wrap" data-dir={dir} style={{ transform: `translate(${pan.x}px, ${pan.y}px) scale(${zoom})` }}>
            {/* A sharp preview first, then the full picture. */}
            <Pic id={id} width={widths.preview} className="wp-img under" near={0} full style={{ visibility: loadedFull ? 'hidden' : 'visible' }}>
              {d && <button type="button" className="btn primary" disabled={saving} onClick={() => void save()}>Save original</button>}
            </Pic>
            <FullPicture id={id} width={widths.full} alt={title || ''} onLoad={() => setLoadedFull(true)} />
            {plan === 'inline' && moving && clip && <video className="wp-img wp-motion" src={clip} autoPlay muted loop playsInline aria-hidden="true"
              onError={() => { if (!clipTried.current) { clipTried.current = true; void askClip(() => true) } }} />}
          </div>
        )}
        {prev && <button className="wp-nav prev" onClick={() => onOpen(prev.id)} aria-label="Previous picture"><IconLeft size={32} /></button>}
        {next && <button className="wp-nav next" onClick={() => onOpen(next.id)} aria-label="Next picture"><IconRight size={32} /></button>}
      </div>
      <div className="sr-only" role="status" aria-live="polite">{i >= 0 ? `Picture ${before + i + 1} of ${total}${title ? `: ${title}` : ''}` : ''}</div>
      <div className="wp-v-bar" role="toolbar" aria-label="Picture actions">
        <button className="ibtn" onClick={onClose} aria-label="Close" title="Close (Esc)"><IconClose /></button>
        <div className="wp-v-title"><b>{title}</b>{d && <span>{takenDate(d.takenAt, d.datePrecision)}{d.takenAt && !d.datePrecision ? `, ${takenTime(d.takenAt)}` : ''}{i >= 0 && total > 1 ? ` · ${before + i + 1} of ${total}` : ''}</span>}</div>
        {me.canReact && <button className={'ibtn' + (d?.favorite ? ' on' : '')} onClick={() => void toggleFav()} aria-pressed={!!d?.favorite} aria-label="Favourite" title="Favourite (F)">{d?.favorite ? '♥' : '♡'}</button>}
        {plan === 'inline' && <button className={'btn sm wp-live' + (moving ? ' primary' : '')} onClick={toggleMotion} aria-pressed={moving}
          onPointerDown={() => { held.current = false; buttonHolder.current?.press() }} onPointerUp={() => buttonHolder.current?.release()}
          onPointerLeave={() => buttonHolder.current?.release()} onPointerCancel={() => buttonHolder.current?.release()}
          title="Live photo: hold the picture or this button to play it">Live</button>}
        {me.canPost && <button className="ibtn" onClick={() => setAlbum(true)} aria-label="Add to album" title="Add to album"><IconPlus /></button>}
        {kind === 'photo' && d && <button className="ibtn" disabled={saving} onClick={() => void save()} aria-label="Save original" title={canSave(d.sizeBytes) ? 'Save original' : 'Save original: ' + TOO_LARGE}><IconDownload /></button>}
        {host().can('cast') && <button className="ibtn" onClick={() => void cast()} aria-label="Show on another device" title="Show on another device"><IconCast /></button>}
        {host().can('share') && <button className="ibtn" onClick={() => void shareIt()} aria-label="Share" title="Share"><IconExternal /></button>}
        {!host().can('share') && <button className="ibtn" onClick={() => void host().navigate({ page: 'detail', params: { item: id } })} aria-label="Open in the app, to share it" title="Open in the app, to share it"><IconExternal /></button>}
        <select className="select sm" value={slide} aria-label="Slideshow" onChange={(e) => setSlide(Number(e.target.value))}>
          <option value={0}>Slideshow</option>
          {SLIDE_SECONDS.map((s) => <option key={s} value={s}>{s} s per picture</option>)}
        </select>
        <button className="ibtn" onClick={() => setSlide(toggleSlide)} aria-label={slide ? 'Stop the slideshow' : 'Start the slideshow'}>{slide ? <IconPause /> : <IconPlay />}</button>
        <button className="ibtn" onClick={() => zoomBy(1.5)} aria-label="Zoom in" title="Zoom in (+)">＋</button>
        <button className="ibtn" onClick={() => zoomBy(1 / 1.5)} aria-label="Zoom out" title="Zoom out (-)">－</button>
        <button className={'ibtn' + (info ? ' on' : '')} onClick={() => setInfo(!info)} aria-pressed={info} aria-label="Details" title="Details (I)"><IconInfo /></button>
      </div>
      {info && d && <InfoPanel d={d} onClose={() => setInfo(false)} />}
      {album && d && <AddToAlbum lib={lib} me={me} ids={[d.id]} onClose={() => setAlbum(false)} onDone={() => { setAlbum(false); onChanged() }} />}
    </div>
  )
}

/** The full picture at the width asked. A wider one (zoomed in) replaces the first only once it has loaded, so the picture never blinks. */
function FullPicture({ id, width, alt, onLoad }: { id: string; width: number; alt: string; onLoad: () => void }) {
  const [src, setSrc] = useState('')
  const tried = useRef(false)
  useEffect(() => { setSrc('') }, [id])
  useEffect(() => {
    tried.current = false
    let live = true
    void pics.url(id, width, 'poster').then((u) => {
      if (!live) return
      const img = new Image()
      img.onload = () => { if (live) { setSrc(u); } }
      img.onerror = () => { if (live && !tried.current) { tried.current = true; void pics.url(id, width, 'poster', true).then((again) => { if (live) setSrc(again) }).catch(() => {}) } }
      img.src = u
    }).catch(() => {})
    return () => { live = false }
  }, [id, width])
  return src ? <img className="wp-img" src={src} alt={alt} draggable={false} onLoad={onLoad}
    onError={() => { if (tried.current) return setSrc(''); tried.current = true; void pics.url(id, width, 'poster', true).then(setSrc).catch(() => {}) }} /> : null
}

/** What the picture says about itself, as a list. */
export function details(d: api.PhotoDetail): [string, string][] {
  const camera = [d.make && d.model.startsWith(d.make) ? '' : d.make, d.model].filter(Boolean).join(' ')
  const exposure = [d.fNumber ? `f/${d.fNumber.toFixed(1)}` : '', d.exposure ? `${d.exposure} s` : '', d.iso ? `ISO ${d.iso}` : '', d.focalMm ? `${Math.round(d.focalMm)} mm` : ''].filter(Boolean).join(' · ')
  const rows: [string, string][] = [
    ['Taken', d.takenAt ? [takenDate(d.takenAt, d.datePrecision), takenTime(d.takenAt, d.datePrecision)].filter(Boolean).join(', ') : ''],
    ['File', d.fileName],
    ['Size', d.width && d.height ? `${d.width} × ${d.height}` : ''],
    ['File size', fmtSize(d.sizeBytes)],
    ['Folder', d.folder],
    ['Camera', camera],
    ['Lens', d.lens],
    ['Exposure', exposure],
    ['Place', d.lat != null && d.lon != null ? `${d.lat.toFixed(5)}, ${d.lon.toFixed(5)}` : ''],
    ['Altitude', d.alt ? `${Math.round(d.alt)} m above sea level` : ''],
  ]
  return rows.filter(([, v]) => v)
}

function InfoPanel({ d, onClose }: { d: api.PhotoDetail; onClose: () => void }) {
  return (
    <aside className="wp-info" aria-label="Details">
      <div className="wp-info-head"><h2>Details</h2><button className="ibtn" onClick={onClose} aria-label="Close details"><IconClose /></button></div>
      <dl>{details(d).map(([k, v]) => <div key={k}><dt>{k}</dt><dd>{v}</dd></div>)}</dl>
    </aside>
  )
}
