// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Dates and sizes as the pages say them. A picture's time is the camera's own clock, kept as
// seconds as if that clock were UTC, so a morning is a morning wherever it is read: every date
// here is read in UTC.

const utc = { timeZone: 'UTC' } as const

/** The month of 201907 as words; 0 is pictures with no date. */
export function monthName(ym: number): string {
  if (!ym) return 'No date'
  return new Date(Date.UTC(Math.floor(ym / 100), (ym % 100) - 1, 1)).toLocaleDateString(undefined, { ...utc, month: 'long', year: 'numeric' })
}

/** A number for each day, to group a month's pictures by day. */
export const dayKey = (t: number) => (t > 0 ? Math.floor(t / 86400) : 0)

export const takenDate = (t: number) => (t > 0 ? new Date(t * 1000).toLocaleDateString(undefined, { ...utc, dateStyle: 'medium' }) : 'No date')

export const takenTime = (t: number) => (t > 0 ? new Date(t * 1000).toLocaleTimeString(undefined, { ...utc, timeStyle: 'short' }) : '')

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
