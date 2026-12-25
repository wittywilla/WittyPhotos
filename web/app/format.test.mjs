// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// PHO-019: how the timeline names months and days, and the year rail. A picture's time is the
// camera's own clock as seconds, read in UTC so it never moves with the reader's zone.
import { test } from 'node:test'
import assert from 'node:assert/strict'
import { aspect, dayKey, fmtSize, monthName, takenDate, takenTime, yearRail, thinYears } from './format.ts'

const at = (s) => Date.parse(s + 'Z') / 1000

test('a month, a day and a time are the camera clock\'s, whatever zone the reader is in', () => {
  assert.match(monthName(202103), /March.*2021|2021.*March/)
  assert.equal(monthName(0), 'Date unknown')
  const t = at('2021-03-10T23:30:00')
  assert.match(takenDate(t), /10/)
  assert.match(takenTime(t), /11:30|23:30/)
  assert.equal(dayKey(t), dayKey(at('2021-03-10T00:00:01')))
  assert.notEqual(dayKey(t), dayKey(at('2021-03-11T00:00:01')))
  assert.equal(takenDate(0), 'Date unknown')
  assert.equal(monthName(201900), '2019')
  assert.equal(takenDate(at('2019-01-01T00:00:00'), 'year'), '2019')
  assert.doesNotMatch(takenDate(at('2019-07-01T00:00:00'), 'month'), /\b1\b/)
  assert.equal(takenTime(at('2019-07-01T00:00:00'), 'month'), '')
  assert.match(takenDate(at('1888-06-05T00:00:00')), /1888/)
  assert.equal(takenTime(0), '')
})

test('sizes', () => {
  assert.equal(fmtSize(0), '')
  assert.equal(fmtSize(512), '512 B')
  assert.equal(fmtSize(1536), '1.5 KB')
  assert.equal(fmtSize(4_000_000), '3.8 MB')
  assert.equal(fmtSize(5 * 1024 ** 3), '5.0 GB')
})

test('a tile keeps its shape between a tall picture and a panorama', () => {
  assert.equal(aspect(4000, 3000), 4000 / 3000)
  assert.equal(aspect(10000, 1000), 3)
  assert.equal(aspect(1000, 10000), 0.5)
  assert.equal(aspect(0, 0), 1.4)
})

test('the year rail jumps to the first month of each year, newest first, and skips undated pictures', () => {
  const months = [{ ym: 202104 }, { ym: 202103 }, { ym: 202012 }, { ym: 201907 }, { ym: 0 }]
  assert.deepEqual(yearRail(months), [[2021, 202104], [2020, 202012], [2019, 201907]])
})

test('the years thin out to fit, keeping the first and the last', () => {
  const rail = Array.from({ length: 30 }, (_, i) => [2024 - i, i])
  const years = (room) => thinYears(rail, room).map(([y]) => y)
  assert.equal(years(30).length, 30)
  assert.deepEqual(years(17).slice(0, 4), [2024, 2022, 2020, 2018])
  assert.deepEqual(years(8), [2024, 2020, 2015, 2010, 2005, 2000, 1995])
  assert.deepEqual(years(1), [2024, 1995])
})
