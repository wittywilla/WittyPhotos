// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// PHO-033: saving the original goes through the bridge's save, within its 64 MB.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { MOST_SAVED, TOO_LARGE, canSave, saveName, saveOriginal, typeOf } from './original.ts'

test('a file the bridge would refuse is not asked for', async () => {
  const asked = []
  const host = { original: async (id) => { asked.push(id); return new ArrayBuffer(4) }, save: async () => ({ saved: true }) }
  assert.equal(await saveOriginal({ id: 5, fileName: 'a.nef', sizeBytes: MOST_SAVED + 1 }, host), 'large')
  assert.deepEqual(asked, [], 'nothing was read')
  assert.ok(canSave(MOST_SAVED) && canSave(0) && canSave(NaN) && !canSave(MOST_SAVED + 1))
  assert.match(TOO_LARGE, /64 MB/)
})

test('the bytes go to save under a name and a type the bridge takes, and a no is a no', async () => {
  const saved = []
  const bytes = new Uint8Array([1, 2, 3]).buffer
  let answer = true
  const host = { original: async () => bytes, save: async (f) => { saved.push(f); return { saved: answer } } }
  assert.equal(await saveOriginal({ id: 7, fileName: 'IMG_0001.HEIC', sizeBytes: 3 }, host), 'saved')
  assert.deepEqual(saved, [{ name: 'IMG_0001.HEIC', type: 'image/heic', data: bytes }])
  answer = false
  assert.equal(await saveOriginal({ id: 7, fileName: 'x.dng', sizeBytes: 3 }, host), 'declined')
  assert.equal(saved[1].type, 'application/octet-stream', 'a RAW file is a file')
  const failing = { original: async () => { throw new Error('gone') }, save: async () => ({ saved: true }) }
  await assert.rejects(saveOriginal({ id: 1, fileName: 'a.jpg', sizeBytes: 1 }, failing), /gone/)
  const big = { original: async () => new ArrayBuffer(MOST_SAVED + 1), save: async () => { throw new Error('not reached') } }
  assert.equal(await saveOriginal({ id: 1, fileName: 'a.jpg', sizeBytes: 0 }, big), 'large', 'a size the page did not know')
})

test('names are made fit for the bridge', () => {
  assert.equal(saveName('IMG_1.jpg'), 'IMG_1.jpg')
  assert.equal(saveName('a/b\\c.jpg'), 'c.jpg')
  assert.equal(saveName('what?: "this" <is>.png'), 'what__ _this_ _is_.png')
  assert.equal(saveName('..'), 'picture')
  assert.equal(saveName(''), 'picture')
  const long = saveName('x'.repeat(300) + '.jpeg')
  assert.ok(long.length === 120 && long.endsWith('.jpeg'), long)
  assert.equal(typeOf('a.JPG'), 'image/jpeg')
  assert.equal(typeOf('noending'), 'application/octet-stream')
})
