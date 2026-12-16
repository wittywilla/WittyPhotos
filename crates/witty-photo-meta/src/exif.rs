// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! EXIF: finding the TIFF block a photo keeps it in, and reading its tags.

use crate::tiff::{Rational, Reader, TagEntry, is_tiff_header, tag};
use crate::{Error, HEAD_LIMIT, read_head};
use std::path::Path;

/// When a picture was taken, as the camera wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taken {
    /// The year, 0 to 9999.
    pub year: i32,
    /// 1 to 12.
    pub month: u8,
    /// 1 to 31.
    pub day: u8,
    /// 0 to 23.
    pub hour: u8,
    /// 0 to 59.
    pub minute: u8,
    /// 0 to 59.
    pub second: u8,
    /// The seconds east of UTC the camera said it was in, when it said.
    pub offset: Option<i32>,
}

impl Taken {
    /// Seconds since 1970 in UTC. Without an offset the clock is taken as UTC.
    pub fn unix(&self) -> i64 {
        // Days from the civil date (the algorithm of Howard Hinnant), for any year.
        let y = i64::from(self.year) - i64::from(self.month <= 2);
        let era = y.div_euclid(400);
        let yoe = y.rem_euclid(400);
        let m = i64::from(self.month);
        let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + i64::from(self.day) - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        let days = era * 146_097 + doe - 719_468;
        days * 86_400 + i64::from(self.hour) * 3600 + i64::from(self.minute) * 60 + i64::from(self.second)
            - i64::from(self.offset.unwrap_or(0))
    }
}

/// What a photo's EXIF says. Empty values mean the file did not say.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Info {
    /// When the picture was taken, local to the camera unless it said its UTC offset.
    pub taken: Option<Taken>,
    /// `taken` carries a real UTC offset (OffsetTimeOriginal).
    pub has_offset: bool,
    /// The camera's maker.
    pub make: String,
    /// The camera's model.
    pub model: String,
    /// The lens.
    pub lens: String,
    /// The f-number, 0 when not said.
    pub f_number: f64,
    /// The shutter time: "1/250" or "2.5".
    pub exposure: String,
    /// The film speed, 0 when not said.
    pub iso: u32,
    /// The focal length in millimetres, 0 when not said.
    pub focal_mm: f64,
    /// 1 to 8; 0 when not set.
    pub orientation: u8,
    /// As stored, before the orientation.
    pub width: u32,
    /// As stored, before the orientation.
    pub height: u32,
    /// There is a position.
    pub has_gps: bool,
    /// Degrees north.
    pub lat: f64,
    /// Degrees east.
    pub lon: f64,
    /// Metres above the sea.
    pub alt: f64,
}

/// Reads the EXIF of a photo, whatever its container.
pub fn read_file(path: &Path) -> Result<Info, Error> {
    if path.as_os_str().is_empty() {
        return Err(Error::NoPath);
    }
    parse(&read_head(path, HEAD_LIMIT)?)
}

/// Reads EXIF from the first bytes of a file.
pub fn parse(b: &[u8]) -> Result<Info, Error> {
    match find_tiff(b) {
        Some(tiff) => parse_tiff(tiff),
        None => Err(Error::NoExif),
    }
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// Locates the TIFF structure that holds the EXIF tags.
fn find_tiff(b: &[u8]) -> Option<&[u8]> {
    if b.len() < 12 {
        return None;
    }
    if b[0] == 0xFF && b[1] == 0xD8 {
        return jpeg_exif(b);
    }
    if is_tiff_header(b) {
        return Some(b);
    }
    if b.starts_with(b"\x89PNG\r\n\x1a\n") {
        return png_exif(b);
    }
    if b.starts_with(b"RIFF") && &b[8..12] == b"WEBP" {
        return webp_exif(b);
    }
    if b.starts_with(b"FUJIFILMCCD-RAW") {
        // RAF: the EXIF is in the JPEG preview at the offset in the header.
        if b.len() < 92 {
            return None;
        }
        // Only ever a JPEG, so nothing here calls itself: a header pointing at itself would run
        // the stack out, and that ends the whole program, not just this file.
        let off = u64::from(u32::from_be_bytes([b[84], b[85], b[86], b[87]]));
        if off < 92 || off + 2 > b.len() as u64 || b[off as usize] != 0xFF || b[off as usize + 1] != 0xD8 {
            return None;
        }
        return jpeg_exif(&b[off as usize..]);
    }
    // HEIC, AVIF, CR3 and other box formats: the marker that starts the block.
    let marker = b"Exif\x00\x00";
    let mut from = 0;
    while from <= b.len() {
        let Some(i) = find(&b[from..], marker) else { break };
        let at = from + i + marker.len();
        if at + 8 <= b.len() && is_tiff_header(&b[at..]) {
            return Some(&b[at..]);
        }
        from = at;
    }
    // CR3 stores a bare TIFF in a box.
    if b.len() > 12 && &b[4..8] == b"ftyp" {
        for sig in [&b"II*\x00"[..], &b"MM\x00*"[..]] {
            if let Some(i) = find(b, sig) {
                return Some(&b[i..]);
            }
        }
    }
    None
}

fn jpeg_exif(b: &[u8]) -> Option<&[u8]> {
    let mut i = 2;
    while i + 4 <= b.len() {
        if b[i] != 0xFF {
            return None;
        }
        let m = b[i + 1];
        if m == 0xFF {
            // Padding.
            i += 1;
            continue;
        }
        if m == 0xDA || m == 0xD9 {
            return None;
        }
        if (0xD0..=0xD8).contains(&m) {
            i += 2;
            continue;
        }
        let l = usize::from(u16::from_be_bytes([b[i + 2], b[i + 3]]));
        if l < 2 || i + 2 + l > b.len() {
            return None;
        }
        let seg = &b[i + 4..i + 2 + l];
        if m == 0xE1 && seg.starts_with(b"Exif\x00\x00") && is_tiff_header(&seg[6..]) {
            return Some(&seg[6..]);
        }
        i += 2 + l;
    }
    None
}

fn png_exif(b: &[u8]) -> Option<&[u8]> {
    let mut i: u64 = 8;
    let len = b.len() as u64;
    while i + 12 <= len {
        let at = i as usize;
        let l = u64::from(u32::from_be_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]));
        let typ = &b[at + 4..at + 8];
        let end = i + 8 + l;
        if end > len {
            return None;
        }
        let body = &b[at + 8..end as usize];
        if typ == b"eXIf" && is_tiff_header(body) {
            return Some(body);
        }
        if typ == b"IDAT" || typ == b"IEND" {
            // EXIF after the picture data is out of reach here.
            return None;
        }
        i = end + 4;
    }
    None
}

fn webp_exif(b: &[u8]) -> Option<&[u8]> {
    let mut i: u64 = 12;
    let len = b.len() as u64;
    while i + 8 <= len {
        let at = i as usize;
        let l = u64::from(u32::from_le_bytes([b[at + 4], b[at + 5], b[at + 6], b[at + 7]]));
        let end = i + 8 + l;
        if end > len {
            return None;
        }
        if &b[at..at + 4] == b"EXIF" {
            let seg = &b[at + 8..end as usize];
            let seg = seg.strip_prefix(b"Exif\x00\x00").unwrap_or(seg);
            return is_tiff_header(seg).then_some(seg);
        }
        i = end + (l & 1);
    }
    None
}

fn parse_tiff(b: &[u8]) -> Result<Info, Error> {
    let r = Reader::new(b)?;
    let first = r.u32(4).unwrap_or(0);
    let Some((tags, _)) = r.ifd(i64::from(first)) else { return Err(Error::NoExif) };
    let mut info = Info::default();
    let (mut exif_at, mut gps_at) = (0, 0);
    let mut date_time = String::new();
    for e in tags {
        match e.id {
            tag::MAKE => info.make = r.str(e),
            tag::MODEL => info.model = r.str(e),
            tag::ORIENTATION => {
                let o = r.int1(e);
                if (1..=8).contains(&o) {
                    info.orientation = o as u8;
                }
            }
            tag::DATE_TIME => date_time = r.str(e),
            tag::WIDTH => info.width = r.int1(e) as u32,
            tag::HEIGHT => info.height = r.int1(e) as u32,
            tag::EXIF_IFD => exif_at = r.int1(e),
            tag::GPS_IFD => gps_at = r.int1(e),
            _ => {}
        }
    }
    let (mut original, mut digitized, mut offset) = (String::new(), String::new(), String::new());
    if exif_at > 0 {
        let sub = r.ifd(exif_at).map(|(t, _)| t).unwrap_or_default();
        for e in sub {
            let first_fraction = || r.rationals(e).first().copied();
            match e.id {
                tag::DATE_ORIGINAL => original = r.str(e),
                tag::DATE_DIGITAL => digitized = r.str(e),
                tag::OFFSET_ORIG => offset = r.str(e),
                tag::EXPOSURE => {
                    if let Some(v) = first_fraction() {
                        info.exposure = exposure_text(v);
                    }
                }
                tag::F_NUMBER => {
                    if let Some(v) = first_fraction() {
                        info.f_number = v.float();
                    }
                }
                tag::ISO => info.iso = r.int1(e) as u32,
                tag::FOCAL => {
                    if let Some(v) = first_fraction() {
                        info.focal_mm = v.float();
                    }
                }
                tag::PIXEL_X => info.width = r.int1(e) as u32,
                tag::PIXEL_Y => info.height = r.int1(e) as u32,
                tag::LENS => info.lens = r.str(e),
                _ => {}
            }
        }
    }
    for d in [&original, &digitized, &date_time] {
        if let Some(t) = parse_exif_time(d, &offset) {
            info.taken = Some(t);
            info.has_offset = !offset.is_empty() && *d == original;
            break;
        }
    }
    if gps_at > 0 {
        gps(&r, gps_at, &mut info);
    }
    Ok(info)
}

fn gps(r: &Reader, at: i64, info: &mut Info) {
    let tags: Vec<TagEntry> = r.ifd(at).map(|(t, _)| t).unwrap_or_default();
    let (mut lat_ref, mut lon_ref) = (String::new(), String::new());
    let (mut lat, mut lon) = (vec![], vec![]);
    let mut alt_below = false;
    let mut alt = 0.0;
    for e in tags {
        match e.id {
            1 => lat_ref = r.str(e),
            2 => lat = r.rationals(e),
            3 => lon_ref = r.str(e),
            4 => lon = r.rationals(e),
            5 => alt_below = r.int1(e) == 1,
            6 => {
                if let Some(v) = r.rationals(e).first() {
                    alt = v.float();
                }
            }
            _ => {}
        }
    }
    let (Some(mut la), Some(mut lo)) = (degrees(&lat), degrees(&lon)) else { return };
    if lat_ref.eq_ignore_ascii_case("S") {
        la = -la;
    }
    if lon_ref.eq_ignore_ascii_case("W") {
        lo = -lo;
    }
    // Cameras without a fix write 0,0 or values that are off the planet.
    if la.abs() > 90.0 || lo.abs() > 180.0 || (la == 0.0 && lo == 0.0) {
        return;
    }
    if alt_below {
        alt = -alt;
    }
    info.has_gps = true;
    (info.lat, info.lon, info.alt) = (la, lo, alt);
}

/// Degrees, minutes and seconds as degrees.
fn degrees(v: &[Rational]) -> Option<f64> {
    let mut d = v.first()?.float();
    if let Some(m) = v.get(1) {
        d += m.float() / 60.0;
    }
    if let Some(s) = v.get(2) {
        d += s.float() / 3600.0;
    }
    d.is_finite().then_some(d)
}

fn exposure_text(x: Rational) -> String {
    if x.num <= 0 || x.den <= 0 {
        return String::new();
    }
    if x.num >= x.den {
        let s = format!("{:.1}", x.num as f64 / x.den as f64);
        return s.trim_end_matches('0').trim_end_matches('.').to_owned();
    }
    format!("1/{}", (x.den as f64 / x.num as f64).round() as i64)
}

fn digits(b: &[u8]) -> Option<i32> {
    if b.is_empty() || !b.iter().all(u8::is_ascii_digit) {
        return None;
    }
    b.iter().try_fold(0i32, |n, d| Some(n * 10 + i32::from(d - b'0')))
}

fn days_in(year: i32, month: u8) -> u8 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Reads "2006:01:02 15:04:05" (or with dashes in the date), with an offset like "+02:00".
fn parse_exif_time(s: &str, offset: &str) -> Option<Taken> {
    let s = s.trim().as_bytes();
    if s.len() < 19 || s.starts_with(b"0000") {
        return None;
    }
    let s = &s[..19];
    let sep = |a: u8, b: u8| s[4] == a && s[7] == a && s[10] == b' ' && s[13] == b && s[16] == b;
    // The date's separator is a colon or a dash; the clock's is always a colon.
    if !sep(b':', b':') && !sep(b'-', b':') {
        return None;
    }
    let (year, month, day) = (digits(&s[..4])?, digits(&s[5..7])?, digits(&s[8..10])?);
    let (hour, minute, second) = (digits(&s[11..13])?, digits(&s[14..16])?, digits(&s[17..19])?);
    if !(1..=12).contains(&month) || day < 1 || day > i32::from(days_in(year, month as u8)) || hour > 23 || minute > 59 || second > 59 {
        return None;
    }
    Some(Taken {
        year,
        month: month as u8,
        day: day as u8,
        hour: hour as u8,
        minute: minute as u8,
        second: second as u8,
        offset: zone(offset.trim()),
    })
}

/// "+02:00" as seconds east of UTC; anything else is no offset.
fn zone(s: &str) -> Option<i32> {
    let b = s.as_bytes();
    if b.len() != 6 || b[3] != b':' {
        return None;
    }
    let sign = match b[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let (h, m) = (digits(&b[1..3])?, digits(&b[4..6])?);
    if h > 24 || m > 60 {
        return None;
    }
    Some(sign * (h * 60 + m) * 60)
}
