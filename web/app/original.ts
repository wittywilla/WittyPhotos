// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// PHO-033: Save original. A view can't download, so the page asks the module's route for the file
// (the first file of the picture, as the library holds it) and hands the bytes to the bridge's
// `save`, which puts them where the person chooses. `save` takes at most 64 MB: a larger file says so
// without being asked for.

/** The most the bridge's `save` takes. */
export const MOST_SAVED = 64 * 1024 * 1024

/** What the page says of a file that is too large. */
export const TOO_LARGE = 'This file is larger than 64 MB, which is the most a page can save. Open it in the app to download it.'

/** Whether the page may offer to save a file of this many bytes (a size it doesn't know is tried). */
export const canSave = (bytes: number) => !(bytes > MOST_SAVED)

/** A file name the bridge takes: 1 to 120 characters, none of `/ \ : * ? " < > |` or a control character, not `.` or `..`. */
export function saveName(name: string): string {
  // eslint-disable-next-line no-control-regex
  let n = name.split(/[\\/]/).pop()!.replace(/[:*?"<>|\u0000-\u001f\u007f]/g, '_').trim()
  if (n.length > 120) {
    const dot = n.lastIndexOf('.')
    const ext = dot > 0 && n.length - dot <= 12 ? n.slice(dot) : ''
    n = n.slice(0, 120 - ext.length) + ext
  }
  return n === '' || n === '.' || n === '..' ? 'picture' : n
}

const TYPES: Record<string, string> = {
  jpg: 'image/jpeg', jpeg: 'image/jpeg', png: 'image/png', gif: 'image/gif', webp: 'image/webp', avif: 'image/avif',
  heic: 'image/heic', heif: 'image/heif', tif: 'image/tiff', tiff: 'image/tiff', bmp: 'image/bmp', svg: 'image/svg+xml',
  mov: 'video/quicktime', mp4: 'video/mp4', m4v: 'video/x-m4v',
}

/** The media type a file's ending says; the one for any file when it says nothing known (camera RAW files too). */
export function typeOf(name: string): string {
  const dot = name.lastIndexOf('.')
  return (dot >= 0 && TYPES[name.slice(dot + 1).toLowerCase()]) || 'application/octet-stream'
}

/** What the page needs of the host to save a picture. */
export type Saver = {
  original(id: number): Promise<ArrayBuffer>
  save(file: { name: string; type: string; data: ArrayBuffer }): Promise<{ saved: boolean }>
}

/** What came of it: `saved`, `declined` (the person said no), or `large` (not asked for). A failure is thrown. */
export async function saveOriginal(d: { id: number; fileName: string; sizeBytes: number }, host: Saver): Promise<'saved' | 'declined' | 'large'> {
  if (!canSave(d.sizeBytes)) return 'large'
  const data = await host.original(d.id)
  // The route refuses what is too large by itself, but a size the page didn't know is checked here too.
  if (data.byteLength > MOST_SAVED) return 'large'
  const { saved } = await host.save({ name: saveName(d.fileName), type: typeOf(d.fileName), data })
  return saved ? 'saved' : 'declined'
}
