// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// PHO-029: the slideshow's choices, its default and its order; PHO-030: when a live photo moves.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { DEFAULT_SLIDE, SLIDE_SECONDS, loadedRun, nextAcross, slideDelay, toggleSlide } from './slideshow.ts'
import { hold, isLive, motionAddress, planFor } from './motion.ts'

test('the choices are 2, 3, 5, 8 and 15 seconds and it starts at 5', () => {
  assert.deepEqual(SLIDE_SECONDS, [2, 3, 5, 8, 15])
  assert.equal(DEFAULT_SLIDE, 5)
  assert.equal(toggleSlide(0), 5)
  assert.equal(toggleSlide(15), 0, 'started shows stop')
  assert.deepEqual(SLIDE_SECONDS.map(slideDelay), [2000, 3000, 5000, 8000, 15000])
  assert.equal(slideDelay(7), 5000, 'anything else is the default')
})

test('the next picture follows through the months, comes round and skips clips', () => {
  const p = (id, kind = 'photo') => ({ id, kind })
  const all = [[p(1), p(2, 'video')], [p(3), p(4, 'video')]]
  assert.deepEqual(nextAcross(all, 1), { id: 3 })
  assert.deepEqual(nextAcross(all, 3), { id: 1 }, 'back to the first')
  assert.deepEqual(nextAcross(all, 2), { id: 3 }, 'from a clip')
  assert.equal(nextAcross([[p(1)]], 1), null, 'one picture has nothing to step to')
  assert.equal(nextAcross([[p(1, 'video')], [p(2, 'video')]], 1), null)
  assert.equal(nextAcross(all, 99), null)
})

test('a month not loaded yet is asked for, never stepped over', () => {
  const p = (id) => ({ id, kind: 'photo' })
  assert.deepEqual(nextAcross([[p(1)], undefined, [p(3)]], 1), { load: 1 })
  assert.deepEqual(nextAcross([undefined, [p(2)]], 2), { load: 0 }, 'the start, before coming round')
  assert.deepEqual(nextAcross([[p(1), p(2)], undefined], 1), { id: 2 })
  assert.deepEqual(loadedRun([[p(1)], undefined, [p(3)], [p(4)], undefined], 4), [2, 3])
  assert.equal(loadedRun([undefined], 4), null)
})

test('only a photo with a clip beside it is live, and it plays inline only with an address', () => {
  assert.ok(isLive({ kind: 'photo', live: true }))
  assert.ok(!isLive({ kind: 'photo' }) && !isLive({ kind: 'video', live: true }) && !isLive(null))
  assert.equal(planFor({ kind: 'photo' }, 'https://h/x'), 'none')
  assert.equal(planFor({ kind: 'photo', live: true }, null), 'none', 'no clip, no Live button')
  assert.equal(planFor({ kind: 'photo', live: true }, 'https://h/x'), 'inline')
})

test('the clip address is asked of the bridge, and an item with no clip gives none', async () => {
  const asked = []
  assert.equal(await motionAddress('7', async (item, o) => { asked.push([item, o]); return { url: 'https://h/api/items/7/motion?ticket=t' } }), 'https://h/api/items/7/motion?ticket=t')
  assert.deepEqual(asked, [['7', { kind: 'motion' }]])
  assert.equal(await motionAddress('7', async () => { throw Object.assign(new Error('none'), { problem: { code: 'WM4008', status: 404 } }) }), null)
  await assert.rejects(motionAddress('7', async () => { throw Object.assign(new Error('down'), { problem: { code: 'WM2003' } }) }), /down/)
})

test('press and hold, or a resting pointer, plays; letting go or leaving stops', async () => {
  const wait = (ms) => new Promise((r) => setTimeout(r, ms))
  const log = []
  const h = hold((p) => log.push(p), 20, 40)
  h.press(); await wait(5); h.release()
  assert.deepEqual(log, [false], 'a tap does not play')
  h.press(); await wait(35)
  assert.deepEqual(log, [false, true], 'a hold does')
  h.release()
  assert.deepEqual(log, [false, true, false])
  h.enter(); await wait(25)
  assert.equal(log.length, 3, 'a pointer passing does not')
  await wait(30)
  assert.equal(log.at(-1), true, 'a pointer resting does')
  h.leave()
  assert.equal(log.at(-1), false)
})
