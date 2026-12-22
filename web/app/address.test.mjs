// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { START, paramsOf, placeOf, samePlace, scanWords } from './address.ts'

test('a place goes into the address and comes back', () => {
  for (const p of [START, { ...START, tab: 'favorites', search: 'sea' }, { ...START, tab: 'albums', album: 4 }, { ...START, tab: 'folders', folder: '' }, { ...START, tab: 'folders', folder: 'Trip/Day 1' }, { ...START, tab: 'people' }]) {
    const params = paramsOf('folder-1a', p)
    assert.equal(params.library, 'folder-1a')
    assert.ok(Object.values(params).every((v) => typeof v === 'string'), 'only text')
    assert.ok(samePlace(placeOf(params), p), JSON.stringify([p, params, placeOf(params)]))
  }
  assert.deepEqual(paramsOf('1', START), { library: '1' }, 'the start says nothing more')
})

test('what is no place is the start', () => {
  for (const p of [undefined, null, 'x', {}, { tab: 'map' }, { tab: 'none' }, { album: 'x' }, { album: '-1' }, { folder: 3 }]) assert.deepEqual(placeOf(p), START)
  assert.equal(placeOf({ tab: 'people', search: 'x' }).search, '', 'only the timeline and the favourites are searched')
})

test('a scan says how far it is', () => {
  assert.equal(scanWords({ done: 0, found: 0 }), 'Scanning…')
  assert.equal(scanWords({ done: 40, found: 38 }), 'Scanning… 40 looked at, 38 found')
  assert.equal(scanWords({ done: 40, found: 38, total: 200 }), 'Scanning… 40 of 200, 38 found')
  assert.equal(scanWords({ done: 40, found: 38, total: 30 }), 'Scanning… 40 of 40, 38 found', 'files came while it ran')
})
