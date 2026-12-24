// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// WittyPhotos' own routes (api.json), as the pages call them.
import { call } from './bridge'

export type Me = { id: string; name: string; admin: boolean; canPost: boolean; canReact: boolean; others: boolean }
export type Library = { id: string; name: string }
export type Photo = { id: string; title: string; kind: 'photo' | 'video'; takenAt: number; datePrecision?: 'year' | 'month'; width: number; height: number; raw: boolean; favorite: boolean }
export type PhotoDetail = Photo & {
  fileName: string; folder: string; sizeBytes: number; make: string; model: string; lens: string; exposure: string
  fNumber: number; iso: number; focalMm: number; lat?: number; lon?: number; alt: number
  /** A short clip beside the picture: a live photo. */
  live?: boolean
}
/** How a library's scan is going. The total comes once the server has counted the files. */
export type Scan = { scanning: boolean; done: number; found: number; total?: number }
export type Month = { ym: number; count: number }
export type Folder = { folder: string; count: number; coverId: string }
export type Album = { id: number; libraryId: string; ownerId: string; owner: string; name: string; description: string; shared: boolean; count: number; coverId: string }
export type Group = { lat: number; lon: number; count: number; coverId: string; south: number; west: number; north: number; east: number; from: number; to: number }
export type Places = { clusters: Group[]; truncated: boolean; bounds?: { south: number; west: number; north: number; east: number; count: number } }
export type OnlineMap = { tiles: string; attribution: string; outline: boolean }
/** Which pictures of a library: all, or only favourites, an album's, a folder's or a search's. */
export type Filter = { favorites?: boolean; album?: number; folder?: string; search?: string }

const query = (library: string, f: Filter, more: Record<string, string | number> = {}) => {
  const q: Record<string, string | number> = { library, ...more }
  if (f.favorites) q.favorites = '1'
  if (f.album) q.album = f.album
  if (f.folder !== undefined) q.folder = f.folder
  if (f.search) q.search = f.search
  return q
}

export const me = () => call<Me>('getMe')
export const libraries = () => call<Library[]>('listLibraries')
export const months = (library: string, f: Filter) => call<Month[]>('listMonths', { query: query(library, f) })
export const photos = (library: string, f: Filter, more: Record<string, string | number>) =>
  call<{ photos: Photo[]; nextCursor: string }>('listPhotos', { query: query(library, f, more) })
export const folders = (library: string) => call<Folder[]>('listFolders', { query: { library } })
export const places = (library: string, more: Record<string, string | number>) => call<Places>('listPlaces', { query: { library, ...more } })
export const photo = (id: string) => call<PhotoDetail>('getPhoto', { path: { id } })
export const pictureState = (id: string) => call<{ why: 'making' | 'unreadable' | 'none' }>('getPictureState', { path: { id } })
export const original = (id: string) => call<ArrayBuffer>('getOriginal', { path: { id } })
export const setFavorite = (id: string, on: boolean) => call<{ favorite: boolean }>('setFavorite', { path: { id }, body: { on } })
export const albums = (library: string, item?: string) => call<Album[]>('listAlbums', { query: item ? { library, item } : { library } })
export const albumItems = (id: number) => call<{ ids: string[] }>('listAlbumItems', { path: { id } })
export const makeAlbum = (libraryId: string, name: string, description: string, shared: boolean) =>
  call<Album>('createAlbum', { body: { libraryId, name, description, shared } })
export const changeAlbum = (id: number, name: string, description: string, shared: boolean) => call('updateAlbum', { path: { id }, body: { name, description, shared } })
export const deleteAlbum = (id: number) => call('deleteAlbum', { path: { id } })
export const addToAlbum = (id: number, ids: string[]) => call<{ added: number }>('addAlbumItems', { path: { id }, body: { ids } })
export const removeFromAlbum = (id: number, ids: string[]) => call('removeAlbumItems', { path: { id }, body: { ids } })
export const scanning = (library: string) => call<Scan>('getScan', { path: { id: library } })
export const scan = (library: string) => call<Scan>('startScan', { path: { id: library } })
export const onlineMap = () => call<OnlineMap>('getMap')
export const setOutline = (outline: boolean) => call('setMapOutline', { body: { outline } })
