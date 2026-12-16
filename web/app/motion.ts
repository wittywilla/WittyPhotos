// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// A live photo's motion (PHO-030): when it plays and how. The view bridge can give a picture's
// address (witty.image) but has no kind for a motion clip, so `motionAddress` has nothing to
// give yet; the app's player (witty.play) is used until it does.
import type { PhotoDetail } from './api'

/** Whether a picture has a clip beside it. */
export const isLive = (d: { kind: string; live?: boolean } | null | undefined) => !!d && d.kind === 'photo' && d.live === true

/**
 * How the motion plays: inline (muted, looping, on the picture) when the host gave an address for
 * the clip, in the app's player otherwise, not at all for a picture that is not live.
 */
export type Plan = 'none' | 'inline' | 'app'
export const planFor = (d: Pick<PhotoDetail, 'kind' | 'live'> | null | undefined, address: string | null): Plan =>
  !isLive(d) ? 'none' : address ? 'inline' : 'app'

/** The address of a clip as a muted video source. The bridge has no call for it yet: null. */
export const motionAddress = (_item: number): Promise<string | null> => Promise.resolve(null)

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
