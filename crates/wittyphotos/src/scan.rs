// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What the server's scan asks of the module: which files are its own (camera RAW files), what a
//! photo says about itself (EXIF, size), and the JPEG a RAW file carries. The module never opens a
//! path: it reads the start of an item's file through the host, which checks who may.

use crate::model::Fail;
use crate::names::date_from_name;
use crate::photos::clock_seconds;
use serde_json::{Map, Value, json};
use std::future::Future;
use witty::{
    Cx,
    host::{GetItemParams, ReadItemFileParams},
    module::{Describe, Described, Identified, Identify},
    web::{Body, HeaderMap, header},
};
use witty_photo_meta::{HEAD_LIMIT, Info, MAX_PREVIEW, RAW_HEAD_LIMIT, dimensions, is_jpeg, is_raw, parse, plan_preview};

/// The kind of item a picture file is.
pub const PHOTO_KIND: &str = "photo";

/// How many of an item's files are looked at for what it says about itself.
const FILES_LOOKED_AT: usize = 4;

/// One file of an item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRef {
    /// Its number among the item's files.
    pub index: i64,
    /// Its size in bytes.
    pub size: u64,
    /// Its name, with the folders it is in.
    pub name: String,
}

/// An item's files, read a part at a time.
pub trait Files: Send + Sync {
    /// The files of an item.
    fn files(&self, item: &str) -> impl Future<Output = Result<Vec<FileRef>, Fail>> + Send;

    /// `len` bytes of a file from `start`, or fewer at its end.
    fn read(&self, item: &str, index: i64, start: u64, len: u64) -> impl Future<Output = Result<Vec<u8>, Fail>> + Send;

    /// The same bytes, passed on as they come, for what is too large to hold.
    fn stream(&self, item: &str, index: i64, start: u64, len: u64) -> impl Future<Output = Result<Body, Fail>> + Send;
}

/// How many large reads go at once. A scan may ask for many, and each holds part of a file.
static READS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

/// An item's files, through the host as whoever the handler's [`Cx`] acts for.
pub struct CxFiles<'a> {
    /// The call's context.
    pub cx: &'a Cx,
    /// Act as the module (a scan, with nobody asking), not as the person.
    pub as_module: bool,
}

impl CxFiles<'_> {
    fn host(&self) -> &witty::HostClient {
        if self.as_module { self.cx.host_as_module() } else { self.cx.host() }
    }
}

impl Files for CxFiles<'_> {
    async fn files(&self, item: &str) -> Result<Vec<FileRef>, Fail> {
        let it = self.host().get_item(item, &GetItemParams::default()).await.map_err(|p| Fail::from_host(&p))?;
        Ok(it.files.iter().map(|f| FileRef { index: f.index, size: f.size.max(0) as u64, name: f.name.clone() }).collect())
    }

    async fn read(&self, item: &str, index: i64, start: u64, len: u64) -> Result<Vec<u8>, Fail> {
        use http_body_util::BodyExt;
        if len == 0 {
            return Ok(vec![]);
        }
        let _turn = READS.acquire().await.map_err(Fail::failed)?;
        let resp = match self.request(item, index, start, len).await {
            Ok(r) => r,
            // An empty file has no range to give.
            Err(p) if p.status == 416 => return Ok(vec![]),
            Err(p) => return Err(Fail::from_host(&p)),
        };
        // A host that answers the whole file is read up to what was asked.
        let skip = if resp.status().as_u16() == 206 { 0 } else { start };
        let (mut seen, mut out) = (0u64, Vec::with_capacity(len.min(RAW_HEAD_LIMIT as u64) as usize));
        let mut body = resp.into_body();
        while let Some(frame) = body.frame().await {
            let Ok(data) = frame.map_err(Fail::failed)?.into_data() else { continue };
            let before = seen;
            seen += data.len() as u64;
            if seen > skip {
                let from = skip.saturating_sub(before) as usize;
                let room = (len as usize).saturating_sub(out.len());
                out.extend_from_slice(&data[from..data.len().min(from + room)]);
            }
            if out.len() as u64 >= len {
                break;
            }
        }
        Ok(out)
    }

    async fn stream(&self, item: &str, index: i64, start: u64, len: u64) -> Result<Body, Fail> {
        let resp = self.request(item, index, start, len).await.map_err(|p| Fail::from_host(&p))?;
        if resp.status().as_u16() == 206 {
            return Ok(resp.into_body());
        }
        // A host that doesn't do ranges answers the whole file: only what was asked is kept.
        drop(resp);
        Ok(Body::from(self.read(item, index, start, len).await?))
    }
}

impl CxFiles<'_> {
    /// Asks the host for part of a file.
    async fn request(&self, item: &str, index: i64, start: u64, len: u64) -> Result<witty::web::Response, witty::Problem> {
        let mut h = HeaderMap::new();
        let range = format!("bytes={start}-{}", start + len.max(1) - 1);
        h.insert(header::RANGE, range.parse().map_err(|_| witty::Problem::mismatch("a range"))?);
        self.host().read_item_file(item, index, &ReadItemFileParams::default(), h).await
    }
}

/// The part of a path before its ending, and the file's name without it.
fn stem(path: &str) -> (&str, &str) {
    let name_at = path.rfind('/').map_or(0, |i| i + 1);
    let end = path[name_at..].rfind('.').filter(|&i| i > 0).map_or(path.len(), |i| name_at + i);
    (&path[..end], &path[name_at..end])
}

/// Says whether a file is the module's: camera RAW files, which the server can't read itself.
pub fn identify(r: &Identify) -> Identified {
    if !is_raw(&r.path) {
        return Identified::default();
    }
    let (whole, name) = stem(&r.path);
    // Beside a picture of the same name it is one item.
    Identified {
        claim: true,
        kind: Some(PHOTO_KIND.into()),
        title: Some(name.to_owned()),
        group: Some(whole.to_owned()),
        ..Identified::default()
    }
}

/// What an item says about itself, from its EXIF and the start of its files.
pub async fn describe(files: &impl Files, r: &Describe) -> Result<Described, Fail> {
    let list = files.files(&r.item).await?;
    let (mut info, mut size) = (None, (0, 0));
    for f in list.iter().take(FILES_LOOKED_AT) {
        let head = files.read(&r.item, f.index, 0, f.size.min(HEAD_LIMIT as u64)).await?;
        if info.is_none() {
            info = parse(&head).ok();
        }
        if size.0 == 0 {
            size = dimensions(&head);
        }
        if info.is_some() && size.0 > 0 {
            break;
        }
    }
    let mut fields = fields(info.as_ref(), size);
    let mut year = info.as_ref().and_then(|i| i.taken).map(|t| i64::from(t.year));
    // No date in the picture: the one in its name, when it has one.
    if !fields.contains_key("taken") {
        let clock = list.first().and_then(|f| date_from_name(f.name.rsplit(['/', '\\']).next().unwrap_or_default()));
        if let Some((clock, unix)) = clock.and_then(|c| Some((c.clone(), clock_seconds(&c)?))) {
            year = clock.get(..4).and_then(|y| y.parse().ok());
            fields.insert("taken".into(), json!(clock));
            fields.insert("takenUnix".into(), json!(unix));
        }
    }
    Ok(Described { title: None, year, fields: fields.into_iter().collect() })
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

/// GET /exif: what a photo's EXIF says, with the same names as what a scan keeps.
pub async fn exif(files: &impl Files, item: &str, index: i64) -> Result<Map<String, Value>, Fail> {
    let f = find_file(files, item, index).await?;
    let head = files.read(item, f.index, 0, f.size.min(HEAD_LIMIT as u64)).await?;
    match parse(&head) {
        Ok(info) => Ok(fields(Some(&info), dimensions(&head))),
        Err(e) => Err(Fail::new(404, e.code(), e.to_string())),
    }
}

async fn find_file(files: &impl Files, item: &str, index: i64) -> Result<FileRef, Fail> {
    files.files(item).await?.into_iter().find(|f| f.index == index).ok_or_else(Fail::not_found)
}

/// A preview, to be passed on.
pub struct Preview {
    /// Its length in bytes.
    pub len: u64,
    /// Its bytes.
    pub body: Body,
}

/// GET /preview: the largest JPEG a camera RAW file carries. It isn't held in memory: what is
/// found is checked at its start, and then passed on as it comes.
pub async fn preview(files: &impl Files, item: &str, index: i64) -> Result<Preview, Fail> {
    let no_preview = || Fail::new(404, witty_photo_meta::Error::NoPreview.code(), "no embedded preview");
    let f = find_file(files, item, index).await?;
    let (off, len) = {
        let head = files.read(item, f.index, 0, f.size.min(RAW_HEAD_LIMIT as u64)).await?;
        plan_preview(&head, f.size).map_err(|_| no_preview())?
    };
    debug_assert!(len <= MAX_PREVIEW);
    if !is_jpeg(&files.read(item, f.index, off, 2).await?) {
        return Err(no_preview());
    }
    Ok(Preview { len, body: files.stream(item, f.index, off, len).await? })
}

/// The most the page's save takes: 64 MB, which the view bridge's `save` refuses to go past.
pub const MOST_SAVED: u64 = 64 << 20;

/// A picture's original file, to be passed on.
pub struct Original {
    /// Its length in bytes.
    pub len: u64,
    /// Its bytes.
    pub body: Body,
}

/// GET /photos/{id}/original: the item's first file as it is, for the page to hand to the bridge's
/// `save`. A file over [`MOST_SAVED`] is refused before any of it is read; the rest is passed on as it
/// comes, so a file of that size is never held whole.
pub async fn original(files: &impl Files, item: &str) -> Result<Original, Fail> {
    let f = files.files(item).await?.into_iter().next().ok_or_else(Fail::not_found)?;
    if f.size > MOST_SAVED {
        let message = "This file is larger than 64 MB, which is the most a page can save. Open it in the app to download it.";
        return Err(Fail::new(413, "too-large", message));
    }
    let body = if f.size == 0 { Body::empty() } else { files.stream(item, f.index, 0, f.size).await? };
    Ok(Original { len: f.size, body })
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
