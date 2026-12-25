// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// What both views start with: connect to the host, take on its look, learn who is looking and
// which library the page is for, and draw the view.
import { useEffect, useState, type ReactNode } from 'react'
import { createRoot } from 'react-dom/client'
import * as api from './api'
import { host, start, why } from './bridge'
import { applyTheme, type Theme } from './theme'
import { tvMode } from './tv'
import { EmptyState, Spinner } from './ui'

/** The library the host opened the view for: `params.library`, else the first the person has. */
export function chosen(libs: api.Library[], wanted: unknown): api.Library | undefined {
  return libs.find((l) => l.id === String(wanted)) ?? libs[0]
}

type View = (lib: api.Library, libs: api.Library[], me: api.Me, pick: (id: string) => void) => ReactNode

function Shell({ children }: { children: View }) {
  const [state, setState] = useState<{ me: api.Me; libs: api.Library[]; lib: string } | string | null>(null)
  useEffect(() => {
    Promise.all([api.me(), api.libraries()])
      .then(([me, libs]) => {
        const lib = chosen(libs, (host().hello.params as { library?: unknown } | undefined)?.library)
        setState(lib ? { me, libs, lib: lib.id } : 'none')
      })
      .catch((e) => setState(why(e)))
  }, [])
  if (state === null) return <Spinner />
  if (typeof state === 'string') {
    return state === 'none'
      ? <EmptyState title="No photo libraries" text="There is no photo library you can open here yet." />
      : <EmptyState title="WittyPhotos couldn’t start" text={state} />
  }
  const lib = state.libs.find((l) => l.id === state.lib)!
  return <>{children(lib, state.libs, state.me, (id) => setState({ ...state, lib: id }))}</>
}

/** Starts a view in the page's own root. */
export async function boot(view: View, { tv = false }: { tv?: boolean } = {}) {
  const root = createRoot(document.getElementById('root')!)
  try {
    const h = await start()
    applyTheme(h.hello.theme)
    if (tv) tvMode(h.hello.device)
    h.on('theme.changed', (p: unknown) => applyTheme(((p as { theme?: Theme } | undefined)?.theme ?? p) as Theme))
    root.render(<Shell>{view}</Shell>)
  } catch (e) {
    root.render(<EmptyState title="This page needs the app around it" text={why(e)} />)
  }
}
