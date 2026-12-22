// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The one connection to the host. A page holds no token: it asks over the view bridge (witty.js),
// and the host makes the call as the person looking.
import { connect } from '../witty.js'

export type Host = Awaited<ReturnType<typeof connect>>

let current: Host | null = null

/** Connects, and keeps the connection for the rest of the page. */
export async function start(): Promise<Host> {
  current = await connect()
  return current
}

/** For tests: a stand-in for the host. */
export const useHost = (h: unknown) => { current = h as Host }

export const host = (): Host => {
  if (!current) throw new Error('The page is not connected to a host.')
  return current
}

type Query = Record<string, string | number | boolean>

/** What the host says it can do with a picture, in `hello`. Undefined for a host too old to say. */
export const can = (): { cast?: boolean; share?: boolean } | undefined => (host().hello as { can?: { cast?: boolean; share?: boolean } } | undefined)?.can

/** The host's own way of sharing an item. Only for a host whose `hello` says it can share. */
export const share = (item: string): Promise<unknown> => (host() as unknown as { share(what: { item: string }): Promise<unknown> }).share({ item })

/** Calls one of WittyPhotos' own routes by its operation id. */
export const call = <T = unknown>(operation: string, o: { path?: Record<string, string | number>; query?: Query; body?: unknown } = {}): Promise<T> =>
  host().call(operation, o) as Promise<T>

/** What the person sees of a failure. */
export const why = (e: unknown) => (e instanceof Error && e.message) || 'Something went wrong.'
