// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

// Opens WittyPhotos' two views in a headless Chrome the way a host does, and uses them as a person
// would: the timeline loads, a picture opens in the viewer and closes again, the albums, folders and
// favorites tabs answer, and the map loads, with no request blocked by the views' content rules and
// no error on the page. It needs Node 22 or later, Chrome and a built module (npm run build), and
// nothing from npm:
//
//   node scripts/browser.mjs [screenshots-folder]
//
// WittyStudio can't host this module: its made-up library has non-numeric ids and one item, and the
// server's real ids are numbers. So this script is the host: a page that puts each view in a
// sandboxed frame under the content rules the SDK gives a view (no origin, scripts of its own files
// only, pictures of this server's /api/items/ only), answers the view bridge, and gives the module's
// routes from made-up pictures it draws itself. The Rust tests prove the routes themselves.
// Chrome gets a new profile that is thrown away, and makes no sound (--mute-audio).
import assert from 'node:assert/strict'
import { spawn } from 'node:child_process'
import { existsSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { dirname, join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createInterface } from 'node:readline'
import { createServer } from 'node:http'
import { readFileSync } from 'node:fs'
import { deflateSync } from 'node:zlib'
import { fixtures } from './browser-host.mjs'

const [shots] = process.argv.slice(2)
const module = resolve(dirname(fileURLToPath(import.meta.url)), '..')
const chrome = [
  process.env.CHROME,
  '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome',
  'C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe',
  '/usr/bin/google-chrome',
  '/usr/bin/chromium',
].find((f) => f && existsSync(f))
assert(chrome, 'Chrome is missing. Set CHROME to its program.')

const profile = mkdtempSync(join(tmpdir(), 'witty-studio-'))
const running = []
const start = (file, args) => {
  const p = spawn(file, args, { stdio: ['ignore', 'pipe', 'pipe'] })
  running.push(p)
  return p
}
/** The first line of a stream that matches. The rest is read too, so the program never waits. */
const line = (stream, re) =>
  new Promise((ok, no) => {
    const late = setTimeout(() => no(new Error(`nothing said ${re}`)), 180_000)
    createInterface({ input: stream }).on('line', (l) => {
      const m = re.exec(l)
      if (m) {
        clearTimeout(late)
        ok(m[1])
      }
    })
  })

let server
try {
  server = createServer(fixtures(module)).listen(0, '127.0.0.1')
  await new Promise((ok) => server.on('listening', ok))
  const page = `http://127.0.0.1:${server.address().port}/`
  const browser = start(chrome, ['--headless=new', '--mute-audio', '--no-first-run', '--remote-debugging-port=0', `--user-data-dir=${profile}`, '--window-size=1280,900', 'about:blank'])
  const ws = new WebSocket(await line(browser.stderr, /(ws:\S+)/))
  await new Promise((ok, no) => {
    ws.onopen = ok
    ws.onerror = no
  })

  let last = 0
  const waiting = new Map()
  const bad = []
  const frames = new Map()
  const send = (method, params = {}, sessionId) =>
    new Promise((ok, no) => {
      const id = ++last
      waiting.set(id, (m) => (m.error ? no(new Error(`${method}: ${m.error.message}`)) : ok(m.result)))
      ws.send(JSON.stringify({ id, method, params, sessionId }))
    })
  const ready = (s) =>
    Promise.all([
      send('Runtime.enable', {}, s),
      send('Log.enable', {}, s),
      send('Target.setAutoAttach', { autoAttach: true, waitForDebuggerOnStart: false, flatten: true }, s),
    ])
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data)
    if (m.id) {
      waiting.get(m.id)(m)
      return
    }
    const p = m.params
    if (m.method === 'Runtime.exceptionThrown') bad.push(p.exceptionDetails.exception?.description ?? p.exceptionDetails.text)
    if (m.method === 'Log.entryAdded' && p.entry.level === 'error') bad.push(`${p.entry.text} ${p.entry.url ?? ''}`)
    if (m.method === 'Runtime.executionContextCreated') frames.set(p.context.auxData.frameId, { session: m.sessionId, context: p.context.id })
    if (m.method === 'Target.attachedToTarget') ready(p.sessionId).catch(() => {}) // it may be gone already
  }
  const { targetInfos } = await send('Target.getTargets')
  const { sessionId } = await send('Target.attachToTarget', { targetId: targetInfos.find((t) => t.type === 'page').targetId, flatten: true })
  await ready(sessionId)

  const run = async (expression, at = { session: sessionId }) => {
    const r = await send('Runtime.evaluate', { expression, contextId: at.context, awaitPromise: true, returnByValue: true }, at.session)
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text)
    return r.result.value
  }
  const seen = async () => { let out = ''; for (const [id, at] of frames) out += `[${id === top ? 'page' : 'frame'}] ${(await run('document.body.innerText', at).catch(() => '?')).slice(0, 400)}\n`; return out }
  let top = ''
  const until = async (what, f, ms = 15_000) => {
    const end = Date.now() + ms
    for (;;) {
      const v = await f().catch(() => null)
      if (v) return v
      if (Date.now() > end) throw new Error(`it never came: ${what}\n${bad.join('\n')}\n${await seen().catch(() => '')}`)
      await new Promise((r) => setTimeout(r, 100))
    }
  }
  const shot = async (name) => {
    if (!shots) return
    const { data } = await send('Page.captureScreenshot', {}, sessionId)
    writeFileSync(join(shots, `${name}.png`), Buffer.from(data, 'base64'))
  }

  if (shots) mkdirSync(shots, { recursive: true })
  const frameOf = async () => {
    for (const [id, at] of frames) if (id !== top && (await run('location.protocol', at).catch(() => '')) === 'http:' && (await run('!!document.getElementById("root")', at).catch(() => false))) return at
    return null
  }
  const open = async (view) => {
    await send('Page.navigate', { url: `${page}?view=${view}` }, sessionId)
    top = (await send('Page.getFrameTree', {}, sessionId)).frameTree.frame.id
    return until(`the ${view} view is there`, async () => {
      const at = await frameOf()
      return at && (await run('document.getElementById("root").children.length > 0', at)) ? at : null
    })
  }
  const loaded = (at, sel) => run(`[...document.querySelectorAll(${JSON.stringify(sel)})].some((i) => i.complete && i.naturalWidth > 0)`, at)
  const hostLog = () => run('JSON.stringify(window.__log)')

  // The timeline.
  let view = await open('timeline')
  await until('the timeline shows its pictures', async () => (await run("document.querySelectorAll('.wp-tile').length", view)) >= 5)
  assert.equal(await run('origin', view), 'null', 'a view has no origin')
  assert.equal(await run("fetch('/api/getMe', { method: 'POST' }).then(() => 'let in', () => 'refused')", view), 'refused', 'a view reaches nothing itself')
  bad.length = 0 // refused on purpose
  assert.equal(await run("document.querySelectorAll('style, script:not([src])').length", view), 0, 'no inline script or style is in the page')
  await until('its pictures load', () => loaded(view, '.wp-tile img'))
  assert.match(await run('document.body.innerText', view), /Timeline[\s\S]*Albums[\s\S]*Favorites[\s\S]*Folders[\s\S]*Map/, 'the tabs are there')
  assert.match(await run('document.body.innerText', view), /June 2025/, 'a month is named')
  await shot('timeline')

  // A picture opens in the viewer, shows, can be a favourite, shows its details, and closes again.
  await run("document.querySelector('.wp-tile').click()", view)
  await until('the viewer opens', () => run("!!document.querySelector('.wp-viewer')", view))
  await until('the picture shows', () => loaded(view, '.wp-viewer img'))
  await run("document.querySelector('.wp-viewer').dispatchEvent(new KeyboardEvent('keydown', { key: 'i', bubbles: true }))", view)
  await until('the details show', async () => /Test picture/.test(await run("document.querySelector('.wp-info')?.innerText ?? ''", view)) || /Camera/.test(await run("document.querySelector('.wp-info')?.innerText ?? ''", view)))
  await shot('viewer')
  const title = () => run("document.querySelector('.wp-v-title b')?.textContent", view)
  const first = await title()
  await run("document.querySelector('.wp-viewer').dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }))", view)
  await until('the next picture shows', async () => ((await title()) ?? first) !== first)
  // From the viewer a picture is added to an album, and "Open in the app" hands it to the app (to share it
  // or show it on another device).
  await run("document.querySelector('[aria-label=\"Add to album\"]').click()", view)
  await until('the albums list', () => run("!![...document.querySelectorAll('.wp-pick button')].find((b) => /Holiday/.test(b.textContent))", view))
  await run("[...document.querySelectorAll('.wp-pick button')].find((b) => /Holiday/.test(b.textContent)).click()", view)
  await until('the album is asked to take it', async () => /addAlbumItems",\{"id":1\},\{"ids":\[\d+\]\}/.test(await hostLog()))
  await until('the dialog closes', () => run("!document.querySelector('.wp-dialog')", view))
  await run("document.querySelector('[aria-label^=\"Open in the app\"]').click()", view)
  await until('the app is asked to open it', async () => /"navigate",\{"page":"detail","params":\{"item":"\d+"\}\}/.test(await hostLog()))
  // Save original asks the module's route for the file and hands the bytes to the bridge's save; Show on
  // another device asks the bridge's cast.
  await until('Save original is offered', () => run("!!document.querySelector('[aria-label=\"Save original\"]:not([disabled])')", view))
  await run("document.querySelector('[aria-label=\"Save original\"]').click()", view)
  await until('the original is handed to save, under its name and type', async () => /"save",\{"name":"test-\d+\.jpg","type":"image\/jpeg","bytes":1\d\}/.test(await hostLog()))
  await run("document.querySelector('[aria-label=\"Show on another device\"]').click()", view)
  await until('the app is asked for a device to show it on', async () => /"cast",\{"item":"\d+"\}/.test(await hostLog()))
  // A live photo shows its Live button when the bridge gives the clip's address. Holding the button plays
  // the clip on the picture: a <video> that is muted, loops and has that address; letting go stops it.
  await until('the Live button shows', () => run("!!document.querySelector('.wp-live')", view))
  const clipOf = () => run("(() => { const v = document.querySelector('.wp-viewer video'); return v ? { muted: v.muted, loop: v.loop, src: v.currentSrc || v.src } : null })()", view)
  assert.equal(await clipOf(), null, 'nothing plays before it is held')
  const button = JSON.parse(await run("(() => { const r = document.querySelector('.wp-live').getBoundingClientRect(); return JSON.stringify({ x: r.x + r.width / 2, y: r.y + r.height / 2 }) })()", view))
  const frame = JSON.parse(await run("(() => { const r = document.getElementById('v').getBoundingClientRect(); return JSON.stringify({ x: r.x, y: r.y }) })()"))
  const mouse = (type) => send('Input.dispatchMouseEvent', { type, x: frame.x + button.x, y: frame.y + button.y, button: 'left', buttons: type === 'mouseReleased' ? 0 : 1, clickCount: 1 }, sessionId)
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: frame.x + button.x, y: frame.y + button.y }, sessionId)
  await mouse('mousePressed')
  const playing = await until('holding the Live button plays the clip', clipOf, 5000)
  assert.equal(playing.muted, true, 'the clip is muted')
  assert.equal(playing.loop, true, 'and loops')
  assert.match(playing.src, /\/api\/items\/\d+\/motion\?ticket=/, 'from the address the bridge gave')
  await until('the clip is a video the browser accepted', () => run("document.querySelector('.wp-viewer video').error === null", view))
  await mouse('mouseReleased')
  await until('letting go stops it', async () => (await clipOf()) === null)
  assert.ok(!/"play"/.test(await hostLog()), 'the app is not asked to play a live photo')
  // The slideshow steps on by itself, after the seconds chosen, and stops when told to.
  const pick = (v) => run(`(() => { const s = document.querySelector('select[aria-label=Slideshow]'); Object.getOwnPropertyDescriptor(HTMLSelectElement.prototype, 'value').set.call(s, '${v}'); s.dispatchEvent(new Event('change', { bubbles: true })) })()`, view)
  const shown = await title()
  await pick(2)
  await until('the slideshow steps on', async () => (await title()) !== shown, 6000)
  const second = await title()
  await until('the slideshow goes on past the first step', async () => (await title()) !== second, 6000)
  await pick(0)
  const stopped = await title()
  await new Promise((r) => setTimeout(r, 2600))
  assert.equal(await title(), stopped, 'a stopped slideshow stays put')
  // Zoom: the wheel zooms about the pointer, and Escape zooms out before it closes anything.
  const scale = () => run("(() => { const m = /scale\\(([\\d.]+)\\)/.exec(document.querySelector('.wp-img-wrap')?.style.transform ?? ''); return m ? Number(m[1]) : 0 })()", view)
  await run("document.querySelector('.wp-viewer').dispatchEvent(new KeyboardEvent('keydown', { key: 'i', bubbles: true }))", view) // the details were open: close them
  await run("document.querySelector('.wp-stage').dispatchEvent(new WheelEvent('wheel', { deltaY: -100, clientX: 900, clientY: 300, bubbles: true }))", view)
  await until('the wheel zooms in', async () => (await scale()) > 1)
  await run("document.querySelector('.wp-viewer').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))", view)
  await until('Escape zooms out first', async () => (await scale()) === 1)
  assert.equal(await run("!!document.querySelector('.wp-viewer')", view), true, 'the viewer stays open while it zoomed out')
  assert.match(await run("document.querySelector('.wp-viewer [role=status]').textContent", view), /Picture \d+ of \d+/, 'the position is said to a screen reader')
  await run("document.querySelector('.wp-v-bar button').click()", view)
  await until('the viewer closes', () => run("!document.querySelector('.wp-viewer')", view))
  // The grid: arrows move between tiles, pictures are asked for at a step width, Select takes a run with
  // Shift and a day at once, and Escape stops it. The tabs move with the arrows.
  const key = (k, sel = 'document.activeElement') => run(`${sel}.dispatchEvent(new KeyboardEvent('keydown', { key: ${JSON.stringify(k)}, bubbles: true }))`, view)
  const active = () => run('document.activeElement?.dataset?.id ?? null', view)
  await new Promise((r) => setTimeout(r, 400)) // the grid takes back the focus a moment after the viewer closed
  await run("document.getElementById('gm-202506').scrollIntoView()", view)
  await run("document.querySelector('.wp-tile').focus()", view)
  const firstTile = await active()
  console.log('tiles', await run("[...document.querySelectorAll('.wp-tile')].map((t) => t.dataset.id).join()", view), 'first', firstTile)
  await key('ArrowRight')
  const secondTile = await active()
  assert.notEqual(secondTile, firstTile, 'Right goes to the next tile')
  console.log('after right', secondTile)
  await key('ArrowLeft')
  assert.equal(await active(), firstTile, 'Left comes back')
  await key('End')
  assert.notEqual(await active(), firstTile, 'End goes to the last tile loaded')
  assert.ok((await run("[...document.querySelectorAll('.wp-tile img')].every((i) => /[?&]w=(160|240|360|480|720|960)(&|$)/.test(i.src))", view)), 'tiles are asked for at a step width')
  await run("[...document.querySelectorAll('.wp-actions-bar button')].find((b) => b.textContent === 'Select').click()", view)
  await run("document.querySelectorAll('.wp-tile')[0].click()", view)
  await run("document.querySelectorAll('.wp-tile')[2].dispatchEvent(new MouseEvent('click', { bubbles: true, shiftKey: true }))", view)
  await new Promise((r) => setTimeout(r, 300))
  console.log('tiles', await run("[...document.querySelectorAll('.wp-tile')].map((t) => t.dataset.id + (t.getAttribute('aria-pressed') === 'true' ? '*' : '')).join()", view))
  await until('a run is chosen with Shift', async () => /^3 selected/.test(await run("document.querySelector('.wp-selbar b')?.textContent ?? ''", view)))
  assert.match(await run("document.querySelector('.wp-selbar [role=status]').textContent", view), /3 pictures selected/)
  await run("document.querySelector('.wp-day-pick').click()", view)
  await until('a day is flipped as one', async () => /selected/.test(await run("document.querySelector('.wp-selbar b')?.textContent ?? ''", view)))
  await key('Escape', "document.querySelector('.wp-lib')")
  await until('Escape stops choosing', () => run("!document.querySelector('.wp-selbar')", view))
  await run("document.querySelector('.wp-tabs [aria-selected=true]').focus()", view)
  await key('ArrowRight')
  assert.equal(await run('document.activeElement.textContent', view), 'Albums', 'the arrow moves to the next tab')
  assert.equal(await run("document.querySelector('.wp-tabs [aria-selected=true]').tabIndex", view), 0, 'only the chosen tab is in the tab order')
  // A clip goes to the app's player, and the map tab goes to the map page.
  await run("document.getElementById('gm-202412').scrollIntoView()", view)
  await until('the oldest month loads', () => run("[...document.querySelectorAll('.wp-tile')].some((t) => /Video/.test(t.getAttribute('aria-label')))", view))
  await run("[...document.querySelectorAll('.wp-tile')].find((t) => /Video/.test(t.getAttribute('aria-label'))).click()", view)
  await until('the clip opens', () => run("!!document.querySelector('.wp-playbtn')", view))
  await run("document.querySelector('.wp-playbtn').click()", view)
  await until('the app is asked to play it', async () => /"play"/.test(await hostLog()))
  await run("document.querySelector('.wp-viewer').dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }))", view)
  for (const [tab, re] of [['Albums', /Holiday/], ['Folders', /Trips/], ['Favorites', /Jun 10, 2025/], ['People & places', /planned/i]]) {
    await run(`[...document.querySelectorAll('.wp-tabs button')].find((b) => b.textContent === ${JSON.stringify(tab)}).click()`, view)
    await until(`${tab} answers`, async () => re.test(await run('document.body.innerText', view)))
  }
  await shot('albums')
  await run("[...document.querySelectorAll('.wp-tabs button')].find((b) => b.textContent === 'Map').click()", view)
  await until('the Map tab asks the app', async () => /"navigate",\{"view":"map","params":\{"library":"7"\}\}/.test(await hostLog()))

  // The map.
  view = await open('map')
  await until('the map is drawn', async () => (await run("document.querySelectorAll('.wp-map svg path, .wp-map svg polygon, .wp-map svg').length", view)) > 0)
  await until('its places show', async () => (await run("document.querySelectorAll('.wp-pin, [class*=\"wp-pin\"]').length", view)) > 0)
  await until('a place has its picture', () => loaded(view, '.wp-pin img, .wp-map img'))
  await shot('map')
  // A script-made click isn't a person's, so the frame refuses the focus the page moves to the viewer
  // and back; that is the only thing left out.
  const ignored = (m) => /focus-without-user-activation/.test(m)
  assert.deepEqual(bad.filter((m) => !ignored(m)), [], 'the views load without an error or a blocked request')
  console.log('WittyPhotos pages work')
} finally {
  server?.close()
  for (const p of running) p.kill('SIGINT')
  await Promise.all(running.map((p) => p.exitCode ?? p.signalCode ?? new Promise((r) => p.on('exit', r))))
  rmSync(profile, { recursive: true, force: true, maxRetries: 5 })
}
