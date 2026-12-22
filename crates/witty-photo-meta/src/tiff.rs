// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! Walking a TIFF structure, with a bounds check on every access.

use crate::Error;

/// Whether the bytes start a TIFF structure.
pub(crate) fn is_tiff_header(b: &[u8]) -> bool {
    b.len() >= 8 && ((b[0] == b'I' && b[1] == b'I' && b[2] == 42 && b[3] == 0) || (b[0] == b'M' && b[1] == b'M' && b[2] == 0 && b[3] == 42))
}

/// A directory has at most this many tags; real files have far fewer.
pub(crate) const MAX_TAGS: u16 = 1024;

/// What a directory's tags are read up to. A tag can claim a value the size of the whole file,
/// and a directory can hold a thousand of them, so reading each one in full is many minutes in a
/// crafted file. No real file has longer ones.
pub(crate) const MAX_TAG_TEXT: usize = 4 << 10;
pub(crate) const MAX_TAG_LIST: usize = 64;

/// A tag's number.
pub(crate) mod tag {
    pub const WIDTH: u16 = 0x0100;
    pub const HEIGHT: u16 = 0x0101;
    pub const COMPRESSION: u16 = 0x0103;
    pub const MAKE: u16 = 0x010F;
    pub const MODEL: u16 = 0x0110;
    pub const STRIP_OFFSETS: u16 = 0x0111;
    pub const ORIENTATION: u16 = 0x0112;
    pub const STRIP_SIZES: u16 = 0x0117;
    pub const DATE_TIME: u16 = 0x0132;
    pub const SUB_IFDS: u16 = 0x014A;
    pub const THUMB_OFFSET: u16 = 0x0201;
    pub const THUMB_SIZE: u16 = 0x0202;
    pub const EXPOSURE: u16 = 0x829A;
    pub const F_NUMBER: u16 = 0x829D;
    pub const EXIF_IFD: u16 = 0x8769;
    pub const GPS_IFD: u16 = 0x8825;
    pub const ISO: u16 = 0x8827;
    pub const DATE_ORIGINAL: u16 = 0x9003;
    pub const DATE_DIGITAL: u16 = 0x9004;
    pub const OFFSET_ORIG: u16 = 0x9011;
    pub const FOCAL: u16 = 0x920A;
    pub const PIXEL_X: u16 = 0xA002;
    pub const PIXEL_Y: u16 = 0xA003;
    pub const LENS: u16 = 0xA434;
}

/// One entry of a directory.
#[derive(Debug, Clone, Copy)]
pub(crate) struct TagEntry {
    pub id: u16,
    pub typ: u16,
    pub count: u32,
    /// Where the entry's 4-byte value field is.
    pub at: i64,
}

/// A fraction, as stored.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Rational {
    pub num: i64,
    pub den: i64,
}

impl Rational {
    pub fn float(self) -> f64 {
        if self.den == 0 { 0.0 } else { self.num as f64 / self.den as f64 }
    }
}

/// Reads a TIFF structure.
pub(crate) struct Reader<'a> {
    b: &'a [u8],
    big: bool,
}

fn type_size(typ: u16) -> Option<i64> {
    Some(match typ {
        1 | 2 | 6 | 7 => 1,
        3 | 8 => 2,
        4 | 9 | 11 => 4,
        5 | 10 | 12 => 8,
        _ => return None,
    })
}

impl<'a> Reader<'a> {
    pub fn new(b: &'a [u8]) -> Result<Self, Error> {
        if !is_tiff_header(b) {
            return Err(Error::NoExif);
        }
        Ok(Self { b, big: b[0] == b'M' })
    }

    fn len(&self) -> i64 {
        self.b.len() as i64
    }

    fn at(&self, at: i64, n: i64) -> Option<&'a [u8]> {
        if at < 0 || at + n > self.len() { None } else { Some(&self.b[at as usize..(at + n) as usize]) }
    }

    pub fn u16(&self, at: i64) -> Option<u16> {
        self.at(at, 2).map(|v| self.u16_of(v))
    }

    pub fn u32(&self, at: i64) -> Option<u32> {
        self.at(at, 4).map(|v| self.u32_of(v))
    }

    fn u16_of(&self, v: &[u8]) -> u16 {
        let a = [v[0], v[1]];
        if self.big { u16::from_be_bytes(a) } else { u16::from_le_bytes(a) }
    }

    fn u32_of(&self, v: &[u8]) -> u32 {
        let a = [v[0], v[1], v[2], v[3]];
        if self.big { u32::from_be_bytes(a) } else { u32::from_le_bytes(a) }
    }

    /// A directory's tags, and where the next directory is (0 for none). `None` when there is no
    /// directory there at all.
    pub fn ifd(&self, at: i64) -> Option<(Vec<TagEntry>, i64)> {
        let n = self.u16(at)?;
        if n > MAX_TAGS {
            return None;
        }
        let mut out = Vec::with_capacity(n as usize);
        for i in 0..i64::from(n) {
            let e = at + 2 + i * 12;
            let (Some(id), Some(typ), Some(count)) = (self.u16(e), self.u16(e + 2), self.u32(e + 4)) else {
                return Some((out, 0));
            };
            out.push(TagEntry { id, typ, count, at: e + 8 });
        }
        let next = self.u32(at + 2 + i64::from(n) * 12).unwrap_or(0);
        Some((out, i64::from(next)))
    }

    /// The bytes of a tag's value, inline or at its offset.
    pub fn value(&self, e: TagEntry) -> Option<&'a [u8]> {
        let size = type_size(e.typ)?;
        if i64::from(e.count) > self.len() {
            return None;
        }
        let n = size * i64::from(e.count);
        if n > self.len() {
            return None;
        }
        if n <= 4 {
            return self.at(e.at, n);
        }
        let off = self.u32(e.at)?;
        self.at(i64::from(off), n)
    }

    /// A text tag, without what isn't text.
    pub fn str(&self, e: TagEntry) -> String {
        let Some(mut v) = self.value(e) else { return String::new() };
        if e.typ != 2 && e.typ != 7 {
            return String::new();
        }
        if v.len() > MAX_TAG_TEXT {
            v = &v[..MAX_TAG_TEXT];
        }
        if let Some(i) = v.iter().position(|&c| c == 0) {
            v = &v[..i];
        }
        // Bytes that aren't valid UTF-8 are dropped.
        let mut s = String::new();
        for chunk in v.utf8_chunks() {
            s.push_str(chunk.valid());
        }
        s.trim().to_owned()
    }

    /// A tag's first values, up to a limit.
    pub fn ints(&self, e: TagEntry) -> Vec<u32> {
        let Some(v) = self.value(e) else { return vec![] };
        match e.typ {
            1 | 7 => v.iter().take(MAX_TAG_LIST).map(|&b| u32::from(b)).collect(),
            3 => v.as_chunks::<2>().0.iter().take(MAX_TAG_LIST).map(|c| u32::from(self.u16_of(c))).collect(),
            4 => v.as_chunks::<4>().0.iter().take(MAX_TAG_LIST).map(|c| self.u32_of(c)).collect(),
            _ => vec![],
        }
    }

    /// A tag's first value, without decoding the rest.
    pub fn int1(&self, e: TagEntry) -> i64 {
        let v = self.value(e).unwrap_or(&[]);
        let n = match e.typ {
            1 | 7 if !v.is_empty() => u32::from(v[0]),
            3 if v.len() >= 2 => u32::from(self.u16_of(v)),
            4 if v.len() >= 4 => self.u32_of(v),
            _ => 0,
        };
        if n <= i32::MAX as u32 { i64::from(n) } else { 0 }
    }

    /// A tag's fractions, up to a limit.
    pub fn rationals(&self, e: TagEntry) -> Vec<Rational> {
        let Some(v) = self.value(e) else { return vec![] };
        if e.typ != 5 && e.typ != 10 {
            return vec![];
        }
        v.as_chunks::<8>()
            .0
            .iter()
            .take(MAX_TAG_LIST)
            .map(|c| {
                let (a, b) = (self.u32_of(&c[..4]), self.u32_of(&c[4..]));
                if e.typ == 5 {
                    Rational { num: i64::from(a), den: i64::from(b) }
                } else {
                    Rational { num: i64::from(a as i32), den: i64::from(b as i32) }
                }
            })
            .collect()
    }
}
