// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The viewer's picture addresses, signed in by cookie (the web app on the server's own address,
// where mediaUrl adds nothing) and by token (an app, where it adds ?token=). WittyPhotos#27: the
// full picture was asked for at /image&v=..., which the server answers with 404.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { rmSync } from 'node:fs'
import { join, resolve } from 'node:path'
import { fileURLToPath, pathToFileURL } from 'node:url'
import { build } from 'esbuild'

const here = resolve(fileURLToPath(new URL('.', import.meta.url)))

// The app's mediaUrl and mediaUrlQ (web/src/api.ts), with the token switchable.
const api = `
export let token = ''
export const setTok = (t) => { token = t }
export function mediaUrl(path) { return token ? path + (path.includes('?') ? '&' : '?') + 'token=' + token : path }
export const mediaUrlQ = (path, q) => { const u = mediaUrl(path); return u + (u.includes('?') ? '&' : '?') + q }
`

async function load() {
  const out = join(here, `.photoUrls.${process.pid}.tmp.mjs`)
  const entry = `export * from ${JSON.stringify(join(here, 'photoUrls.ts'))}; export { setTok } from '@wms/app/api'`
  await build({
    stdin: { contents: entry, resolveDir: here, loader: 'js' }, outfile: out, bundle: true, format: 'esm', platform: 'node', logLevel: 'warning',
    plugins: [{ name: 'app', setup(b) {
      b.onResolve({ filter: /^@wms\/app\/api$/ }, () => ({ path: 'api', namespace: 'app' }))
      b.onLoad({ filter: /.*/, namespace: 'app' }, () => ({ contents: api, loader: 'js' }))
    } }],
  })
  try { return await import(pathToFileURL(out).href) } finally { rmSync(out, { force: true }) }
}

test('the full picture has a real query string when signed in by cookie', async () => {
  const m = await load()
  m.setTok('')
  assert.equal(m.fullPhoto(191, 1795918800), '/api/items/191/image?v=1795918800')
  assert.equal(m.fullPhoto(191), '/api/items/191/image')
})

test('and when signed in by token', async () => {
  const m = await load()
  m.setTok('abc')
  assert.equal(m.fullPhoto(191, 5), '/api/items/191/image?token=abc&v=5')
})
