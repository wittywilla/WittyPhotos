// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What the server's scan asks of the module: which files are its own (camera RAW files), what a
//! photo says about itself (EXIF, size), and the JPEG a RAW file carries. The module never opens a
//! path: it reads the start of an item's file through the host, which checks who may.

use crate::model::Fail;
use serde_json::{Map, Value};
use std::future::Future;
use witty::{
    Cx,
    host::{GetItemParams, ReadItemFileParams},
    module::{Describe, Described, Identified, Identify},
    web::{Body, HeaderMap, header},
};
use witty_photo_meta::clock::clock_seconds;
use witty_photo_meta::describe::{fields, stem};
use witty_photo_meta::when;
use witty_photo_meta::{HEAD_LIMIT, MAX_PREVIEW, RAW_HEAD_LIMIT, dimensions, is_jpeg, is_raw, parse, plan_preview};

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

/// How much of a file is read first for its date: cameras put it at the start.
const DATE_HEAD: u64 = 256 << 10;

/// The date a picture's first file says of itself.
pub async fn inside_date(files: &impl Files, item: &str, size: u64, name: &str, video: bool) -> Result<Option<String>, Fail> {
    let head = files.read(item, 0, 0, size.min(DATE_HEAD)).await?;
    // A video's time may be at its end.
    let tail = if video && size > DATE_HEAD { files.read(item, 0, size - DATE_HEAD, DATE_HEAD).await? } else { vec![] };
    if let Some(found) = when::in_bytes(&head, &tail) {
        return Ok(Some(found));
    }
    // In a JPEG it can only be at the start; other kinds may keep it further in.
    let lower = name.to_lowercase();
    if video || size <= DATE_HEAD || lower.ends_with(".jpg") || lower.ends_with(".jpeg") {
        return Ok(None);
    }
    Ok(when::in_bytes(&files.read(item, 0, 0, size.min(HEAD_LIMIT as u64)).await?, &[]))
}

/// Whether a picture's file can be read, and, for the common kinds, starts as a picture does.
pub async fn readable(files: &impl Files, item: &str, size: u64, name: &str) -> bool {
    let Ok(head) = files.read(item, 0, 0, size.min(DATE_HEAD)).await else { return false };
    let lower = name.to_lowercase();
    let checked = [".jpg", ".jpeg", ".png", ".gif", ".webp"].iter().any(|x| lower.ends_with(x));
    !head.is_empty() && (!checked || dimensions(&head).0 > 0)
}

/// What an item says about itself, from its EXIF and the start of its files.
pub async fn describe(files: &impl Files, r: &Describe) -> Result<Described, Fail> {
    let list = files.files(&r.item).await?;
    let (mut info, mut size, mut said) = (None, (0, 0), None);
    for f in list.iter().take(FILES_LOOKED_AT) {
        let head = files.read(&r.item, f.index, 0, f.size.min(HEAD_LIMIT as u64)).await?;
        if said.is_none() {
            said = when::in_bytes(&head, &[]);
        }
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
    let name = list.first().map(|f| f.name.as_str());
    let witty_photo_meta::describe::Described { mut year, mut fields } = witty_photo_meta::describe::describe(info.as_ref(), size, name);
    // A date in the picture (XMP, a video's time) goes before the one in its name.
    if info.as_ref().is_none_or(|i| i.taken.is_none())
        && let Some(clock) = said
        && let Some(unix) = clock_seconds(&clock)
    {
        year = clock.get(..4).and_then(|y| y.parse().ok());
        fields.insert("taken".into(), Value::String(clock));
        fields.insert("takenUnix".into(), Value::from(unix));
    }
    Ok(Described { title: None, year, fields: fields.into_iter().collect() })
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
        let size = f.size;
        // Looking through a file takes a moment: it isn't done where calls are answered.
        tokio::task::spawn_blocking(move || plan_preview(&head, size)).await.map_err(Fail::failed)?.map_err(|_| no_preview())?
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

/// The bytes of a file without where it was taken, or a refusal.
pub async fn cleaned(len: u64, body: Body) -> Result<Vec<u8>, Fail> {
    let refused = || {
        Fail::new(
            403,
            "location-hidden",
            "This file says where it was taken, or may, and that can't be taken out of this kind of file. You can't be given it.",
        )
    };
    if len > MOST_SAVED {
        return Err(refused());
    }
    use http_body_util::BodyExt;
    let bytes = body.collect().await.map_err(Fail::failed)?.to_bytes().to_vec();
    tokio::task::spawn_blocking(move || witty_photo_meta::strip::without_location(bytes)).await.map_err(Fail::failed)?.ok_or_else(refused)
}
