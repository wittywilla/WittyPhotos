// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The sources behind the albums on every app (the library and Photos pages, and the albums pages),
//! the Apple TV and Android TV apps among them, which have no web view. They show what the person
//! may see and change nothing: albums are made and changed in a browser or the desktop app.

use crate::albums::Albums;
use crate::host::Hosting;
use crate::model::Who;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use witty::module::{SourceAnswer, SourceRequest};

/// The albums a person sees in a library, each opening its page.
pub const SOURCE_ALBUMS: &str = "wittyphotos.albums";

/// The pictures in one album the person may see.
pub const SOURCE_ALBUM: &str = "wittyphotos.album";

/// The page of one album's pictures.
const PAGE_ALBUM: &str = "wittyphotos-album";

/// A page of an album when the source says no size.
const DEFAULT_PAGE: i64 = 60;

/// The most a page of an album may hold.
const MOST_PER_PAGE: i64 = 200;

type Row = BTreeMap<String, Value>;

/// Reads a source's parameter that names something by its number.
pub fn ref_param(req: &SourceRequest, name: &str) -> i64 {
    match req.params.get(name) {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).unwrap_or(0),
        Some(Value::String(s)) => s.parse().unwrap_or(0),
        _ => 0,
    }
}

/// A library item's pictures for a card: the server's own picture of it, named by its id. The
/// address has no size: the app that draws it adds the width it needs.
pub fn picture_url(picture: &str) -> String {
    format!("/api/v2/pictures/{picture}")
}

fn photo_images(picture: &str) -> Value {
    json!({"poster": {"url": picture_url(picture)}})
}

/// "1 picture", "2 pictures".
pub fn plural(n: usize, one: &str, many: &str) -> String {
    if n == 1 { format!("1 {one}") } else { format!("{n} {many}") }
}

/// Writes text for a query: spaces are pluses, and anything but letters, digits and `-_.~` is a
/// percent and its two digits.
fn query_escape(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

fn row(pairs: Vec<(&str, Value)>) -> Row {
    pairs.into_iter().map(|(k, v)| (k.to_owned(), v)).collect()
}

/// Answers one source for the person. Nobody, or what the person may not see, is an empty answer.
pub async fn answer<H: Hosting>(
    db: &crate::store::Db,
    host: &H,
    who: Option<&Who>,
    source: &str,
    req: &SourceRequest,
) -> Result<SourceAnswer, crate::model::Fail> {
    let Some(who) = who.filter(|w| !w.id.is_empty()) else { return Ok(SourceAnswer::default()) };
    let a = Albums { db, host, who, max_albums: crate::albums::MAX_ALBUMS_PER_ACCOUNT };
    match source {
        SOURCE_ALBUMS => {
            let lib = ref_param(req, "library");
            if !a.photo_library(lib).await {
                return Ok(SourceAnswer::default());
            }
            let list = db.albums(lib, &who.id)?;
            let mut rows = vec![];
            for v in a.views(&list).await? {
                let mut subtitle = plural(v.count, "picture", "pictures");
                if v.owner_id != who.id && !v.owner.is_empty() {
                    subtitle += &format!(" · from {}", v.owner);
                }
                let mut r = row(vec![
                    ("id", json!(format!("album-{}", v.id))),
                    ("kind", json!("collection")),
                    ("title", json!(v.name)),
                    ("count", json!(v.count)),
                    ("subtitle", json!(subtitle)),
                    ("overview", json!(v.description)),
                    ("icon", json!("collection")),
                    ("route", json!(format!("/page/{PAGE_ALBUM}?item={}&name={}", v.id, query_escape(&v.name)))),
                ]);
                if let Some(picture) = v.cover_poster.as_deref() {
                    r.insert("images".into(), photo_images(picture));
                }
                rows.push(r);
            }
            let total = rows.len() as i64;
            Ok(SourceAnswer { items: rows, next: None, total: Some(total), ..Default::default() })
        }
        SOURCE_ALBUM => {
            let Ok(al) = a.openable(ref_param(req, "album")).await else { return Ok(SourceAnswer::default()) };
            let ids = a.album_items(&al).await?;
            let total = ids.len();
            let start = req.cursor.as_deref().and_then(|c| c.parse::<usize>().ok()).unwrap_or(0).min(total);
            let limit = req.limit.filter(|&l| l > 0 && l <= MOST_PER_PAGE).unwrap_or(DEFAULT_PAGE) as usize;
            let page = &ids[start..total.min(start + limit)];
            let titles = if page.is_empty() { Default::default() } else { a.visible(al.library_id, page).await? };
            let rows = page
                .iter()
                .map(|id| {
                    let info = titles.get(id);
                    let title = info.map(|t| t.title.clone()).unwrap_or_default();
                    let mut r = row(vec![
                        ("id", json!(id.to_string())),
                        ("kind", json!("photo")),
                        ("title", json!(title)),
                        ("route", json!(format!("/item/{id}"))),
                    ]);
                    if let Some(picture) = info.and_then(|t| t.poster.as_deref()) {
                        r.insert("images".into(), photo_images(picture));
                    }
                    r
                })
                .collect();
            let more = start + page.len() < total;
            Ok(SourceAnswer {
                items: rows,
                next: more.then(|| (start + page.len()).to_string()),
                total: Some(total as i64),
                ..Default::default()
            })
        }
        _ => Ok(SourceAnswer::default()),
    }
}
