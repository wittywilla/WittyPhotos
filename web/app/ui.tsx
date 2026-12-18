// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// The small parts the pages are made of: icons, waiting, empty and failed states, dialogs.
import { useEffect, useRef, type ReactNode, type SVGProps } from 'react'

const svg = (d: ReactNode) => ({ size = 20, ...p }: { size?: number } & SVGProps<SVGSVGElement>) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true" {...p}>{d}</svg>
)
export const IconClose = svg(<path d="M6 6l12 12M18 6L6 18" />)
export const IconLeft = svg(<path d="M15 5l-7 7 7 7" />)
export const IconRight = svg(<path d="M9 5l7 7-7 7" />)
export const IconUp = svg(<path d="M5 15l7-7 7 7" />)
export const IconDown = svg(<path d="M5 9l7 7 7-7" />)
export const IconPlus = svg(<path d="M12 5v14M5 12h14" />)
export const IconCheck = svg(<path d="M5 12l5 5 9-10" />)
export const IconPlay = svg(<path d="M7 4l13 8-13 8z" fill="currentColor" />)
export const IconPause = svg(<path d="M8 5v14M16 5v14" strokeWidth="3" />)
export const IconInfo = svg(<><circle cx="12" cy="12" r="9" /><path d="M12 11v6M12 7.5v.5" /></>)
export const IconImage = svg(<><rect x="3" y="4" width="18" height="16" rx="2" /><circle cx="9" cy="10" r="1.6" /><path d="M21 17l-5-5-9 8" /></>)
export const IconRefresh = svg(<path d="M20 11a8 8 0 10-2.3 5.6M20 5v6h-6" />)
export const IconHome = svg(<path d="M4 11l8-7 8 7v9h-5v-6H9v6H4z" />)
export const IconGlobe = svg(<><circle cx="12" cy="12" r="9" /><path d="M3 12h18M12 3c3 3 3 15 0 18M12 3c-3 3-3 15 0 18" /></>)
export const IconTag = svg(<path d="M3 12V4h8l10 10-8 8zM7.5 7.5v.5" />)
export const IconDownload = svg(<path d="M12 4v11M7 11l5 5 5-5M5 20h14" />)
export const IconCast = svg(<path d="M4 8V6h16v12h-6M4 12a6 6 0 016 6M4 16a2 2 0 012 2M4 20h.5" />)
export const IconExternal = svg(<path d="M14 4h6v6M20 4l-9 9M18 14v6H4V6h6" />)

export const Spinner = () => <div className="wp-spin" role="status" aria-label="Loading" />

export function EmptyState({ title, text, action }: { title: string; text?: string; action?: ReactNode }) {
  return (
    <div className="wp-empty" role="note">
      <IconImage size={36} />
      <h2>{title}</h2>
      {text && <p className="muted">{text}</p>}
      {action}
    </div>
  )
}

export function LoadError({ what, onRetry }: { what: string; onRetry: () => void }) {
  return (
    <div className="wp-empty" role="alert">
      <h2>{what} couldn’t be loaded</h2>
      <p className="muted">The server didn’t answer.</p>
      <button className="btn" onClick={onRetry}>Try again</button>
    </div>
  )
}

/** A dialog over the page: Escape and the backdrop close it, and focus goes in and comes back. */
export function Dialog({ title, onClose, children, actions }: { title: string; onClose: () => void; children: ReactNode; actions?: ReactNode }) {
  const box = useRef<HTMLDivElement | null>(null)
  useEffect(() => {
    const before = document.activeElement as HTMLElement | null
    box.current?.querySelector<HTMLElement>('input, textarea, select, button')?.focus()
    return () => before?.focus?.()
  }, [])
  return (
    <div className="wp-backdrop" onMouseDown={(e) => { if (e.target === e.currentTarget) onClose() }}>
      <div className="wp-dialog" role="dialog" aria-modal="true" aria-label={title} ref={box}
        onKeyDown={(e) => {
          if (e.key === 'Escape') { e.preventDefault(); e.stopPropagation(); onClose() }
          if (e.key === 'Tab') { // keep Tab inside
            const f = [...(box.current?.querySelectorAll<HTMLElement>('input, textarea, select, button:not([disabled])') ?? [])]
            if (!f.length) return
            const first = f[0], last = f[f.length - 1]
            if (e.shiftKey && document.activeElement === first) { e.preventDefault(); last.focus() }
            else if (!e.shiftKey && document.activeElement === last) { e.preventDefault(); first.focus() }
          }
        }}>
        <h2>{title}</h2>
        {children}
        {actions && <div className="wp-actions">{actions}</div>}
      </div>
    </div>
  )
}

/** A question with Cancel and a button; true when the person said yes. */
export function Confirm({ title, body, confirm, danger, onAnswer }: { title: string; body: string; confirm: string; danger?: boolean; onAnswer: (yes: boolean) => void }) {
  return (
    <Dialog title={title} onClose={() => onAnswer(false)}
      actions={<><button className="btn ghost" onClick={() => onAnswer(false)}>Cancel</button><button className={'btn ' + (danger ? 'danger' : 'primary')} onClick={() => onAnswer(true)}>{confirm}</button></>}>
      <p>{body}</p>
    </Dialog>
  )
}
