// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { toward } from './tv.ts'

const box = (left, top, width = 100, height = 40) => ({ left, top, right: left + width, bottom: top + height })
// Two rows of three, and one wide control under them.
const all = [box(0, 0), box(120, 0), box(240, 0), box(0, 60), box(120, 60), box(240, 60), box(0, 120, 340)]
const go = (from, key) => { const rest = all.filter((_, i) => i !== from); return all.indexOf(rest[toward(all[from], rest, key)]) }

test('the arrows keep to the row and go to the next one', () => {
  assert.equal(go(0, 'ArrowRight'), 1)
  assert.equal(go(2, 'ArrowLeft'), 1)
  assert.equal(go(1, 'ArrowDown'), 4)
  assert.equal(go(4, 'ArrowDown'), 6)
  assert.equal(go(6, 'ArrowUp'), 4)
  assert.equal(go(0, 'ArrowLeft'), -1)
  assert.equal(go(1, 'ArrowUp'), -1)
})

test('what lies inside a large control is reached from it', () => {
  const map = box(0, 0, 400, 300)
  assert.equal(toward(map, [box(500, 140), box(260, 140, 50, 50)], 'ArrowRight'), 1)
})

test('a control around this one, or one that only touches its row, comes last', () => {
  const map = box(0, 0, 400, 300)
  assert.equal(toward(box(300, 10, 40, 40), [map, box(300, 56, 40, 40)], 'ArrowDown'), 1)
  const picture = box(0, 0, 800, 500)
  assert.equal(toward(box(10, 500), [picture, box(400, 500)], 'ArrowRight'), 1)
})
