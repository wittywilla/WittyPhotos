// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// A picture's address at full size or at a width. The app's photoFull added "&v=" to an address
// that has no query string when the web app is signed in by cookie, and the server answered 404
// (WittyPhotos#27), so the viewer builds its own with mediaUrlQ, which always gets it right.
import { mediaUrl, mediaUrlQ } from '@wms/app/api'

const path = (id: number) => `/api/items/${id}/image`

export const fullPhoto = (id: number, v?: number) => (v ? mediaUrlQ(path(id), `v=${v}`) : mediaUrl(path(id)))

