// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The made-up host scripts/browser.mjs uses: serves a page that holds a view in a sandboxed frame and
// answers the view bridge, serves the built views under the content rules a host gives a view, and
// gives WittyPhotos' routes from a few pictures it draws itself (no file of anyone's is used).
import { readFileSync, existsSync } from 'node:fs'
import { join, extname } from 'node:path'
import { deflateSync } from 'node:zlib'

const crc = (() => {
  const t = new Uint32Array(256).map((_, n) => { let c = n; for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1; return c >>> 0 })
  return (b) => { let c = 0xffffffff; for (const x of b) c = t[(c ^ x) & 255] ^ (c >>> 8); return (c ^ 0xffffffff) >>> 0 }
})()
const chunk = (type, data) => {
  const b = Buffer.alloc(12 + data.length)
  b.writeUInt32BE(data.length, 0)
  b.write(type, 4, 'latin1')
  data.copy(b, 8)
  b.writeUInt32BE(crc(b.subarray(4, 8 + data.length)), 8 + data.length)
  return b
}
/** A small PNG of two colours, drawn here. */
export function png(w, h, [r, g, b], [r2, g2, b2]) {
  const raw = Buffer.alloc((w * 3 + 1) * h)
  for (let y = 0; y < h; y++) {
    raw[y * (w * 3 + 1)] = 0
    for (let x = 0; x < w; x++) {
      const o = y * (w * 3 + 1) + 1 + x * 3
      const t = (x + y) % 40 < 20
      raw[o] = t ? r : r2; raw[o + 1] = t ? g : g2; raw[o + 2] = t ? b : b2
    }
  }
  const head = Buffer.alloc(13)
  head.writeUInt32BE(w, 0); head.writeUInt32BE(h, 4); head[8] = 8; head[9] = 2
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(raw)), chunk('IEND', Buffer.alloc(0))])
}

const at = (s) => Date.parse(s + 'Z') / 1000
const SHAPES = [[4000, 3000], [3000, 4000], [4000, 2250], [3000, 3000]]
export const PHOTOS = Array.from({ length: 12 }, (_, i) => {
  const [width, height] = SHAPES[i % 4]
  const month = i < 5 ? '2025-06' : i < 9 ? '2025-05' : '2024-12'
  return { id: 101 + i, title: `Test picture ${i + 1}`, kind: i === 11 ? 'video' : 'photo', takenAt: at(`${month}-${String(10 + i).padStart(2, '0')}T12:00:00`), width, height, raw: i === 3, favorite: i === 0 }
})
const place = (p, i) => (i < 6 ? { lat: 52.37 + i * 0.002, lon: 4.9 + i * 0.002 } : i < 9 ? { lat: 48.85, lon: 2.35 } : null)

/** A made-up clip: 64 by 64, 0.3 seconds, H.264 in MP4, no sound. */
const CLIP = Buffer.from('AAAAIGZ0eXBpc29tAAACAGlzb21pc28yYXZjMW1wNDEAAAMxbW9vdgAAAGxtdmhkAAAAAAAAAAAAAAAAAAAD6AAAASwAAQAAAQAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAgAAAlx0cmFrAAAAXHRraGQAAAADAAAAAAAAAAAAAAABAAAAAAAAASwAAAAAAAAAAAAAAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAABAAAAAAAAAAAAAAAAAABAAAAAAEAAAABAAAAAAAAkZWR0cwAAABxlbHN0AAAAAAAAAAEAAAEsAAAAAAABAAAAAAHUbWRpYQAAACBtZGhkAAAAAAAAAAAAAAAAAAAoAAAADABVxAAAAAAALWhkbHIAAAAAAAAAAHZpZGUAAAAAAAAAAAAAAABWaWRlb0hhbmRsZXIAAAABf21pbmYAAAAUdm1oZAAAAAEAAAAAAAAAAAAAACRkaW5mAAAAHGRyZWYAAAAAAAAAAQAAAAx1cmwgAAAAAQAAAT9zdGJsAAAAu3N0c2QAAAAAAAAAAQAAAKthdmMxAAAAAAAAAAEAAAAAAAAAAAAAAAAAAAAAAEAAQABIAAAASAAAAAAAAAABFExhdmM2My4xLjEwMiBsaWJ4MjY0AAAAAAAAAAAAAAAAGP//AAAAMWF2Y0MBQsAK/+EAGGdCwAqmERCbARAAAAMAEAAAAwFA8SJhGAEABmjIQgOSyAAAABBwYXNwAAAAAQAAAAEAAAAUYnRydAAAAAAAAEdaAAAAAAAAABhzdHRzAAAAAAAAAAEAAAADAAAEAAAAABRzdHNzAAAAAAAAAAEAAAABAAAAHHN0c2MAAAAAAAAAAQAAAAEAAAADAAAAAQAAACBzdHN6AAAAAAAAAAAAAAADAAACmQAAAAoAAAAKAAAAFHN0Y28AAAAAAAAAAQAAA2EAAABhdWR0YQAAAFltZXRhAAAAAAAAACFoZGxyAAAAAAAAAABtZGlyYXBwbAAAAAAAAAAAAAAAACxpbHN0AAAAJKl0b28AAAAcZGF0YQAAAAEAAAAATGF2ZjYzLjEuMTAyAAAACGZyZWUAAAK1bWRhdAAAAnMGBf//b9xF6b3m2Ui3lizYINkj7u94MjY0IC0gY29yZSAxNjUgcjMyMjIgYjM1NjA1YSAtIEguMjY0L01QRUctNCBBVkMgY29kZWMgLSBDb3B5bGVmdCAyMDAzLTIwMjUgLSBodHRwOi8vd3d3LnZpZGVvbGFuLm9yZy94MjY0Lmh0bWwgLSBvcHRpb25zOiBjYWJhYz0wIHJlZj0xNiBkZWJsb2NrPTE6MDowIGFuYWx5c2U9MHgxOjB4MTMxIG1lPXVtaCBzdWJtZT0xMCBwc3k9MSBwc3lfcmQ9MS4wMDowLjAwIG1peGVkX3JlZj0xIG1lX3JhbmdlPTI0IGNocm9tYV9tZT0xIHRyZWxsaXM9MiA4eDhkY3Q9MCBjcW09MCBkZWFkem9uZT0yMSwxMSBmYXN0X3Bza2lwPTEgY2hyb21hX3FwX29mZnNldD0tMiB0aHJlYWRzPTIgbG9va2FoZWFkX3RocmVhZHM9MSBzbGljZWRfdGhyZWFkcz0wIG5yPTAgZGVjaW1hdGU9MSBpbnRlcmxhY2VkPTAgYmx1cmF5X2NvbXBhdD0wIGNvbnN0cmFpbmVkX2ludHJhPTAgYmZyYW1lcz0wIHdlaWdodHA9MCBrZXlpbnQ9MjUwIGtleWludF9taW49MTAgc2NlbmVjdXQ9NDAgaW50cmFfcmVmcmVzaD0wIHJjX2xvb2thaGVhZD02MCByYz1jcmYgbWJ0cmVlPTEgY3JmPTQwLjAgcWNvbXA9MC42MCBxcG1pbj0wIHFwbWF4PTY5IHFwc3RlcD00IGlwX3JhdGlvPTEuNDAgYXE9MToxLjAwAIAAAAAeZYiCB/iIwUAAQA44ABqOAAXuNvvrrrrrrrrrrrrwAAAABkGaHA7wjAAAAAZBmioDfCM=', 'base64')

const TYPES = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css' }

const HOST_PAGE = `<!doctype html><meta charset="utf-8"><title>host</title>
<style>html,body,iframe{margin:0;width:100%;height:100%;border:0}</style>
<iframe id="v" sandbox="allow-scripts"></iframe>
<script src="/host.js"></script>`

const HOST_JS = `
const view = new URLSearchParams(location.search).get('view')
const frame = document.getElementById('v')
window.__log = []
window.__violations = []
const params = { library: '7' }
const answers = {
  hello: () => ({ api: '7', module: 'wittyphotos', view, params, person: { id: 1, name: 'Alex', admin: true }, device: 'web', platform: 'web', theme: { mode: 'dark', tokens: {} }, locale: 'en' }),
  call: async (p) => {
    if (p.operation === 'addAlbumItems') window.__log.push(['addAlbumItems', p.path, p.body])
    const r = await fetch('/api/' + p.operation, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(p) })
    // A route that answers bytes (getOriginal) gives the view an ArrayBuffer, as the real bridge does.
    if (r.ok && r.headers.get('content-type') === 'application/octet-stream') return await r.arrayBuffer()
    const j = await r.json()
    if (!r.ok) throw { code: -32000, message: j.message || 'failed', data: { code: 'failed', status: r.status } }
    return j
  },
  image: async (p) => {
    if (p.kind !== 'motion') return { url: location.origin + '/api/items/' + p.item + '/image?w=' + (p.width || 0) + '&kind=' + (p.kind || 'poster') }
    // Like the real host: an address for an item with a clip, the problem WM4008 for one without.
    const r = await fetch('/api/clip?item=' + encodeURIComponent(p.item))
    if (!r.ok) throw { code: -32000, message: 'item ' + p.item + ' has no motion clip', data: { code: 'WM4008', status: 404 } }
    return { url: location.origin + (await r.json()).path }
  },
  navigate: (p) => { window.__log.push(['navigate', p]); return {} },
  cast: (p) => { window.__log.push(['cast', p]); return { device: { id: 'tv', name: 'Living room' } } },
  save: (p) => { window.__log.push(['save', { name: p.name, type: p.type, bytes: p.data.byteLength }]); return { saved: true } },
  play: (p) => { window.__log.push(['play', p]); return {} },
  notify: (p) => { window.__log.push(['notify', p]); return {} },
  resize: () => ({}),
  close: () => ({}),
}
frame.addEventListener('load', () => {
  const { port1, port2 } = new MessageChannel()
  window.__port = port1
  port1.onmessage = async ({ data: m }) => {
    if (!m.method || m.id === undefined) return
    try { port1.postMessage({ jsonrpc: '2.0', id: m.id, result: await answers[m.method](m.params) }) }
    catch (e) { port1.postMessage({ jsonrpc: '2.0', id: m.id, error: e && e.message !== undefined ? e : { code: -32000, message: String(e) } }) }
  }
  frame.contentWindow.postMessage({ witty: 7 }, '*', [port2])
})
frame.src = '/view/' + view + '/index.html'
`

/** The request handler of the made-up host. */
export function fixtures(module) {
  const albums = [{ id: 1, libraryId: 7, ownerId: 1, owner: 'Alex', name: 'Holiday', description: '', shared: false, count: 2, coverId: 101 }]
  const pics = new Map()
  return (req, res) => {
    const url = new URL(req.url, 'http://x')
    const send = (code, type, body, extra = {}) => { res.writeHead(code, { 'content-type': type, 'cache-control': 'no-store', ...extra }); res.end(body) }
    const json = (o, code = 200) => send(code, 'application/json', JSON.stringify(o))
    if (url.pathname === '/favicon.ico') return send(204, 'text/plain', '')
    if (url.pathname === '/') return send(200, 'text/html', HOST_PAGE)
    if (url.pathname === '/host.js') return send(200, 'text/javascript', HOST_JS)
    if (url.pathname.startsWith('/view/')) {
      const [, , name, ...rest] = url.pathname.split('/')
      const file = join(module, 'web/dist', name, rest.join('/') || 'index.html')
      if (!existsSync(file)) return send(404, 'text/plain', 'no')
      const origin = `http://${req.headers.host}`
      const images = name === 'map' ? JSON.parse(readFileSync(join(module, 'witty.json'), 'utf8')).views.map.images.join(' ') : ''
      // What a host gives a view: nothing, except its own files and this server's pictures.
      const csp = `default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' ${origin}/api/items/ ${images} data: blob:; media-src 'self' ${origin}/api/items/ blob:; base-uri 'none'; form-action 'none'`
      return send(200, TYPES[extname(file)] || 'application/octet-stream', readFileSync(file), { 'content-security-policy': csp, 'access-control-allow-origin': '*' })
    }
    // What the bridge's image asks first: has the item a clip? Photos have, as the details say (live).
    if (url.pathname === '/api/clip') {
      const p = PHOTOS.find((x) => x.id === Number(url.searchParams.get('item')))
      return p?.kind === 'photo' ? json({ path: `/api/items/${p.id}/motion?ticket=t` }) : json({ message: 'no clip' }, 404)
    }
    const motion = /^\/api\/items\/(\d+)\/motion$/.exec(url.pathname)
    if (motion) {
      return send(PHOTOS.some((p) => p.id === Number(motion[1]) && p.kind === 'photo') && url.searchParams.get('ticket') ? 200 : 404, 'video/mp4', CLIP)
    }
    const image = /^\/api\/items\/(\d+)\/image$/.exec(url.pathname)
    if (image) {
      const id = Number(image[1])
      const p = PHOTOS.find((x) => x.id === id) ?? { width: 4, height: 3 }
      const w = Math.min(Number(url.searchParams.get('w')) || 400, 96)
      const key = `${id}-${w}`
      if (!pics.has(key)) pics.set(key, png(w, Math.max(1, Math.round((w * p.height) / p.width)), [40 + (id % 5) * 40, 90, 200 - (id % 4) * 30], [20, 40, 80]))
      return send(200, 'image/png', pics.get(key))
    }
    const op = /^\/api\/(\w+)$/.exec(url.pathname)
    if (!op) return send(404, 'text/plain', 'no')
    let body = ''
    req.on('data', (c) => (body += c))
    req.on('end', () => {
      const { operation, path = {}, query = {}, body: b } = body ? JSON.parse(body) : {}
      const find = (id) => PHOTOS.find((p) => p.id === Number(id))
      const shown = () => {
        let l = PHOTOS
        if (query.favorites) l = l.filter((p) => p.favorite)
        if (query.search) l = l.filter((p) => p.title.toLowerCase().includes(String(query.search).toLowerCase()))
        if (query.bbox) {
          const [s, w, n, e] = String(query.bbox).split(',').map(Number)
          l = l.filter((p) => { const q = place(p, p.id - 101); return q && q.lat >= s && q.lat <= n && q.lon >= w && q.lon <= e })
        }
        return l
      }
      const ym = (p) => { const d = new Date(p.takenAt * 1000); return d.getUTCFullYear() * 100 + d.getUTCMonth() + 1 }
      switch (operation) {
        case 'getMe': return json({ id: 1, name: 'Alex', admin: true, canPost: true, canReact: true })
        case 'listLibraries': return json([{ id: 7, name: 'Pictures' }])
        case 'listMonths': {
          const m = new Map()
          for (const p of shown()) m.set(ym(p), (m.get(ym(p)) ?? 0) + 1)
          return json([...m].sort((a, c) => c[0] - a[0]).map(([y, count]) => ({ ym: y, count })))
        }
        case 'listPhotos': return json({ photos: shown().filter((p) => !query.ym || ym(p) === Number(query.ym)).sort((a, c) => c.takenAt - a.takenAt), nextCursor: '' })
        case 'listFolders': return json([{ folder: 'Trips', count: 8, coverId: 101 }, { folder: '', count: 4, coverId: 109 }])
        case 'getPhoto': {
          const p = find(path.id)
          return p ? json({ ...p, fileName: `test-${p.id}.jpg`, folder: 'Trips', sizeBytes: 3_400_000, make: 'Test', model: 'Camera', lens: '', exposure: '1/250', fNumber: 2.8, iso: 200, focalMm: 35, alt: 0, live: p.kind === 'photo', ...(place(p, p.id - 101) && { lat: place(p, p.id - 101).lat, lon: place(p, p.id - 101).lon }) }) : json({ message: 'no such picture' }, 404)
        }
        case 'setFavorite': { const p = find(path.id); p.favorite = !!b.on; return json({ favorite: p.favorite }) }
        case 'listAlbums': return json(albums)
        case 'listAlbumItems': return json({ ids: [101, 102] })
        case 'createAlbum': { const a = { id: albums.length + 1, libraryId: 7, ownerId: 1, owner: 'Alex', description: '', count: 0, coverId: 0, ...b }; albums.push(a); return json(a) }
        case 'addAlbumItems': return json({ added: b.ids.length })
        case 'getOriginal': { const bytes = Buffer.from('original of ' + path.id); return send(200, 'application/octet-stream', bytes) }
        case 'getScan': return json({ scanning: false })
        case 'getMap': return json({ tiles: '', attribution: '', outline: false })
        case 'setMapOutline': return json({})
        case 'listPlaces': {
          const l = shown().map((p) => ({ p, q: place(p, p.id - 101) })).filter((x) => x.q)
          const g = new Map()
          for (const { p, q } of l) {
            const k = `${Math.round(q.lat)}|${Math.round(q.lon)}`
            const c = g.get(k) ?? { lat: q.lat, lon: q.lon, count: 0, coverId: p.id, south: q.lat, west: q.lon, north: q.lat, east: q.lon, from: p.takenAt, to: p.takenAt }
            c.count++; c.south = Math.min(c.south, q.lat); c.north = Math.max(c.north, q.lat); c.west = Math.min(c.west, q.lon); c.east = Math.max(c.east, q.lon)
            g.set(k, c)
          }
          const bounds = l.length ? { south: Math.min(...l.map((x) => x.q.lat)), west: Math.min(...l.map((x) => x.q.lon)), north: Math.max(...l.map((x) => x.q.lat)), east: Math.max(...l.map((x) => x.q.lon)), count: l.length } : undefined
          return json({ clusters: [...g.values()], truncated: false, ...(bounds && { bounds }) })
        }
        default: return json({ message: `no route ${operation}` }, 404)
      }
    })
  }
}
