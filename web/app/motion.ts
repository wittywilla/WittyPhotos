// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// A live photo's motion (PHO-030): when it plays and how. The host gives the clip's address through
// the view bridge (`witty.image(item, { kind: 'motion' })`), and the clip plays inline: muted and
// looping on the picture. An item the host has no clip for is answered with an error (WM4008), and
// then there is no Live button.
import type { PhotoDetail } from './api'

/** Whether a picture has a clip beside it. */
export const isLive = (d: { kind: string; live?: boolean } | null | undefined) => !!d && d.kind === 'photo' && d.live === true

/** How the motion plays: inline (muted, looping, on the picture) once the host gave an address for the clip, not at all otherwise. */
export type Plan = 'none' | 'inline'
export const planFor = (d: Pick<PhotoDetail, 'kind' | 'live'> | null | undefined, address: string | null): Plan =>
  isLive(d) && address ? 'inline' : 'none'

/** The problem code of a bridge answer that says the item has no motion clip. */
export const NO_CLIP = 'WM4008'

/** The bridge's `image`, as far as the clip needs it. */
export type Image = (item: string, o: { kind: 'motion' }) => Promise<{ url: string }>

/**
 * The address of a clip as a muted video source, good for ten minutes. Null when the host says the
 * item has no clip (WM4008); any other failure is thrown.
 */
export async function motionAddress(item: number, image: Image): Promise<string | null> {
  try {
    return (await image(String(item), { kind: 'motion' })).url
  } catch (e) {
    if ((e as { problem?: { code?: string } } | null)?.problem?.code === NO_CLIP) return null
    throw e
  }
}

/**
 * Press and hold, or a pointer resting on the picture, plays it: it starts after `holdMs` of a
 * press and stops when released, and starts at once for a pointer that rests (hover). Both stop
 * when the pointer leaves.
 */
export function hold(set: (playing: boolean) => void, holdMs = 350, restMs = 600) {
  let timer: ReturnType<typeof setTimeout> | undefined
  const stop = () => { clearTimeout(timer); timer = undefined; set(false) }
  const after = (ms: number) => () => { clearTimeout(timer); timer = setTimeout(() => set(true), ms) }
  return {
    press: after(holdMs),
    release: stop,
    enter: after(restMs),
    leave: stop,
  }
}
