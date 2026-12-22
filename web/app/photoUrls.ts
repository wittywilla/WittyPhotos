// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// A picture's address, asked of the host. The host gives one that works for a short while, for
// this person only; it is kept until just before it runs out, and asked for again after that.
// (A page used to build the server's own address with its token. A view holds no token.)

export type Pictures = { image(item: string, o: { kind?: 'poster' | 'backdrop' | 'logo' | 'thumbnail' | 'motion'; width?: number }): Promise<{ url: string }> }

/** What the host says an address is good for is 10 minutes: this is a little less. */
export const GOOD_FOR = 8 * 60_000

/** The widest the host gives. */
export const WIDEST = 4096

export function pictures(host: () => Pictures, now: () => number = Date.now) {
  const known = new Map<string, { url: Promise<string>; until: number }>()
  const key = (id: number, kind: string, width: number) => `${id}/${kind}/${width}`
  return {
    /** The address of a picture at a width; the same one until it nears its end. */
    url(id: number, width: number, kind: 'poster' | 'thumbnail' = 'poster', fresh = false): Promise<string> {
      const w = Math.min(WIDEST, Math.max(1, Math.round(width)))
      const k = key(id, kind, w)
      const have = known.get(k)
      if (have && !fresh && have.until > now()) return have.url
      const url = host().image(String(id), { kind, width: w }).then((r) => r.url)
      known.set(k, { url, until: now() + GOOD_FOR })
      url.catch(() => known.delete(k))
      if (known.size > 600) known.delete(known.keys().next().value!)
      return url
    },
  }
}
