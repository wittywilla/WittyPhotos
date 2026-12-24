// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// A picture of the server, by its number. Its address comes from the host (witty.image), only once
// the picture is near the screen, and is asked for again once if it has run out. A RAW file has
// the JPEG inside it; the server's picture route shows it through WittyPhotos' own /preview.
import { useEffect, useRef, useState, type CSSProperties } from 'react'
import { host } from './bridge'
import { pictures } from './photoUrls'
import { whenNear } from './visible'
import { IconImage } from './ui'
import { whyNot } from './why'
import './pic.css'

export const pics = pictures(() => host())

export function Pic({ id, width, kind = 'thumbnail', alt = '', className, style, near = 600, label, turn = 0, onFailed }: {
  id: string; width: number; kind?: 'poster' | 'thumbnail'; alt?: string; className?: string; style?: CSSProperties; near?: number; label?: string; turn?: number; onFailed?: (failed: boolean) => void
}) {
  const box = useRef<HTMLSpanElement | null>(null)
  const [src, setSrc] = useState('')
  const [seen, setSeen] = useState(false)
  const [failed, setFailed] = useState('') // why, in words
  const [shown, setShown] = useState(false)
  const tries = useRef(0)
  useEffect(() => {
    tries.current = 0
    setFailed('')
    setShown(false)
    setSrc('')
    const el = box.current
    if (!el) return
    return whenNear(el, near, () => setSeen(true))
  }, [id, width, near, turn])
  const told = useRef(onFailed)
  told.current = onFailed
  useEffect(() => { told.current?.(!!failed) }, [failed])
  const fail = (error?: unknown) => { void whyNot(id, error).then(setFailed) }
  useEffect(() => {
    if (!seen) return
    let live = true
    // A try again asks for a new address.
    pics.url(id, width, kind, turn > 0).then((u) => { if (live) setSrc(u) }).catch((e) => { if (live) fail(e) })
    return () => { live = false }
  }, [seen, id, width, kind, turn]) // eslint-disable-line react-hooks/exhaustive-deps
  // One new address for one that may have run out; after that the tile says why, and waits to be asked.
  const again = () => {
    if (tries.current++ === 0) pics.url(id, width, kind, true).then(setSrc).catch(fail)
    else fail()
  }
  return (
    <span className="wp-pic" ref={box} style={style}>
      {failed ? <span className="wp-noimg"><IconImage /><span className="wp-why">{failed}</span>{label && <small>{label}</small>}</span>
        : src && <img className={(className ? className + ' ' : '') + 'wp-fade' + (shown ? ' in' : '')} src={src} alt={alt} decoding="async" draggable={false} onLoad={() => setShown(true)} onError={again} />}
    </span>
  )
}
