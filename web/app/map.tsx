// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The map view: a library's pictures that say where they were taken, with the viewer opening over
// it (views.map in witty.json, the one view that may load pictures of online map providers).
import { useEffect, useState } from 'react'
import type * as api from './api'
import { host } from './bridge'
import PhotoMap from './PhotoMap'
import { boot } from './Shell'
import Viewer from './Viewer'
import './app.css'

function MapPage({ lib, me }: { lib: api.Library; me: api.Me }) {
  const [list, setList] = useState<api.Photo[]>([])
  const [viewId, setViewId] = useState<string | null>(null)
  // The host goes back itself unless the view answers true.
  useEffect(() => host().on('back', () => {
    if (viewId === null) return false
    setViewId(null)
    return true
  }), [viewId])
  return (
    <div className="wp-lib">
      <header className="wp-head">
        <h1>{lib.name}</h1>
        <div className="wp-head-end">
          <div className="wp-actions-bar"><button className="btn sm" onClick={() => void host().navigate({ view: 'timeline', params: { library: lib.id } })}>Timeline</button></div>
        </div>
      </header>
      <PhotoMap key={lib.id} lib={lib} onOpen={setViewId} onList={setList} />
      {viewId !== null && <Viewer key={viewId} id={viewId} list={list} lib={lib} me={me} onOpen={setViewId} onClose={() => setViewId(null)} onChanged={() => {}} />}
    </div>
  )
}

void boot((lib, _libs, me) => <MapPage lib={lib} me={me} />, { tv: true })
