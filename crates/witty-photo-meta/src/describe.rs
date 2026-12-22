// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What a picture says about itself, as a library keeps it: from its bytes, or straight from a file with no
//! library or scan at all.

use crate::clock::clock_seconds;
use crate::names::date_from_name;
use crate::timeline::Entry;
use crate::{Error, HEAD_LIMIT, Info, dimensions, is_raw, parse, read_head};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::path::Path;

/// The year and the fields of a picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Described {
    /// The year it was taken, when something says.
    pub year: Option<i64>,
    /// The other fields; what isn't known is left out.
    pub fields: BTreeMap<String, Value>,
}

/// What a picture with this EXIF, size and file name says about itself.
pub fn describe(info: Option<&Info>, size: (u32, u32), name: Option<&str>) -> Described {
    let mut fields: BTreeMap<String, Value> = fields(info, size).into_iter().collect();
    let mut year = info.and_then(|i| i.taken).map(|t| i64::from(t.year));
    // No date in the picture: the one in its name, when it has one.
    if !fields.contains_key("taken") {
        let clock = name.and_then(|n| date_from_name(n.rsplit(['/', '\\']).next().unwrap_or_default()));
        if let Some((clock, unix)) = clock.and_then(|c| Some((c.clone(), clock_seconds(&c)?))) {
            year = clock.get(..4).and_then(|y| y.parse().ok());
            fields.insert("taken".into(), json!(clock));
            fields.insert("takenUnix".into(), json!(unix));
        }
    }
    Described { year, fields }
}

/// [`describe`] for a file on disk, read from its start.
pub fn describe_path(path: &Path) -> Result<Described, Error> {
    let head = read_head(path, HEAD_LIMIT)?;
    let name = path.file_name().and_then(|n| n.to_str());
    Ok(describe(parse(&head).ok().as_ref(), dimensions(&head), name))
}

/// A file on disk as a picture of a timeline, so a viewer can show one opened by itself. Its id is its path and it
/// belongs to no library.
pub fn entry_path(path: &Path) -> Result<Entry, Error> {
    let d = describe_path(path)?;
    let size = std::fs::metadata(path)?.len();
    let number = |k: &str| d.fields.get(k).and_then(Value::as_f64);
    let text = |k: &str| d.fields.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
    Ok(Entry {
        id: path.to_string_lossy().into_owned(),
        title: path.file_stem().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
        taken: number("takenUnix").map_or(0, |n| n as i64),
        width: number("width").unwrap_or(0.0) as u32,
        height: number("height").unwrap_or(0.0) as u32,
        raw: is_raw(&name),
        file_name: name,
        size: i64::try_from(size).unwrap_or(i64::MAX),
        make: text("make"),
        model: text("model"),
        lens: text("lens"),
        exposure: text("exposure"),
        f_number: number("fNumber").unwrap_or(0.0),
        iso: number("iso").unwrap_or(0.0),
        focal_mm: number("focalMm").unwrap_or(0.0),
        lat: number("latitude"),
        lon: number("longitude"),
        alt: number("altitude").unwrap_or(0.0),
        ..Entry::default()
    })
}

/// The part of a path before its ending, and the file's name without it.
pub fn stem(path: &str) -> (&str, &str) {
    let name_at = path.rfind('/').map_or(0, |i| i + 1);
    let end = path[name_at..].rfind('.').filter(|&i| i > 0).map_or(path.len(), |i| name_at + i);
    (&path[..end], &path[name_at..end])
}

/// What the server keeps of a photo: what the EXIF says, and the picture's size from its header
/// (or, when the header doesn't say, the EXIF's).
pub fn fields(info: Option<&Info>, size: (u32, u32)) -> Map<String, Value> {
    let mut m = Map::new();
    let mut put = |k: &str, v: Value| {
        m.insert(k.to_owned(), v);
    };
    let text = |s: &str| (!s.is_empty()).then(|| json!(s));
    let number = |n: f64| (n != 0.0).then(|| json!(n));
    if let Some(i) = info {
        if let Some(t) = i.taken {
            let clock = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", t.year, t.month, t.day, t.hour, t.minute, t.second);
            put("taken", json!(clock));
            put("takenUnix", json!(t.unix()));
            if let (true, Some(o)) = (i.has_offset, t.offset) {
                put("takenOffset", json!(o));
            }
        }
        for (k, v) in [("make", text(&i.make)), ("model", text(&i.model)), ("lens", text(&i.lens)), ("exposure", text(&i.exposure))] {
            if let Some(v) = v {
                put(k, v);
            }
        }
        for (k, v) in [("fNumber", number(i.f_number)), ("focalMm", number(i.focal_mm)), ("iso", number(f64::from(i.iso)))] {
            if let Some(v) = v {
                put(k, v);
            }
        }
        if i.orientation != 0 {
            put("orientation", json!(i.orientation));
        }
        if i.has_gps {
            put("latitude", json!(i.lat));
            put("longitude", json!(i.lon));
            put("altitude", json!(i.alt));
        }
    }
    let (w, h) = if size.0 > 0 { size } else { info.map_or((0, 0), |i| (i.width, i.height)) };
    if w > 0 {
        put("width", json!(w));
        put("height", json!(h));
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stems() {
        assert_eq!(stem("a/b/IMG_1.NEF"), ("a/b/IMG_1", "IMG_1"));
        assert_eq!(stem("IMG.v2.nef"), ("IMG.v2", "IMG.v2"));
        assert_eq!(stem("a.b/IMG"), ("a.b/IMG", "IMG"));
        assert_eq!(stem(".nef"), (".nef", ".nef"));
    }
}
