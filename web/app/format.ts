// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Dates and sizes as the pages say them. A picture's time is the camera's own clock, kept as
// seconds as if that clock were UTC, so a morning is a morning wherever it is read: every date
// here is read in UTC.

const utc = { timeZone: 'UTC' } as const

/** How much of a date is known, when not the whole day. */
export type Precision = 'year' | 'month' | undefined

/** The month of 201907 as words; 201900 is a year alone, 0 pictures with no date. */
export function monthName(ym: number): string {
  if (!ym) return 'Date unknown'
  if (!(ym % 100)) return String(ym / 100)
  return new Date(Date.UTC(Math.floor(ym / 100), (ym % 100) - 1, 1)).toLocaleDateString(undefined, { ...utc, month: 'long', year: 'numeric' })
}

/** A number for each day, to group a month's pictures by day; vaguer dates group by what is known. */
export const dayKey = (t: number, p?: Precision) => (p ? (p === 'year' ? -2e9 : -1e9) : t ? Math.floor(t / 86400) : 0)

/** A picture's date, as far as it is known: no day is made up. */
export function takenDate(t: number, p?: Precision): string {
  if (!t) return 'Date unknown'
  const how: Intl.DateTimeFormatOptions = p === 'year' ? { year: 'numeric' } : p === 'month' ? { month: 'long', year: 'numeric' } : { dateStyle: 'medium' }
  return new Date(t * 1000).toLocaleDateString(undefined, { ...utc, ...how })
}

export const takenTime = (t: number, p?: Precision) => (t && !p ? new Date(t * 1000).toLocaleTimeString(undefined, { ...utc, timeStyle: 'short' }) : '')

/** 1536 as "1.5 KB". */
export function fmtSize(n: number): string {
  if (!(n > 0)) return ''
  const units = ['B', 'KB', 'MB', 'GB', 'TB']
  let i = 0
  while (n >= 1024 && i < units.length - 1) { n /= 1024; i++ }
  return `${i ? n.toFixed(n < 10 ? 1 : 0) : n} ${units[i]}`
}

/** The tile's shape, kept between a panorama and a tall picture, and 1.4 when it isn't known. */
export const aspect = (w: number, h: number) => (w && h ? Math.min(3, Math.max(0.5, w / h)) : 1.4)

/** Year rail: the first month of each year, newest first. */
export function yearRail(months: { ym: number }[]): [number, number][] {
  const years = new Map<number, number>()
  for (const m of months) {
    const y = Math.floor(m.ym / 100)
    if (y > 0 && !years.has(y)) years.set(y, m.ym)
  }
  return [...years.entries()]
}

/** The years of the rail that fit in `room` lines: all of them, else every second, fifth, tenth ... year; the first and last always. */
export function thinYears(rail: [number, number][], room: number): [number, number][] {
  for (const step of [1, 2, 5, 10, 20, 50]) {
    const some = rail.filter(([y], i) => i === 0 || i === rail.length - 1 || y % step === 0)
    if (some.length <= room) return some
  }
  return rail.length > 1 ? [rail[0], rail[rail.length - 1]] : rail
}
