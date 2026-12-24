// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! Dates and live photos read from file names. Cameras and phones put the date in the name
//! (`IMG_20230412_153045`, `2023-04-12 15.30.45`, `Screenshot_20230412-153045`), which is what
//! says when a picture was taken when it has no EXIF. A phone's live photo is a picture with a
//! short clip saved beside it.

/// The clock a name says, as `2023-04-12T15:30:45` (a date alone is midnight): the form the scan
/// keeps in `taken`. None when the name holds no date.
pub fn date_from_name(name: &str) -> Option<String> {
    let b = name.as_bytes();
    (0..b.len()).filter(|&s| s == 0 || !b[s - 1].is_ascii_digit()).find_map(|s| date_at(b, s))
}

/// Reads `year [sep] month [sep] day [[sep] hh [sep] mm [sep] ss]` at `s`, which has to be followed by
/// something that is not a digit.
fn date_at(b: &[u8], s: usize) -> Option<String> {
    let digits = |from: usize, n: usize| -> Option<u32> {
        let d = b.get(from..from + n)?;
        d.iter().all(u8::is_ascii_digit).then(|| d.iter().fold(0, |a, c| a * 10 + u32::from(c - b'0')))
    };
    // An optional separator, which is never a digit, so there is only one way to read it.
    let sep = |at: usize, set: &[u8]| usize::from(b.get(at).is_some_and(|c| set.contains(c)));
    let ends = |at: usize| b.get(at).is_none_or(|c| !c.is_ascii_digit());
    let year = digits(s, 4).filter(|y| is_year(*y))?;
    let mut at = s + 4;
    at += sep(at, b"-_.");
    let month = digits(at, 2).filter(|m| (1..=12).contains(m))?;
    at += 2;
    at += sep(at, b"-_.");
    let day = digits(at, 2).filter(|&d| d >= 1 && d <= days_in(year, month))?;
    at += 2;
    // The time, when it is all there and ends the number; otherwise the date alone.
    let mut t = at + sep(at, b"-_. T");
    let time = digits(t, 2).filter(|h| *h < 24).and_then(|h| {
        t += 2 + sep(t + 2, b"-_.:");
        let m = digits(t, 2).filter(|m| *m < 60)?;
        t += 2 + sep(t + 2, b"-_.:");
        let s = digits(t, 2).filter(|s| *s < 60)?;
        ends(t + 2).then_some((h, m, s))
    });
    let (h, m, sec) = match time {
        Some(x) => x,
        None if ends(at) => (0, 0, 0),
        None => return None,
    };
    Some(format!("{year:04}-{month:02}-{day:02}T{h:02}:{m:02}:{sec:02}"))
}

/// The first year a photograph can be from.
pub const FIRST_YEAR: u32 = 1826;

/// Whether a picture can be from this year: from the first photograph to next year.
pub fn is_year(y: u32) -> bool {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    y >= FIRST_YEAR && i64::from(y) <= crate::clock::year_month(now.max(1)) / 100 + 1
}

fn days_in(year: u32, month: u32) -> u32 {
    match month {
        2 if year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400)) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// A short clip beside a picture is its motion: a phone's live photo.
pub fn is_motion_name(name: &str) -> bool {
    let ext = name.rsplit_once('.').map_or("", |(_, e)| e);
    ["mov", "mp4", "m4v"].iter().any(|e| ext.eq_ignore_ascii_case(e))
}
