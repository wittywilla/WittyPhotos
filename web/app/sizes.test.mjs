// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Pictures are asked for at the width the screen can show, from a few steps.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { density, thumbWidth, tileWidth, viewerWidths } from './sizes.ts'

test('a thumbnail is asked for at the next step above what the screen shows', () => {
  assert.equal(thumbWidth(100, 1), 160)
  assert.equal(thumbWidth(161, 1), 240)
  assert.equal(thumbWidth(240, 1.5), 360)
  assert.equal(thumbWidth(240, 2), 480)
  assert.equal(thumbWidth(5000, 3), 960, 'never past the widest step')
  assert.equal(thumbWidth(0, 1), 160)
})

test('the density is kept between 1 and 3 and defaults to 1', () => {
  assert.equal(density(undefined), 1)
  assert.equal(density(NaN), 1)
  assert.equal(density(0.5), 1)
  assert.equal(density(2.625), 2.625)
  assert.equal(density(5), 3)
})

test('a grid tile asks for less than the old fixed 480 on an ordinary screen and as much on a dense one', () => {
  assert.equal(tileWidth(1.33, 190, 1), 360)
  assert.equal(tileWidth(1.33, 190, 2), 720)
  assert.equal(tileWidth(0.5, 190, 1), 160)
  assert.ok(tileWidth(3, 190, 1) <= 960)
})

test('the viewer asks for the screen, and for the most once zoomed in', () => {
  const phone = viewerWidths({ w: 390, h: 844 }, 3)
  assert.equal(phone.full, 2560)
  assert.ok(phone.preview < phone.full && phone.preview <= 1280)
  const desk = viewerWidths({ w: 1280, h: 800 }, 1)
  assert.equal(desk.full, 1280)
  assert.equal(viewerWidths({ w: 1920, h: 1080 }, 1).full, 1920)
  assert.equal(viewerWidths({ w: 1280, h: 800 }, 1, 2).full, 4096)
  assert.equal(viewerWidths({ w: 1280, h: 800 }, 1, 1.5).full, 1280, 'one and a half is still the screen')
  assert.equal(viewerWidths({ w: 3840, h: 2160 }, 2).full, 4096)
})
