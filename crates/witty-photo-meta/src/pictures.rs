// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! Pictures made in tests, from bytes: nothing is downloaded or decoded.

use crate::crc32;
use crate::tiff::tag;

/// A tag as it is written to a file.
pub(crate) struct RawTag {
    pub(crate) id: u16,
    pub(crate) typ: u16,
    pub(crate) count: u32,
    /// Written after the directory when longer than 4 bytes.
    pub(crate) data: Vec<u8>,
}

pub(crate) fn rt(id: u16, typ: u16, count: u32, data: impl Into<Vec<u8>>) -> RawTag {
    RawTag { id, typ, count, data: data.into() }
}

/// Writes a small little-endian TIFF with the tags the tests need.
#[derive(Default)]
pub(crate) struct TiffBuilder(pub(crate) Vec<u8>);

impl TiffBuilder {
    pub(crate) fn with_header() -> Self {
        Self(vec![b'I', b'I', 42, 0, 8, 0, 0, 0])
    }

    /// Writes a directory at the end and gives its offset. Values that don't fit in a tag go
    /// straight after it.
    pub(crate) fn dir(&mut self, tags: &[RawTag]) -> u32 {
        let at = self.0.len() as u32;
        let data = at + 2 + tags.len() as u32 * 12 + 4;
        self.0.extend((tags.len() as u16).to_le_bytes());
        let mut extra: Vec<u8> = Vec::new();
        for x in tags {
            self.0.extend(x.id.to_le_bytes());
            self.0.extend(x.typ.to_le_bytes());
            self.0.extend(x.count.to_le_bytes());
            if x.data.len() <= 4 {
                let mut v = [0u8; 4];
                v[..x.data.len()].copy_from_slice(&x.data);
                self.0.extend(v);
            } else {
                self.0.extend((data + extra.len() as u32).to_le_bytes());
                extra.extend(&x.data);
            }
        }
        self.0.extend(0u32.to_le_bytes());
        self.0.extend(extra);
        at
    }

    pub(crate) fn put32(&mut self, at: usize, v: u32) {
        self.0[at..at + 4].copy_from_slice(&v.to_le_bytes());
    }
}

pub(crate) fn u32le(v: u32) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

pub(crate) fn u16le(v: u16) -> Vec<u8> {
    v.to_le_bytes().to_vec()
}

pub(crate) fn rat(pairs: &[u32]) -> Vec<u8> {
    pairs.iter().flat_map(|p| p.to_le_bytes()).collect()
}

pub(crate) fn ascii(s: &str) -> Vec<u8> {
    let mut v = s.as_bytes().to_vec();
    v.push(0);
    v
}

/// A first directory pointing at EXIF and GPS directories.
/// A TIFF with camera, lens, time, exposure and position tags, as a camera writes them.
pub fn sample_tiff() -> Vec<u8> {
    let mut t = TiffBuilder::with_header();
    // The sizes of the first directory are known, so the others can follow it.
    let (mk, md) = (ascii("TestCam"), ascii("Model X"));
    let first = [
        rt(tag::MAKE, 2, mk.len() as u32, mk),
        rt(tag::MODEL, 2, md.len() as u32, md),
        rt(tag::ORIENTATION, 3, 1, u16le(6)),
        rt(tag::EXIF_IFD, 4, 1, u32le(0)),
        rt(tag::GPS_IFD, 4, 1, u32le(0)),
    ];
    let first_at = t.dir(&first) as usize;
    let exif_at = t.0.len() as u32;
    let (date, off, lens) = (ascii("2023:04:12 15:30:45"), ascii("+02:00"), ascii("50mm f/1.8"));
    t.dir(&[
        rt(tag::EXPOSURE, 5, 1, rat(&[1, 250])),
        rt(tag::F_NUMBER, 5, 1, rat(&[18, 10])),
        rt(tag::ISO, 3, 1, u16le(400)),
        rt(tag::DATE_ORIGINAL, 2, date.len() as u32, date),
        rt(tag::OFFSET_ORIG, 2, off.len() as u32, off),
        rt(tag::FOCAL, 5, 1, rat(&[50, 1])),
        rt(tag::PIXEL_X, 4, 1, u32le(6000)),
        rt(tag::PIXEL_Y, 4, 1, u32le(4000)),
        rt(tag::LENS, 2, lens.len() as u32, lens),
    ]);
    let gps_at = t.0.len() as u32;
    t.dir(&[
        rt(1, 2, 2, b"S\x00"),
        rt(2, 5, 3, rat(&[33, 1, 51, 1, 0, 1])),
        rt(3, 2, 2, b"E\x00"),
        rt(4, 5, 3, rat(&[151, 1, 12, 1, 36, 1])),
        rt(5, 1, 1, [0]),
        rt(6, 5, 1, rat(&[58, 1])),
    ]);
    // Point the first directory at the others (entries 3 and 4).
    t.put32(first_at + 2 + 3 * 12 + 8, exif_at);
    t.put32(first_at + 2 + 4 * 12 + 8, gps_at);
    t.0
}

/// A JPEG with the parts a reader walks (a segment of the application's, a comment, the frame, the
/// scan and the end) and nothing a decoder would need. The comment grows with the picture.
/// A JPEG of the given size.
pub fn small_jpeg(w: u16, h: u16) -> Vec<u8> {
    let mut b = vec![0xFF, 0xD8, 0xFF, 0xE0, 0, 16];
    b.extend(b"JFIF\0\x01\x01\0\0\x01\0\x01\0\0");
    let pad = usize::from(w) * usize::from(h) / 8 + 8;
    b.extend([0xFF, 0xFE]);
    b.extend(((pad + 2) as u16).to_be_bytes());
    b.extend(vec![b'x'; pad]);
    b.extend([0xFF, 0xC0, 0, 11, 8]);
    b.extend(h.to_be_bytes());
    b.extend(w.to_be_bytes());
    b.extend([1, 1, 0x11, 0]);
    b.extend([0xFF, 0xDA, 0, 8, 1, 1, 0, 0, 63, 0]);
    // The picture's data, with a stuffed byte in it.
    b.extend([0x12, 0x34, 0xFF, 0x00, 0x56]);
    b.extend([0xFF, 0xD9]);
    b
}

/// A PNG of the given size and kind of pixel, with only the parts a reader needs.
/// A PNG of the given size.
pub fn small_png(w: u32, h: u32) -> Vec<u8> {
    let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut chunk = |typ: &[u8], data: &[u8]| {
        b.extend((data.len() as u32).to_be_bytes());
        let both = [typ, data].concat();
        b.extend(&both);
        b.extend(crc32(&both).to_be_bytes());
    };
    let mut ihdr = w.to_be_bytes().to_vec();
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 6, 0, 0, 0]);
    chunk(b"IHDR", &ihdr);
    chunk(b"IEND", &[]);
    b
}
