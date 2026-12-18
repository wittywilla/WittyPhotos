// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors
// A picture of the server, by its number. Its address comes from the host (witty.image), only once
// the picture is near the screen, and is asked for again once if it has run out. A RAW file has
// the JPEG inside it; the server's picture route shows it through WittyPhotos' own /preview.
import { useEffect, useRef, useState, type CSSProperties } from 'react'
import { host } from './bridge'
import { pictures } from './photoUrls'
import { IconImage } from './ui'

export const pics = pictures(() => host())

export function Pic({ id, width, kind = 'thumbnail', alt = '', className, style, near = 600, label }: {
  id: number; width: number; kind?: 'poster' | 'thumbnail'; alt?: string; className?: string; style?: CSSProperties; near?: number; label?: string
}) {
  const box = useRef<HTMLSpanElement | null>(null)
  const [src, setSrc] = useState('')
  const [seen, setSeen] = useState(false)
  const [failed, setFailed] = useState(false)
  const tries = useRef(0)
  useEffect(() => {
    tries.current = 0
    setFailed(false)
    setSrc('')
    const el = box.current
    if (!el) return
    if (typeof IntersectionObserver === 'undefined') { setSeen(true); return }
    const io = new IntersectionObserver((e) => { if (e.some((x) => x.isIntersecting)) { setSeen(true); io.disconnect() } }, { rootMargin: `${near}px` })
    io.observe(el)
    return () => io.disconnect()
  }, [id, width, near])
  useEffect(() => {
    if (!seen) return
    let live = true
    pics.url(id, width, kind).then((u) => { if (live) setSrc(u) }).catch(() => { if (live) setFailed(true) })
    return () => { live = false }
  }, [seen, id, width, kind])
  const again = () => {
    if (tries.current++ === 0) pics.url(id, width, kind, true).then(setSrc).catch(() => setFailed(true))
    else setFailed(true)
  }
  return (
    <span className="wp-pic" ref={box} style={style}>
      {failed ? <span className="wp-noimg"><IconImage />{label && <small>{label}</small>}</span>
        : src && <img className={className} src={src} alt={alt} decoding="async" draggable={false} onError={again} />}
    </span>
  )
}
