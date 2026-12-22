// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The arrow keys on the grid of pictures.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { move } from './gridnav.ts'

// Three rows: 3 tiles, 2 wide ones, then 3 again. Each 100 high, 4 apart.
const r = (left, top, w) => ({ left, top, right: left + w, bottom: top + 100 })
const grid = [r(0, 0, 100), r(104, 0, 100), r(208, 0, 100), r(0, 104, 150), r(154, 104, 150), r(0, 208, 100), r(104, 208, 100), r(208, 208, 100)]

test('left and right step through reading order and stop at the ends', () => {
  assert.equal(move(grid, 1, 'ArrowRight'), 2)
  assert.equal(move(grid, 2, 'ArrowRight'), 3, 'the end of a row goes on to the next row')
  assert.equal(move(grid, 3, 'ArrowLeft'), 2)
  assert.equal(move(grid, 0, 'ArrowLeft'), -1)
  assert.equal(move(grid, 7, 'ArrowRight'), -1)
})

test('up and down go to the tile of the next row nearest across', () => {
  assert.equal(move(grid, 0, 'ArrowDown'), 3)
  assert.equal(move(grid, 2, 'ArrowDown'), 4, 'right-most goes to the right-most below')
  assert.equal(move(grid, 4, 'ArrowDown'), 7)
  assert.equal(move(grid, 3, 'ArrowDown'), 5)
  assert.equal(move(grid, 7, 'ArrowUp'), 4)
  assert.equal(move(grid, 3, 'ArrowUp'), 0)
})

test('up from the first row and down from the last row go nowhere', () => {
  assert.equal(move(grid, 1, 'ArrowUp'), -1)
  assert.equal(move(grid, 6, 'ArrowDown'), -1)
})

test('home and end go to the first and last', () => {
  assert.equal(move(grid, 5, 'Home'), 0)
  assert.equal(move(grid, 0, 'Home'), -1)
  assert.equal(move(grid, 5, 'End'), 7)
  assert.equal(move(grid, 7, 'End'), -1)
})

test('a tile that is not in the list moves nowhere', () => {
  assert.equal(move(grid, -1, 'ArrowRight'), -1)
  assert.equal(move([], 0, 'ArrowDown'), -1)
})
