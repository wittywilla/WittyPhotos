// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The JPEG preview a camera RAW file carries. Nearly every camera stores one of screen size or
//! larger, so a RAW file can be shown without developing its sensor data.

use crate::tiff::{Reader, is_tiff_header, tag};
use crate::{Error, MAX_PREVIEW, RAW_HEAD_LIMIT, read_head};
use std::collections::HashSet;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

/// How many places in a file are tried as the start of a JPEG when its structure isn't known. A
/// file made to have thousands would otherwise cost a walk of the file for each.
const MAX_CANDIDATES: usize = 4096;

/// How many times over a file's start may be walked while looking. A file made so that every place tried
/// walks to its end would otherwise cost the square of its size.
const MOST_PASSES: usize = 4;

/// Whether the bytes start a JPEG.
pub fn is_jpeg(b: &[u8]) -> bool {
    b.len() >= 2 && b[0] == 0xFF && b[1] == 0xD8
}

/// The largest JPEG a camera RAW file carries.
pub fn raw_preview_file(path: &Path) -> Result<Vec<u8>, Error> {
    if path.as_os_str().is_empty() {
        return Err(Error::NoPath);
    }
    let head = read_head(path, RAW_HEAD_LIMIT)?;
    let mut f = std::fs::File::open(path)?;
    let (off, size) = plan_preview(&head, f.metadata()?.len())?;
    f.seek(SeekFrom::Start(off))?;
    let mut out = vec![0; size as usize];
    f.read_exact(&mut out)?;
    if !is_jpeg(&out) {
        return Err(Error::NoPreview);
    }
    Ok(out)
}

/// Where the preview is in a file of `file_len` bytes whose first bytes are `head`, as the offset
/// and the length. It is not believed when it is too large or reaches past the file's end. The
/// bytes there still have to be checked with [`is_jpeg`].
pub fn plan_preview(head: &[u8], file_len: u64) -> Result<(u64, u64), Error> {
    let (off, size) = preview_range(head);
    if size == 0 || size > MAX_PREVIEW || off.checked_add(size).is_none_or(|end| end > file_len) {
        return Err(Error::NoPreview);
    }
    Ok((off, size))
}

/// Finds the preview's place in a file from its first bytes, as an offset and a length (0 for none).
pub fn preview_range(b: &[u8]) -> (u64, u64) {
    if b.len() < 16 {
        return (0, 0);
    }
    if b.starts_with(b"FUJIFILMCCD-RAW") && b.len() >= 92 {
        let at = |i: usize| u64::from(u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]));
        return (at(84), at(88));
    }
    if is_tiff_header(b) {
        return tiff_preview(b);
    }
    largest_jpeg(b)
}

/// How a walk through a TIFF's directories is kept from running away.
struct Walk<'a> {
    r: Reader<'a>,
    b: &'a [u8],
    seen: HashSet<i64>,
    best: (u64, u64),
}

impl Walk<'_> {
    fn visit(&mut self, mut at: i64, depth: u32) {
        while at > 0 && !self.seen.contains(&at) && depth < 6 && self.seen.len() < 64 {
            self.seen.insert(at);
            let Some((tags, next)) = self.r.ifd(at) else { return };
            let (mut off, mut size, mut compression, mut strip_off, mut strip_size) = (0, 0, 0, 0, 0);
            for e in tags {
                match e.id {
                    tag::COMPRESSION => compression = self.r.int1(e),
                    tag::THUMB_OFFSET => off = self.r.int1(e),
                    tag::THUMB_SIZE => size = self.r.int1(e),
                    tag::STRIP_OFFSETS => strip_off = self.r.int1(e),
                    tag::STRIP_SIZES => strip_size = self.r.int1(e),
                    tag::SUB_IFDS => {
                        for v in self.r.ints(e) {
                            self.visit(i64::from(v), depth + 1);
                        }
                    }
                    tag::EXIF_IFD => self.visit(self.r.int1(e), depth + 1),
                    _ => {}
                }
            }
            if off == 0 && (compression == 6 || compression == 7) {
                (off, size) = (strip_off, strip_size);
            }
            if off > 0 && size as u64 > self.best.1 && self.jpeg_at(off) {
                self.best = (off as u64, size as u64);
            }
            at = next;
        }
    }

    /// The bytes at `off` start a JPEG, or lie beyond what was read (which the caller checks once
    /// it has them).
    fn jpeg_at(&self, off: i64) -> bool {
        if off + 2 > self.b.len() as i64 {
            return off > 0;
        }
        is_jpeg(&self.b[off as usize..])
    }
}

/// Looks through every image directory of a TIFF-based RAW file (the first, the chain after it,
/// and sub-directories) for the largest JPEG.
fn tiff_preview(b: &[u8]) -> (u64, u64) {
    let Ok(r) = Reader::new(b) else { return (0, 0) };
    let first = r.u32(4).unwrap_or(0);
    let mut w = Walk { r, b, seen: HashSet::new(), best: (0, 0) };
    w.visit(i64::from(first), 0);
    if w.best.1 == 0 { largest_jpeg(b) } else { w.best }
}

/// Scans for JPEG streams: the way into container formats whose structure differs by camera (CR3,
/// X3F and others). It looks for complete streams within the part of the file that was read.
fn largest_jpeg(b: &[u8]) -> (u64, u64) {
    let sig = [0xFF, 0xD8, 0xFF];
    let mut best = (0, 0);
    let (mut from, mut tried, mut walked) = (0, 0, 0_usize);
    while from < b.len() && tried < MAX_CANDIDATES && walked / MOST_PASSES <= b.len() {
        let Some(i) = b[from..].windows(sig.len()).position(|w| w == sig) else { break };
        let at = from + i;
        let end = jpeg_end(&b[at..]);
        tried += 1;
        // One that isn't complete was walked as far as it goes, which may be to the end.
        walked = walked.saturating_add(if end > 0 { end } else { b.len() - at });
        if end > 0 && end as u64 > best.1 {
            best = (at as u64, end as u64);
        }
        from = if end > 0 { at + end } else { at + sig.len() };
    }
    best
}

/// Walks a JPEG's segments to the end-of-image marker, giving its length, or 0 if it is not a
/// complete JPEG.
pub(crate) fn jpeg_end(b: &[u8]) -> usize {
    if b.len() < 4 || b[0] != 0xFF || b[1] != 0xD8 {
        return 0;
    }
    let mut i = 2;
    while i + 2 <= b.len() {
        if b[i] != 0xFF {
            return 0;
        }
        let m = b[i + 1];
        match m {
            0xFF => {
                i += 1;
                continue;
            }
            0xD9 => return i + 2,
            0xD0..=0xD8 | 0x01 => {
                i += 2;
                continue;
            }
            _ => {}
        }
        if i + 4 > b.len() {
            return 0;
        }
        let l = usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        if l < 2 || i + 2 + l > b.len() {
            return 0;
        }
        i += 2 + l;
        if m == 0xDA {
            // Entropy-coded data runs until the next real marker.
            while i + 2 <= b.len() {
                if b[i] == 0xFF && b[i + 1] != 0 && !(0xD0..=0xD7).contains(&b[i + 1]) {
                    break;
                }
                i += 1;
            }
        }
    }
    0
}

#[cfg(test)]
mod budget_tests {
    use super::*;

    #[test]
    fn a_file_of_false_starts_is_given_up_on() {
        // Each start opens a scan that never ends.
        let one = [0xFF, 0xD8, 0xFF, 0xDA, 0, 2, 0, 0];
        let many: Vec<u8> = one.iter().copied().cycle().take(8 << 20).collect();
        let began = std::time::Instant::now();
        assert_eq!(preview_range(&many).1, 0);
        assert!(began.elapsed() < std::time::Duration::from_secs(5));
    }
}
