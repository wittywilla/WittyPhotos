// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! When a picture was taken. In this order: what the picture itself says (EXIF, XMP, a video's own
//! time), a date in its file's name, one in a folder's name, the file's own modified time, else
//! unknown. The day a library was scanned is never a picture's date.

use crate::clock::clock_seconds;
use crate::names::{date_from_name, is_year};

/// How much of a date is known. The order is from vague to exact.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Precision {
    /// Only the year.
    Year,
    /// The year and the month.
    Month,
    /// The day.
    #[default]
    Day,
}

impl Precision {
    /// What the pages are told of a date that isn't exact.
    pub fn word(self) -> Option<&'static str> {
        match self {
            Self::Year => Some("year"),
            Self::Month => Some("month"),
            Self::Day => None,
        }
    }
}

/// The date a picture's own bytes give, as `2019-07-04T15:30:00`: its EXIF, else its XMP, else a
/// video's creation time. `tail` is the end of a video, where its time may be; else empty.
pub fn in_bytes(head: &[u8], tail: &[u8]) -> Option<String> {
    let exif = crate::parse(head)
        .ok()
        .and_then(|i| i.taken)
        .map(|t| format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second));
    exif.filter(|c| real(c)).or_else(|| in_xmp(head)).or_else(|| in_video(head, tail))
}

/// Whether a clock reads a day there was, in a year a picture can be from.
fn real(clock: &str) -> bool {
    clock.get(..4).and_then(|y| y.parse().ok()).is_some_and(is_year) && date_from_name(clock).is_some()
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

/// XMP is text inside the file, as an attribute or an element.
fn in_xmp(head: &[u8]) -> Option<String> {
    ["exif:DateTimeOriginal", "photoshop:DateCreated", "xmp:CreateDate"].iter().find_map(|tag| {
        let at = find(head, tag.as_bytes())? + tag.len();
        let rest = &head[at..head.len().min(at + 40)];
        let from = rest.iter().position(u8::is_ascii_digit)?;
        if !rest[..from].iter().all(|c| b"=\"'> \t\r\n".contains(c)) {
            return None;
        }
        let text: String = rest[from..].iter().take(19).take_while(|c| b"0123456789-:T".contains(c)).map(|&c| char::from(c)).collect();
        let clock = match text.len() {
            10 => format!("{text}T00:00:00"),
            16 => format!("{text}:00"),
            19 => text,
            _ => return None,
        };
        (real(&clock) && clock_seconds(&clock).is_some()).then_some(clock)
    })
}

/// The creation time in an MP4 or MOV file's movie header: seconds since 1904.
fn in_video(head: &[u8], tail: &[u8]) -> Option<String> {
    if !matches!(head.get(4..8), Some(b"ftyp" | b"moov" | b"mdat" | b"wide")) {
        return None;
    }
    [head, tail].iter().find_map(|b| {
        let at = find(b, b"mvhd")? + 4;
        let n = if *b.get(at)? == 1 {
            u64::from_be_bytes(b.get(at + 4..at + 12)?.try_into().ok()?)
        } else {
            u64::from(u32::from_be_bytes(b.get(at + 4..at + 8)?.try_into().ok()?))
        };
        // 0 is not set.
        let unix = i64::try_from(n).ok().filter(|&n| n > 0)?.checked_sub(2_082_844_800)?;
        let (days, s) = (unix.div_euclid(86_400), unix.rem_euclid(86_400));
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
        let y = yoe + era * 400 + i64::from(m <= 2);
        let clock = format!("{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
        real(&clock).then_some(clock)
    })
}

/// The date the names of the folders give, nearest first: a day, a month or a year, as the first
/// moment of it and how much is known.
pub fn in_folders(folder: &str) -> Option<(i64, Precision)> {
    let parts: Vec<&str> = folder.split(['/', '\\']).collect();
    let at = |y: u32, m: u32| clock_seconds(&format!("{y:04}-{m:02}-01T00:00:00"));
    (0..parts.len()).rev().find_map(|i| {
        let part = parts[i];
        if let Some(t) = date_from_name(part).and_then(|c| clock_seconds(&c)) {
            return Some((t, Precision::Day));
        }
        // A folder that is only a month, inside one that names the year.
        let only_month = (part.len() == 2).then(|| part.parse::<u32>().ok()).flatten().filter(|m| (1..=12).contains(m));
        if let (Some(m), Some((y, None))) = (only_month, i.checked_sub(1).and_then(|up| year_in(parts[up]))) {
            return Some((at(y, m)?, Precision::Month));
        }
        match year_in(part)? {
            (y, Some(m)) => Some((at(y, m)?, Precision::Month)),
            (y, None) => Some((at(y, 1)?, Precision::Year)),
        }
    })
}

/// A year that stands alone in a name, with the month after it when there is one.
fn year_in(name: &str) -> Option<(u32, Option<u32>)> {
    let words: Vec<&str> = name.split(|c: char| !c.is_alphanumeric()).collect();
    let number = |w: &str, len: usize| (w.len() == len && w.bytes().all(|b| b.is_ascii_digit())).then(|| w.parse::<u32>().ok()).flatten();
    words.iter().enumerate().find_map(|(i, w)| {
        let y = number(w, 4).filter(|&y| is_year(y))?;
        let m = words.get(i + 1).and_then(|w| number(w, 2)).filter(|m| (1..=12).contains(m));
        Some((y, m))
    })
}

/// The date of a picture whose own bytes give none: its name, its folders, its modified time.
/// `taken` is 0 when nothing says.
pub fn outside(file_name: &str, folder: &str, modified: Option<i64>) -> (i64, Precision) {
    date_from_name(file_name)
        .and_then(|c| clock_seconds(&c))
        .map(|t| (t, Precision::Day))
        .or_else(|| in_folders(folder))
        .or_else(|| modified.map(|t| (t, Precision::Day)))
        .unwrap_or((0, Precision::Day))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(c: &str) -> i64 {
        clock_seconds(c).unwrap()
    }

    #[test]
    fn name_then_folder_then_modified_then_unknown() {
        let modified = Some(t("2024-05-05T10:00:00"));
        assert_eq!(outside("IMG_20230412_153045.jpg", "2001", modified), (t("2023-04-12T15:30:45"), Precision::Day));
        assert_eq!(outside("a.jpg", "2001/Summer", modified), (t("2001-01-01T00:00:00"), Precision::Year));
        assert_eq!(outside("a.jpg", "", modified), (t("2024-05-05T10:00:00"), Precision::Day));
        assert_eq!(outside("a.jpg", "Trip", None), (0, Precision::Day));
    }

    #[test]
    fn a_folder_gives_what_it_names_and_no_more() {
        assert_eq!(in_folders("2019-07 Coast"), Some((t("2019-07-01T00:00:00"), Precision::Month)));
        assert_eq!(in_folders("2019/07"), Some((t("2019-07-01T00:00:00"), Precision::Month)));
        assert_eq!(in_folders("1999/2019-07-04"), Some((t("2019-07-04T00:00:00"), Precision::Day)));
        assert_eq!(in_folders("Holiday 1888"), Some((t("1888-01-01T00:00:00"), Precision::Year)));
        for none in ["", "07", "1825", "2999", "Canon 2000D", "12345", "2019x"] {
            assert_eq!(in_folders(none), None, "{none}");
        }
    }

    #[test]
    fn a_name_needs_a_real_date() {
        for bad in ["18250101.jpg", "29990101.jpg", "2023-02-30.jpg", "IMG_1234.jpg"] {
            assert_eq!(outside(bad, "", None).0, 0, "{bad}");
        }
        assert_eq!(outside("1826-06-01.jpg", "", None).0, t("1826-06-01T00:00:00"));
    }

    #[test]
    fn the_pictures_own_date_is_read_from_exif_xmp_and_video() {
        let xmp = b"\xff\xd8 <x photoshop:DateCreated=\"2012-09-16\">";
        assert_eq!(in_bytes(xmp, &[]).as_deref(), Some("2012-09-16T00:00:00"));
        let element = b"<xmp:CreateDate>2004-06-04T12:30:05+02:00</xmp:CreateDate>";
        assert_eq!(in_bytes(element, &[]).as_deref(), Some("2004-06-04T12:30:05"));
        let mut mp4 = b"\0\0\0\x18ftypisom".to_vec();
        let mut end = b"mvhd\0\0\0\0".to_vec();
        end.extend(u32::try_from(t("2021-03-10T09:00:00") + 2_082_844_800).unwrap().to_be_bytes());
        assert_eq!(in_bytes(&mp4, &end).as_deref(), Some("2021-03-10T09:00:00"));
        mp4.extend(b"mvhd\0\0\0\0\0\0\0\0");
        assert_eq!(in_bytes(&mp4, &[]), None, "a time that isn't set");
        assert_eq!(in_bytes(b"nothing here", &[]), None);
    }
}
