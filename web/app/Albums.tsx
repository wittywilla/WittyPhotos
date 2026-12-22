// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Albums: their cover grid, the form that makes or changes one, and choosing one to add pictures to.
import { useCallback, useEffect, useState } from 'react'
import * as api from './api'
import { toast } from './toast'
import { why } from './bridge'
import { Pic } from './Pic'
import { Confirm, Dialog, EmptyState, IconImage, IconPlus, LoadError, Spinner } from './ui'

export function Cover({ id, name, sub, onClick, isNew }: { id: string; name: string; sub: string; onClick: () => void; isNew?: boolean }) {
  return (
    <button type="button" className={'wp-album' + (isNew ? ' new' : '')} onClick={onClick}>
      <span className="wp-album-img">{isNew ? <IconPlus size={34} /> : id ? <Pic id={id} width={480} /> : <IconImage size={34} />}</span>
      <b>{name}</b><span className="muted">{sub}</span>
    </button>
  )
}

const items = (n: number) => `${n} ${n === 1 ? 'item' : 'items'}`

export function AlbumsTab({ lib, me, refresh, onOpen }: { lib: api.Library; me: api.Me; refresh: number; onOpen: (id: number) => void }) {
  const [albums, setAlbums] = useState<api.Album[] | null>(null)
  const [failed, setFailed] = useState(false)
  const [making, setMaking] = useState(false)
  const load = useCallback(() => { setFailed(false); api.albums(lib.id).then((l) => setAlbums(l || [])).catch(() => setFailed(true)) }, [lib.id])
  useEffect(load, [load, refresh])
  if (failed) return <LoadError what="Albums" onRetry={load} />
  if (!albums) return <Spinner />
  return (
    <>
      <div className="wp-album-grid">
        {me.canPost && <Cover isNew id="" name="New album" sub={me.others ? 'Just for you, or shared' : 'A collection of your pictures'} onClick={() => setMaking(true)} />}
        {albums.map((a) => <Cover key={a.id} id={a.coverId} name={a.name} sub={items(a.count) + (a.ownerId !== me.id ? ` · from ${a.owner}` : a.shared ? ' · shared' : '')} onClick={() => onOpen(a.id)} />)}
      </div>
      {!albums.length && <EmptyState title="No albums yet" text={me.canPost ? 'Make one with New album, then add pictures to it from the timeline.' : me.others ? 'Albums someone shares with you appear here.' : 'There are no albums to look at.'} />}
      {making && <AlbumDialog lib={lib} others={me.others} onClose={() => setMaking(false)} onSaved={() => { setMaking(false); load() }} />}
    </>
  )
}

export function AlbumDialog({ lib, others, album, onClose, onSaved }: { lib: api.Library; others: boolean; album?: api.Album; onClose: () => void; onSaved: (a?: api.Album) => void }) {
  const [name, setName] = useState(album?.name || '')
  const [desc, setDesc] = useState(album?.description || '')
  const [shared, setShared] = useState(album?.shared || false)
  const [err, setErr] = useState('')
  const save = async (e: React.FormEvent) => {
    e.preventDefault()
    if (!name.trim()) { setErr('An album needs a name.'); return }
    try {
      if (album) { await api.changeAlbum(album.id, name, desc, shared); onSaved() }
      else onSaved(await api.makeAlbum(lib.id, name, desc, shared))
    } catch (x) { setErr(why(x)) }
  }
  return (
    <Dialog title={album ? 'Album details' : 'New album'} onClose={onClose}
      actions={<><button type="button" className="btn ghost" onClick={onClose}>Cancel</button><button className="btn primary" form="album-form">{album ? 'Save' : 'Make album'}</button></>}>
      <form id="album-form" className="wp-form" onSubmit={save}>
        <label>Name<input className="input" value={name} maxLength={200} required onChange={(e) => setName(e.target.value)} /></label>
        <label>Description<textarea className="input" maxLength={4000} rows={3} value={desc} onChange={(e) => setDesc(e.target.value)} /></label>
        {others && <label className="check"><input type="checkbox" checked={shared} onChange={(e) => setShared(e.target.checked)} /> Shared: everyone who can open this library sees it</label>}
        {err && <p className="error" role="alert">{err}</p>}
      </form>
    </Dialog>
  )
}

export function AlbumHeader({ id, lib, me, onBack, onChanged }: { id: number; lib: api.Library; me: api.Me; onBack: () => void; onChanged: () => void }) {
  const [a, setA] = useState<api.Album | null>(null)
  const [edit, setEdit] = useState(false)
  const [sure, setSure] = useState(false)
  const load = useCallback(() => { api.albums(lib.id).then((l) => setA(l.find((x) => x.id === id) || null)).catch(() => {}) }, [id, lib.id])
  useEffect(load, [load])
  const own = a && (a.ownerId === me.id || me.admin)
  const remove = async () => {
    if (!a) return
    try { await api.deleteAlbum(a.id); onBack(); onChanged() } catch (x) { toast(why(x), 'error') }
  }
  return (
    <div className="wp-sub">
      <button className="btn sm ghost" onClick={onBack}>‹ Albums</button>
      <div className="grow"><h2>{a?.name || ''}</h2>{a?.description && <p className="muted">{a.description}</p>}</div>
      {own && <button className="btn sm ghost" onClick={() => setEdit(true)}>Details</button>}
      {own && <button className="btn sm ghost" onClick={() => setSure(true)}>Delete album</button>}
      {edit && a && <AlbumDialog lib={lib} others={me.others} album={a} onClose={() => setEdit(false)} onSaved={() => { setEdit(false); load(); onChanged() }} />}
      {sure && a && <Confirm title={`Delete the album “${a.name}”?`} body="The pictures stay in the library." confirm="Delete album" danger onAnswer={(y) => { setSure(false); if (y) void remove() }} />}
    </div>
  )
}

/** Choose an album, or make one, to put these pictures in. `holding` marks albums that have them. */
export function AddToAlbum({ lib, me, ids, onClose, onDone }: { lib: api.Library; me: api.Me; ids: string[]; onClose: () => void; onDone: () => void }) {
  const [list, setList] = useState<api.Album[] | null>(null)
  const [holding, setHolding] = useState<Set<number>>(new Set())
  const [making, setMaking] = useState(false)
  useEffect(() => {
    api.albums(lib.id).then(setList).catch(() => setList([]))
    if (ids.length === 1) api.albums(lib.id, ids[0]).then((l) => setHolding(new Set(l.map((a) => a.id)))).catch(() => {})
  }, [lib.id, ids])
  const add = async (a: api.Album) => {
    try { const r = await api.addToAlbum(a.id, ids); toast(`${r.added} added to ${a.name}`, 'success'); onDone() } catch (x) { toast(why(x), 'error') }
  }
  const mine = (list || []).filter((a) => a.ownerId === me.id || me.admin)
  return (
    <Dialog title="Add to album" onClose={onClose} actions={<button className="btn ghost" onClick={onClose}>Cancel</button>}>
      {!list ? <Spinner /> : (
        <ul className="wp-pick">
          <li><button className="btn" onClick={() => setMaking(true)}><IconPlus /> New album</button></li>
          {mine.map((a) => <li key={a.id}><button className="btn ghost" onClick={() => void add(a)}>{a.name}<span className="muted">{holding.has(a.id) ? ' · has it' : ` · ${items(a.count)}`}</span></button></li>)}
        </ul>
      )}
      {list && !mine.length && <p className="muted">You have no albums yet. Make one.</p>}
      {making && <AlbumDialog lib={lib} others={me.others} onClose={() => setMaking(false)} onSaved={(a) => { setMaking(false); if (a) void add(a) }} />}
    </Dialog>
  )
}

export function RemoveFromAlbum({ album, ids, onDone }: { album: number; ids: string[]; onDone: () => void }) {
  const remove = async () => {
    try { await api.removeFromAlbum(album, ids); onDone() } catch { toast("Couldn't change the album", 'error') }
  }
  return <button className="btn sm" disabled={!ids.length} onClick={remove}>Remove from album</button>
}
