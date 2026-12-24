// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// Why a picture isn't there, in plain words.
import * as api from './api'

export const CANT = 'This picture can’t be shown here.'

export const WHY = {
  making: 'Still being made',
  unreadable: 'This file can’t be read',
  none: 'The server has no picture for this yet',
  denied: 'You’re not allowed to see this',
  silent: 'The server didn’t answer',
}

// A picture the server may still get is asked for again after these waits, then only when the page
// is looked at again.
export const LATER = [15_000, 60_000, 300_000]
/** The one line a tile has room for; the reason is said in the opened picture. */
export const onTile = (why: string) => (why === WHY.making || why === WHY.none ? 'No picture yet' : 'This picture can’t be shown here')

export const mayCome = (why: string) => why === WHY.making || why === WHY.none || why === WHY.silent

const refused = (e: unknown) => [401, 403, 404].includes((e as { problem?: { status?: number } })?.problem?.status ?? 0)

/** Asks, once, why a picture didn't arrive. `failed` is what asking for its address threw, if it did. */
export async function whyNot(id: string, failed?: unknown): Promise<string> {
  if (failed && refused(failed)) return WHY.denied
  try {
    return WHY[(await api.pictureState(id)).why] ?? WHY.none
  } catch (e) {
    return refused(e) ? WHY.denied : WHY.silent
  }
}
