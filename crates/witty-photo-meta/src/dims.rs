// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! A picture's size, from its header, without decoding it: JPEG, PNG, GIF, WebP and BMP.

use crate::{HEAD_LIMIT, read_head};
use std::path::Path;

/// A picture's size from the first bytes of its file: JPEG, PNG, GIF, WebP and BMP. It is
/// 0 by 0 for anything else, and for a header that doesn't hold up.
pub fn dimensions(head: &[u8]) -> (u32, u32) {
    // Each kind has its own signature, so at most one of them answers.
    webp_size(head)
        .or_else(|| bmp_size(head))
        .or_else(|| jpeg_size(head))
        .or_else(|| png_size(head))
        .or_else(|| gif_size(head))
        .unwrap_or((0, 0))
}

/// [`dimensions`] of a file, reading no more than the start of it.
pub fn dimensions_file(path: &Path) -> (u32, u32) {
    read_head(path, HEAD_LIMIT).map_or((0, 0), |b| dimensions(&b))
}

fn le16(b: &[u8], at: usize) -> u32 {
    u32::from(u16::from_le_bytes([b[at], b[at + 1]]))
}

fn le32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn be16(b: &[u8], at: usize) -> u32 {
    u32::from(u16::from_be_bytes([b[at], b[at + 1]]))
}

fn be32(b: &[u8], at: usize) -> u32 {
    u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// The size of a WebP: lossy ("VP8 "), lossless ("VP8L") or extended ("VP8X").
fn webp_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 30 || !b.starts_with(b"RIFF") || &b[8..12] != b"WEBP" {
        return None;
    }
    // Only the first 64 bytes count, as the header is there.
    let b = &b[..b.len().min(64)];
    match &b[12..16] {
        b"VP8 " if b[23] == 0x9D && b[24] == 0x01 && b[25] == 0x2A => Some((le16(b, 26) & 0x3FFF, le16(b, 28) & 0x3FFF)),
        b"VP8L" if b[20] == 0x2F => {
            let v = le32(b, 21);
            Some(((v & 0x3FFF) + 1, ((v >> 14) & 0x3FFF) + 1))
        }
        b"VP8X" => {
            let at = |i: usize| u32::from(b[i]) | u32::from(b[i + 1]) << 8 | u32::from(b[i + 2]) << 16;
            Some((at(24) + 1, at(27) + 1))
        }
        _ => None,
    }
}

/// The size of a BMP with a header of the current kind (not the old OS/2 one).
fn bmp_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 26 || b[0] != b'B' || b[1] != b'M' {
        return None;
    }
    if (le32(b, 14) as i32) < 40 {
        return None;
    }
    let w = le32(b, 18) as i32;
    // A negative height means the rows are stored top-down.
    let h = (le32(b, 22) as i32).unsigned_abs();
    (w > 0).then_some((w as u32, h))
}

/// The size from the first start-of-frame a JPEG has, as long as it is a kind that is read.
fn jpeg_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 4 || b[0] != 0xFF || b[1] != 0xD8 {
        return None;
    }
    let mut p = 2;
    loop {
        // Anything that isn't a marker between segments is skipped, as common readers do.
        while *b.get(p)? != 0xFF {
            p += 1;
        }
        let mut marker = *b.get(p + 1)?;
        p += 2;
        if marker == 0 {
            continue;
        }
        // Any marker may be preceded by fill bytes.
        while marker == 0xFF {
            marker = *b.get(p)?;
            p += 1;
        }
        if marker == 0xD9 {
            return None;
        }
        if (0xD0..=0xD7).contains(&marker) {
            continue;
        }
        let len = b.get(p..p + 2)?;
        let n = usize::from(u16::from_be_bytes([len[0], len[1]])).checked_sub(2)?;
        p += 2;
        match marker {
            0xC0..=0xC2 => {
                // Precision, height, width, and the components (one, three or four).
                if ![9, 15, 18].contains(&n) {
                    return None;
                }
                let s = b.get(p..p + n)?;
                let comps = (n - 6) / 3;
                if s[0] != 8 || usize::from(s[5]) != comps {
                    return None;
                }
                return Some((be16(s, 3), be16(s, 1)));
            }
            0xDA => return None,
            // The tables, the restart interval and the application and comment segments.
            0xC4 | 0xDB | 0xDD | 0xE0..=0xEF | 0xFE => p += n,
            // Any other kind of frame isn't read, and nothing else belongs here.
            _ => return None,
        }
    }
}

/// The size of a PNG: its header chunk, checked, and for a palette picture the palette too.
fn png_size(b: &[u8]) -> Option<(u32, u32)> {
    if !b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return None;
    }
    let mut p = 8;
    let mut size = None;
    let mut depth = 0;
    loop {
        let head = b.get(p..p + 8)?;
        let (len, typ) = (be32(head, 0) as usize, &head[4..8]);
        let data = b.get(p + 8..p + 8usize.checked_add(len)?)?;
        let crc = b.get(p + 8 + len..p + 12 + len)?;
        let mut sum = !0u32;
        for chunk in [typ, data] {
            sum = crc_update(sum, chunk);
        }
        if !sum != be32(crc, 0) {
            return None;
        }
        p += 12 + len;
        match typ {
            b"IHDR" if size.is_none() => {
                if len != 13 || data[10] != 0 || data[11] != 0 || data[12] > 1 {
                    return None;
                }
                let (w, h) = (be32(data, 0), be32(data, 4));
                if w == 0 || h == 0 || w > i32::MAX as u32 || h > i32::MAX as u32 {
                    return None;
                }
                depth = data[8];
                let ok = match data[9] {
                    0 => [1, 2, 4, 8, 16].contains(&depth),
                    2 | 4 | 6 => [8, 16].contains(&depth),
                    3 => [1, 2, 4, 8].contains(&depth),
                    _ => false,
                };
                if !ok {
                    return None;
                }
                size = Some((w, h));
                if data[9] != 3 {
                    return size;
                }
            }
            _ if size.is_none() => return None,
            b"PLTE" => {
                let colours = len / 3;
                if len % 3 != 0 || colours == 0 || colours > 256 || colours > 1 << depth {
                    return None;
                }
                return size;
            }
            // A palette picture's palette comes before its pixels.
            b"IDAT" | b"IEND" => return None,
            _ => {}
        }
    }
}

/// The size of a GIF: its screen, with the colour table that follows it present.
fn gif_size(b: &[u8]) -> Option<(u32, u32)> {
    if b.len() < 13 || (&b[..6] != b"GIF87a" && &b[..6] != b"GIF89a") {
        return None;
    }
    let (w, h) = (le16(b, 6), le16(b, 8));
    let fields = b[10];
    if fields & 0x80 != 0 {
        let table = 3usize << ((fields & 7) + 1);
        b.get(13..13 + table)?;
    }
    Some((w, h))
}

fn crc_table() -> &'static [u32; 256] {
    static TABLE: std::sync::OnceLock<[u32; 256]> = std::sync::OnceLock::new();
    TABLE.get_or_init(|| {
        let mut t = [0u32; 256];
        for (n, slot) in t.iter_mut().enumerate() {
            let mut c = n as u32;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            *slot = c;
        }
        t
    })
}

fn crc_update(mut sum: u32, data: &[u8]) -> u32 {
    let t = crc_table();
    for &b in data {
        sum = t[((sum ^ u32::from(b)) & 0xFF) as usize] ^ (sum >> 8);
    }
    sum
}

/// The CRC-32 a PNG chunk ends with, over its type and data.
pub fn crc32(data: &[u8]) -> u32 {
    !crc_update(!0, data)
}
