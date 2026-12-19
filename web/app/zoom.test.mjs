// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Zooming the picture about a point.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { MAX_ZOOM, fingers, fromMiddle, keep, reach, toggleAt, zoomAt } from './zoom.ts'

const stage = { w: 1000, h: 600 }
const at = { zoom: 1, x: 0, y: 0 }
const close = (a, b) => assert.ok(Math.abs(a - b) < 1e-9, `${a} is not ${b}`)

test('zooming in about a point keeps the spot under it still', () => {
  const p = { x: 200, y: -100 }
  const v = zoomAt(at, 2, p, stage)
  assert.equal(v.zoom, 2)
  // The picture point under the pointer before (p / 1) is under it after: pan + zoom * local = p.
  close(v.x + v.zoom * p.x, p.x)
  close(v.y + v.zoom * p.y, p.y)
})

test('zooming about the middle only scales', () => {
  assert.deepEqual(zoomAt(at, 3, { x: 0, y: 0 }, stage), { zoom: 3, x: 0, y: 0 })
})

test('zoom is kept between 1 and 8', () => {
  assert.equal(zoomAt(at, 0.2, { x: 0, y: 0 }, stage).zoom, 1)
  assert.equal(zoomAt({ ...at, zoom: 7 }, 3, { x: 0, y: 0 }, stage).zoom, MAX_ZOOM)
})

test('zooming back to one centres the picture', () => {
  const v = zoomAt({ zoom: 2, x: 300, y: 50 }, 0.1, { x: 10, y: 10 }, stage)
  assert.deepEqual(v, { zoom: 1, x: 0, y: 0 })
})

test('the picture cannot be dragged out of sight', () => {
  const r = reach(2, stage)
  assert.deepEqual(r, { x: 500, y: 300 })
  assert.deepEqual(keep({ zoom: 2, x: 9999, y: -9999 }, stage), { zoom: 2, x: 500, y: -300 })
  assert.deepEqual(keep({ zoom: 1, x: 40, y: 40 }, stage), { zoom: 1, x: 0, y: 0 })
})

test('a point near the edge cannot push the picture past its reach', () => {
  const v = zoomAt(at, 2, { x: 500, y: 300 }, stage)
  assert.deepEqual(v, { zoom: 2, x: -500, y: -300 })
})

test('a double tap zooms in where it was and a second one zooms out', () => {
  const v = toggleAt(at, { x: 100, y: 0 }, stage)
  assert.equal(v.zoom, 2.5)
  assert.deepEqual(toggleAt(v, { x: 0, y: 0 }, stage), at)
})

test('two fingers give their gap and middle, and a point is read from the stage middle', () => {
  const f = fingers({ x: 0, y: 0 }, { x: 6, y: 8 })
  assert.equal(f.gap, 10)
  assert.deepEqual(f.mid, { x: 3, y: 4 })
  assert.deepEqual(fromMiddle({ x: 150, y: 80 }, { left: 100, top: 50, width: 100, height: 60 }), { x: 0, y: 0 })
})
