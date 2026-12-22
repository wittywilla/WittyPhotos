// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Choosing pictures: a run, a day, and the words for it.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { flip, range, said } from './selection.ts'

const ids = [10, 11, 12, 13, 14, 15]

test('a run goes from the last one chosen to this one, either way round', () => {
  assert.deepEqual(range(ids, 11, 14), [11, 12, 13, 14])
  assert.deepEqual(range(ids, 14, 11), [11, 12, 13, 14])
  assert.deepEqual(range(ids, 12, 12), [12])
})

test('with no last one, or one that is not shown now, a run is just this one', () => {
  assert.deepEqual(range(ids, null, 13), [13])
  assert.deepEqual(range(ids, 99, 13), [13])
  assert.deepEqual(range(ids, 11, 99), [])
})

test('flipping a day adds what is missing, or takes all away when all were chosen', () => {
  assert.deepEqual([...flip(new Set([10]), [10, 11, 12])].sort(), [10, 11, 12])
  assert.deepEqual([...flip(new Set([10, 11, 12, 15]), [10, 11, 12])], [15])
  assert.deepEqual([...flip(new Set([1]), [])], [1], 'an empty day changes nothing')
})

test('flipping does not change the choice it was given', () => {
  const was = new Set([10])
  flip(was, [11])
  assert.deepEqual([...was], [10])
})

test('the count is said in words', () => {
  assert.equal(said(0), 'Nothing selected')
  assert.equal(said(1), '1 picture selected')
  assert.equal(said(1500), '1,500 pictures selected')
})
