// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The timeline view: a photo library with its timeline, albums, favourites and folders, and the
// viewer opening over it (views.timeline in witty.json).
import { boot } from './Shell'
import Library from './Library'
import './app.css'

void boot((lib, libs, me, pick) => <Library key={lib.id} lib={lib} libs={libs} me={me} onPick={pick} />, { tv: true })
