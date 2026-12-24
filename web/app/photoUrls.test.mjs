// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// PHO-036: a picture's address. A view holds no token, so the address comes from the host (witty.image):
// asked once for each picture and width, kept until just before it runs out, asked for again after
// that or when the page says the picture failed, never wider than the host gives.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { GOOD_FOR, WIDEST, pictures } from './photoUrls.ts'

function fake() {
  const asked = []
  let n = 0
  const host = { image: async (item, o) => { asked.push([item, o]); return { url: `https://host/api/items/${item}/image?w=${o.width}&ticket=${++n}` } } }
  return { asked, host }
}

test('thumbnails at 320 and 480 and the full picture are asked for by item number', async () => {
  const { asked, host } = fake()
  const p = pictures(() => host)
  assert.match(await p.url('191', 480, 'thumbnail'), /items\/191\/image\?w=480/)
  await p.url('191', 320, 'thumbnail')
  await p.url('191', 4096)
  assert.deepEqual(asked, [['191', { kind: 'thumbnail', width: 480 }], ['191', { kind: 'thumbnail', width: 320 }], ['191', { kind: 'poster', width: 4096 }]])
})

test('the same picture at the same width is asked for once, even at the same moment', async () => {
  const { asked, host } = fake()
  const p = pictures(() => host)
  const [a, b] = await Promise.all([p.url('7', 480, 'thumbnail'), p.url('7', 480, 'thumbnail')])
  assert.equal(a, b)
  assert.equal(await p.url('7', 480, 'thumbnail'), a)
  assert.equal(asked.length, 1)
})

test('an address that nears its end is asked for again, and one that failed on request', async () => {
  const { asked, host } = fake()
  let t = 1000
  const p = pictures(() => host, () => t)
  const first = await p.url('7', 480, 'thumbnail')
  t += GOOD_FOR - 1
  assert.equal(await p.url('7', 480, 'thumbnail'), first)
  t += 2
  const second = await p.url('7', 480, 'thumbnail')
  assert.notEqual(second, first)
  assert.notEqual(await p.url('7', 480, 'thumbnail', true), second, 'the picture failed to load: a new address')
  assert.equal(asked.length, 3)
})

test('the width stays between 1 and what the host gives, and a failed ask is not kept', async () => {
  const { asked, host } = fake()
  const p = pictures(() => host)
  await p.url(1, 99999)
  await p.url(2, 0)
  await p.url(3, 100.6)
  assert.deepEqual(asked.map(([, o]) => o.width), [WIDEST, 1, 101])
  let fail = true
  const flaky = pictures(() => ({ image: async () => { if (fail) throw new Error('no'); return { url: 'https://host/x' } } }))
  await assert.rejects(flaky.url(5, 480))
  fail = false
  assert.equal(await flaky.url(5, 480), 'https://host/x')
})
