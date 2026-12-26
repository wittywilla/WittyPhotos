// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// WittyPhotos' pages, checked without a browser (scripts/browser.mjs drives one):
//  - witty.json's views are the ones the build makes, in the folders it names, and each folder holds a
//    page that runs under a view's strict content rules: one module script, one stylesheet, no inline
//    script or style, and nothing loaded from outside;
//  - every route the pages call is one api.json documents;
//  - screens.json takes those views by name, with something for the apps that can't draw them, and
//    names only sources and settings that exist. `witty screens check` checks it against the schema when
//    WITTY_SCREENS names a witty program that has it.
import { execFileSync } from 'node:child_process'
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { buildViews, views } from './build.mjs'

const root = resolve(fileURLToPath(new URL('..', import.meta.url)))
const json = (f) => JSON.parse(readFileSync(join(root, f), 'utf8'))
const manifest = json('witty.json')
const screens = json('screens.json')
const api = json('api.json')

test('witty.json declares the views the build makes, and the pages hold nothing a view may not load', async () => {
  assert.deepEqual(Object.keys(manifest.views).sort(), Object.keys(views).sort())
  const out = mkdtempSync(join(tmpdir(), 'wittyphotos-'))
  try {
    await buildViews(out)
    for (const [name, v] of Object.entries(manifest.views)) {
      assert.equal(v.root, `web/dist/${name}`, `${name}'s root is where the build writes it`)
      assert.equal(v.title, views[name].title)
      assert.deepEqual(readdirSync(join(out, name)).sort(), ['app.css', 'app.js', 'index.html'])
      const html = readFileSync(join(out, name, 'index.html'), 'utf8')
      assert.deepEqual([...html.matchAll(/<script\b[^>]*>/g)].map((m) => m[0]), ['<script type="module" src="./app.js">'], `${name}: one module script`)
      assert.ok(!/<script[^>]*>\s*[^<\s]/.test(html), `${name}: no inline script`)
      assert.ok(!/<style|\sstyle=|\son\w+=/i.test(html), `${name}: no inline style or handler`)
      assert.ok(!/(?:src|href)=["']?(?:https?:)?\/\//.test(html), `${name}: nothing from outside`)
      assert.ok(!/url\(\s*["']?(?:https?:)?\/\//.test(readFileSync(join(out, name, 'app.css'), 'utf8')), `${name}: the stylesheet loads nothing from outside`)
    }
    // The outline of the world is in the map's script, because the page may not fetch it.
    assert.ok(readFileSync(join(out, 'map/app.js'), 'utf8').includes('M334.5,888.4'), 'the map carries its own land outline')
    assert.ok(readFileSync(join(out, 'timeline/app.js'), 'utf8').length < readFileSync(join(out, 'map/app.js'), 'utf8').length)
  } finally {
    rmSync(out, { recursive: true, force: true })
  }
})

test('the map view may load pictures from the server an administrator names, and only it may', () => {
  assert.deepEqual(manifest.views.map.imageSettings, ['mapServer'])
  for (const v of Object.values(manifest.views)) assert.equal(v.images, undefined, 'no host is built in')
  assert.equal(manifest.views.timeline.imageSettings, undefined, 'the timeline loads no pictures from outside')
  const server = json('settings.json').properties.mapServer
  assert.deepEqual([server.type, server.format, server.default], ['string', 'uri', ''])
})

test('every route the pages call is one api.json documents, with the parameters the page sends', () => {
  const documented = new Map()
  for (const [path, item] of Object.entries(api.paths)) for (const op of Object.values(item)) documented.set(op.operationId, { path, op })
  const src = readFileSync(join(root, 'web/app/api.ts'), 'utf8')
  const used = [...src.matchAll(/call(?:<[^>(]*>)?\('(\w+)'/g)].map((m) => m[1])
  assert.ok(used.length >= 15, `found ${used.length} calls`)
  for (const id of used) assert.ok(documented.has(id), `api.ts calls ${id}, which api.json doesn't have`)
  // The filters of the timeline are the ones listMonths and listPhotos take.
  const params = (id) => (documented.get(id).op.parameters ?? []).map((p) => p.name)
  for (const p of ['library', 'favorites', 'album', 'folder', 'search']) assert.ok(params('listMonths').includes(p) && params('listPhotos').includes(p), p)
  for (const p of ['ym', 'bbox', 'limit', 'cursor']) assert.ok(params('listPhotos').includes(p), p)
  for (const p of ['zoom', 'bbox', 'fit']) assert.ok(params('listPlaces').includes(p), p)
  // And every page file that names an operation uses one that is there.
  for (const f of readdirSync(join(root, 'web/app')).filter((n) => /\.tsx?$/.test(n))) {
    for (const m of readFileSync(join(root, 'web/app', f), 'utf8').matchAll(/\bcall\(\s*'(\w+)'/g)) assert.ok(documented.has(m[1]), `${f} calls ${m[1]}`)
  }
})

test('screens.json takes the views by name, with something in their place, and names what exists', () => {
  assert.equal(screens.module, manifest.id)
  assert.equal(screens.views, undefined, 'a module\'s views are in witty.json')
  const natives = []
  const walk = (list, page) => {
    for (const s of list ?? []) {
      if (s.component === 'NativeView') natives.push({ page, s })
      walk(s.children, page)
    }
  }
  for (const p of screens.pages) walk(p.sections, p.id)
  const names = natives.map((n) => n.s.props.view).sort()
  assert.deepEqual(names, ['wittyphotos.map', 'wittyphotos.timeline'])
  for (const { page, s } of natives) {
    assert.ok(manifest.views[s.props.view.split('.')[1]], `${page}: ${s.props.view} is a view of witty.json`)
    assert.ok(s.children?.length, `${page}: apps without web views need something to show`)
    assert.ok(s.children.some((c) => c.component === 'Grid' && c.source?.type === 'recentlyAdded'), `${page}: a plain grid of the library's pictures`)
  }
  // The library page is the takeover of photo libraries.
  const lib = screens.pages.find((p) => p.id === 'wittyphotos-library')
  assert.deepEqual([lib.kind, lib.match], ['library', { libraryKind: 'photos' }])
  assert.equal(lib.sections[0].props.view, 'wittyphotos.timeline')
  assert.equal(lib.sections[0].props.library, '$library')
  // Sources: the module's own are the ones the process answers, and the rest are the app's.
  const own = screens.sources.map((s) => s.type).sort()
  assert.deepEqual(own, ['wittyphotos.album', 'wittyphotos.albumForm', 'wittyphotos.albumTools', 'wittyphotos.albums', 'wittyphotos.favorites', 'wittyphotos.places'])
  const rust = readFileSync(join(root, 'crates/wittyphotos/src/sources.rs'), 'utf8')
  for (const t of own) assert.ok(rust.includes(`"${t}"`), `${t} is answered by the process`)
  const used = new Set()
  const sources = (list) => { for (const s of list ?? []) { if (s.source) used.add(s.source.type); sources(s.children) } }
  for (const p of screens.pages) sources(p.sections)
  for (const t of used) assert.ok(own.includes(t) || ['recentlyAdded', 'libraryScan'].includes(t), `${t} isn't one the module or the app answers`)
  // Commands: every one a page runs is declared, and answered by the process.
  const ops = screens.commands.map((c) => c.op).sort()
  for (const op of ops) assert.ok(op.startsWith('wittyphotos:') && rust.includes(`"${op.slice('wittyphotos:'.length)}"`), `${op} is answered by the process`)
  const pressed = (list) => { for (const s of list ?? []) { if (s.props?.op) assert.ok(ops.includes(s.props.op), `${s.props.op} is declared`); pressed(s.children) } }
  for (const p of screens.pages) pressed(p.sections)
  // The Photos entry in the navigation, shown when a photo library exists and under More on phones, and
  // the preset of the page editor.
  assert.deepEqual(screens.navigation.map((n) => [n.page, n.when, n.placement]), [
    ['wittyphotos', { hasLibrary: 'photos' }, { phone: 'more' }],
  ])
  // What sets the libraries up is in Settings, for administrators.
  assert.deepEqual(manifest.extends.menus.map((e) => [e.menu, e.admin, e.run.page]), [['admin', true, 'wittyphotos-admin']])
  assert.deepEqual(screens.presets.map((p) => p.id), ['wittyphotos-recent'])
  assert.deepEqual(screens.pages.map((p) => p.id).sort(), ['wittyphotos', 'wittyphotos-admin', 'wittyphotos-album', 'wittyphotos-album-edit', 'wittyphotos-album-new', 'wittyphotos-albums', 'wittyphotos-library', 'wittyphotos-map'])
  // The admin page: something for everyone (its text and a way to Photos), the server's own scan rows for
  // each photo library, and every button a stop for a remote. Only the icons of the catalogue.
  const admin = screens.pages.find((p) => p.id === 'wittyphotos-admin')
  assert.equal(admin.kind, 'custom')
  assert.ok(admin.sections.some((x) => x.component === 'Text' && !x.when), 'text for everyone, with no library and for non-administrators')
  const scan = admin.sections.find((x) => x.id === 'scan')
  assert.deepEqual([scan.source, scan.repeat], [{ item: '$each', type: 'libraryScan' }, { over: 'libraries', kinds: ['photos'] }])
  assert.ok(scan.props.empty === 'message' && /administrators/.test(scan.props.emptyText), 'non-administrators are told, not shown nothing')
  assert.ok(admin.sections.some((x) => x.component === 'Button' && !x.when && x.props.to === '/page/wittyphotos'), 'a button that is always there')
  // The names in the SDK's schemas/sdui/9/catalogue/icons.json (at the pinned revision).
  const icons = ["album", "artist", "audiobook", "book", "calendar", "chart", "check", "clock", "close", "collection", "comic", "devices", "disc", "download", "expand", "filter", "fire", "folder", "game", "globe", "grid", "guide", "heart", "history", "home", "info", "kids", "library", "list", "live", "mic", "more", "movie", "music", "photo", "play", "plug", "plus", "podcast", "radio", "record", "search", "settings", "share", "show", "shuffle", "sort", "sparkles", "star", "tv", "user", "users", "video", "warning"]
  const named = new Set()
  const walkIcons = (list) => { for (const x of list ?? []) { if (x.props?.icon) named.add(x.props.icon); walkIcons(x.children) } }
  for (const p of screens.pages) { if (p.icon) named.add(p.icon); walkIcons(p.sections) }
  for (const n of screens.navigation) named.add(n.icon)
  for (const s of screens.sources) named.add(s.icon)
  for (const n of named) assert.ok(icons.includes(n), `${n} is an icon of the catalogue`)
  // Settings come from settings.json now, not the screens file.
  assert.equal(screens.settings, undefined)
  const settings = json('settings.json')
  assert.equal(settings.properties.mapOutline['x-witty-scope'], 'person')
  for (const k of ['mapOnline', 'mapServer', 'mapSquares', 'mapAttribution']) {
    assert.equal(settings.properties[k]['x-witty-scope'], undefined, `${k} is the server's`)
    assert.equal(settings.properties[k]['x-witty-group'], 'Online map', `${k} is drawn in the online map's group`)
  }
  // The old files are gone.
  for (const f of ['module.json', 'integration.json', 'sdui.json', 'kit']) assert.ok(!existsSync(join(root, f)), `${f} is still here`)
})

test('screens.json passes `witty screens check --strict`', { skip: !process.env.WITTY_SCREENS && 'set WITTY_SCREENS to a witty program that has `screens`' }, () => {
  const out = execFileSync(process.env.WITTY_SCREENS, ['screens', 'check', '--strict', '-C', root, 'screens.json'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] })
  assert.ok(out.length >= 0)
})
