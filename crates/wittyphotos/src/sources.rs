// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The sources and commands behind the pages every app draws itself (`screens.json`): the albums of a
//! library, one album's pictures, the favourites, the ways to a library's map, and the forms that make,
//! change and delete an album. They show what the person may see, and change what [`crate::albums`]
//! lets them change: the same rules as the web pages, in one place.

use crate::albums::Albums;
use crate::host::{Hosting, ItemInfo};
use crate::model::{Fail, Who};
use crate::pages::Pages;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use witty::{
    Action, Answer,
    module::{CommandRequest, SourceAnswer, SourceRequest},
};

/// The albums a person sees in a library, each opening its page.
pub const SOURCE_ALBUMS: &str = "wittyphotos.albums";

/// The pictures in one album the person may see.
pub const SOURCE_ALBUM: &str = "wittyphotos.album";

/// The pictures a person keeps under the heart in a library.
pub const SOURCE_FAVORITES: &str = "wittyphotos.favorites";

/// What can be done from a library's albums page, or with one album.
pub const SOURCE_TOOLS: &str = "wittyphotos.albumTools";

/// The rows of the form that makes or changes an album.
pub const SOURCE_FORM: &str = "wittyphotos.albumForm";

/// The way to the map and the albums of each photo library.
pub const SOURCE_PLACES: &str = "wittyphotos.places";

/// Every source.
pub const SOURCES: &[&str] = &[SOURCE_ALBUMS, SOURCE_ALBUM, SOURCE_FAVORITES, SOURCE_TOOLS, SOURCE_FORM, SOURCE_PLACES];

/// The commands, by the names `screens.json` gives them after the module's.
pub const COMMANDS: &[&str] = &["album.make", "album.change", "album.delete", "album.cover", "album.remove", "favorite"];

/// The page of one album's pictures.
const PAGE_ALBUM: &str = "wittyphotos-album";
/// A library's albums.
const PAGE_ALBUMS: &str = "wittyphotos-albums";
/// The form that makes an album in a library.
const PAGE_NEW: &str = "wittyphotos-album-new";
/// The form that changes an album.
const PAGE_EDIT: &str = "wittyphotos-album-edit";
/// A library's map.
const PAGE_MAP: &str = "wittyphotos-map";

/// A page of an album when the source says no size.
const DEFAULT_PAGE: i64 = 60;

/// The most a page of an album may hold.
const MOST_PER_PAGE: i64 = 200;

type Row = BTreeMap<String, Value>;

/// A parameter that names something, as text, whether it came as text or as a number.
fn named(v: Option<&Value>) -> String {
    match v {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f as i64)).map(|n| n.to_string()).unwrap_or_default(),
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

/// Reads a source's parameter that names something: a library, an album.
pub fn ref_param(req: &SourceRequest, name: &str) -> String {
    named(req.params.get(name))
}

/// A library item's pictures for a card: the server's own picture of it, named by its id. The
/// address has no size: the app that draws it adds the width it needs.
pub fn picture_url(picture: &str) -> String {
    format!("/api/v2/pictures/{picture}")
}

fn photo_images(picture: &str) -> Value {
    json!({"poster": picture_url(picture)})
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

/// The address of one of the module's pages about something.
fn page(page: &str, item: &str, name: &str) -> String {
    format!("/page/{page}?item={}&name={}", query_escape(item), query_escape(name))
}

fn command(op: &str, item: &str, params: Value) -> Value {
    json!({"type": "command", "op": format!("wittyphotos:{op}"), "item": item, "params": params})
}

/// A page of rows.
fn paged(all: &[String], req: &SourceRequest) -> (std::ops::Range<usize>, Option<String>) {
    let start = req.cursor.as_deref().and_then(|c| c.parse::<usize>().ok()).unwrap_or(0).min(all.len());
    let limit = req.limit.filter(|&l| l > 0 && l <= MOST_PER_PAGE).unwrap_or(DEFAULT_PAGE) as usize;
    let end = all.len().min(start + limit);
    (start..end, (end < all.len()).then(|| end.to_string()))
}

fn whole(items: Vec<Row>) -> SourceAnswer {
    let total = Some(items.len() as i64);
    SourceAnswer { items, next: None, total, ..Default::default() }
}

/// A picture as a card, with what the person may do to it here.
fn photo_card(id: &str, info: Option<&ItemInfo>, actions: Vec<Value>) -> Row {
    let mut r = row(vec![
        ("id", json!(id)),
        ("kind", json!("photo")),
        ("title", json!(info.map(|t| t.title.as_str()).unwrap_or_default())),
        ("route", json!(format!("/item/{}", query_escape(id)))),
    ]);
    if let Some(picture) = info.and_then(|t| t.poster.as_deref()) {
        r.insert("images".into(), photo_images(picture));
    }
    if !actions.is_empty() {
        r.insert("actions".into(), json!(actions));
    }
    r
}

/// The heart, as a card's button.
fn heart(id: &str, on: bool) -> Value {
    let label = if on { "Remove from favourites" } else { "Add to favourites" };
    json!({"id": "favorite", "label": label, "icon": "heart", "action": command("favorite", id, json!({"on": !on}))})
}

/// A row of a list that opens something or does something.
fn tool(id: &str, title: &str, subtitle: &str, icon: &str) -> Row {
    row(vec![("id", json!(id)), ("kind", json!("view")), ("title", json!(title)), ("subtitle", json!(subtitle)), ("icon", json!(icon))])
}

/// A row of a form.
fn field(id: &str, title: &str, subtitle: &str, control: Value) -> Row {
    row(vec![("id", json!(id)), ("kind", json!("view")), ("title", json!(title)), ("subtitle", json!(subtitle)), ("control", control)])
}

/// Answers one source for the person. Nobody, or what the person may not see, is an empty answer.
pub async fn answer<H: Hosting>(
    db: &crate::store::Db,
    host: &H,
    who: Option<&Who>,
    source: &str,
    req: &SourceRequest,
) -> Result<SourceAnswer, Fail> {
    let Some(who) = who.filter(|w| !w.id.is_empty()) else { return Ok(SourceAnswer::default()) };
    let a = Albums { db, host, who, max_albums: crate::albums::MAX_ALBUMS_PER_ACCOUNT };
    let hearts = who.kind != "guest";
    let changes = |al: &crate::store::Album| who.can_post() && (who.admin || al.owner_id == who.id);
    match source {
        SOURCE_ALBUMS => {
            let lib = ref_param(req, "library");
            if !a.photo_library(&lib).await {
                return Ok(SourceAnswer::default());
            }
            let list = db.albums(&lib, &who.id)?;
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
                    ("route", json!(page(PAGE_ALBUM, &v.id.to_string(), &v.name))),
                ]);
                if let Some(picture) = v.cover_poster.as_deref() {
                    r.insert("images".into(), photo_images(picture));
                }
                rows.push(r);
            }
            Ok(whole(rows))
        }
        SOURCE_ALBUM => {
            let Ok(al) = a.openable(ref_param(req, "album").parse().unwrap_or(0)).await else { return Ok(SourceAnswer::default()) };
            let ids = a.album_items(&al).await?;
            let (range, next) = paged(&ids, req);
            let some = &ids[range];
            let found = if some.is_empty() { HashMap::new() } else { a.visible(&al.library_id, some).await? };
            let favorites = db.favorites(&who.id, &al.library_id)?;
            let mine = changes(&al);
            let rows = some.iter().map(|id| {
                let mut actions = vec![];
                if hearts {
                    actions.push(heart(id, favorites.contains(id)));
                }
                if mine {
                    let album = json!({"album": al.id.to_string()});
                    actions.push(json!({"id": "cover", "label": "Use as the cover", "icon": "photo", "action": command("album.cover", id, album.clone())}));
                    actions.push(json!({"id": "remove", "label": "Remove from album", "icon": "close", "action": command("album.remove", id, album)}));
                }
                photo_card(id, found.get(id), actions)
            });
            Ok(SourceAnswer { items: rows.collect(), next, total: Some(ids.len() as i64), ..Default::default() })
        }
        SOURCE_FAVORITES => {
            let lib = ref_param(req, "library");
            if !a.photo_library(&lib).await {
                return Ok(SourceAnswer::default());
            }
            // Only those the person may still see are counted.
            let kept = db.favorites_in_order(&who.id, &lib)?;
            let found = a.visible(&lib, &kept).await?;
            let ids: Vec<String> = kept.into_iter().filter(|id| found.contains_key(id)).collect();
            let (range, next) = paged(&ids, req);
            let rows = ids[range].iter().map(|id| photo_card(id, found.get(id), if hearts { vec![heart(id, true)] } else { vec![] }));
            Ok(SourceAnswer { items: rows.collect(), next, total: Some(ids.len() as i64), ..Default::default() })
        }
        SOURCE_TOOLS => {
            let (lib, album) = (ref_param(req, "library"), ref_param(req, "album"));
            if album.is_empty() {
                if !who.can_post() || !a.photo_library(&lib).await {
                    return Ok(SourceAnswer::default());
                }
                let mut r = tool("new", "New album", "Just for you, or shared with everyone who can open this library", "plus");
                r.insert("route".into(), json!(page(PAGE_NEW, &lib, "New album")));
                return Ok(whole(vec![r]));
            }
            let Ok(al) = a.openable(album.parse().unwrap_or(0)).await else { return Ok(SourceAnswer::default()) };
            let mut rows = vec![];
            if !al.description.is_empty() {
                rows.push(tool("about", "About this album", &al.description, "info"));
            }
            if changes(&al) {
                let mut r = tool("edit", "Album details", "Its name, description, and who sees it", "settings");
                r.insert("route".into(), json!(page(PAGE_EDIT, &al.id.to_string(), &al.name)));
                rows.push(r);
                let mut r = tool("delete", "Delete album", "The pictures stay in the library", "close");
                let mut act = command("album.delete", &al.id.to_string(), json!({}));
                act["confirm"] = json!("Delete this album? The pictures stay in the library.");
                r.insert("action".into(), act);
                rows.push(r);
            }
            Ok(whole(rows))
        }
        SOURCE_FORM => {
            let (lib, album) = (ref_param(req, "library"), ref_param(req, "album"));
            let al = if album.is_empty() {
                if !who.can_post() || !a.photo_library(&lib).await {
                    return Ok(SourceAnswer::default());
                }
                None
            } else {
                match a.openable(album.parse().unwrap_or(0)).await {
                    Ok(al) if changes(&al) => Some(al),
                    _ => return Ok(SourceAnswer::default()),
                }
            };
            let (name, about, shared) = al.map(|a| (a.name, a.description, a.shared)).unwrap_or_default();
            Ok(whole(vec![
                field("name", "Name", "", json!({"type": "field", "name": "name", "value": name, "required": true, "maxLength": 200})),
                field(
                    "description",
                    "Description",
                    "",
                    json!({"type": "field", "name": "description", "value": about, "multiline": true, "maxLength": 4000}),
                ),
                field(
                    "shared",
                    "Shared",
                    "Everyone who can open this library sees it, and in it only the pictures they may see.",
                    json!({"type": "switch", "name": "shared", "value": shared}),
                ),
            ]))
        }
        SOURCE_PLACES => {
            let mut rows = vec![];
            for (id, name) in host.photo_library_names().await? {
                if !a.photo_library(&id).await {
                    continue;
                }
                let mut r =
                    tool(&format!("map-{id}"), &format!("Photo map of {name}"), "The pictures that say where they were taken", "globe");
                r.insert("route".into(), json!(page(PAGE_MAP, &id, &format!("Photo map of {name}"))));
                rows.push(r);
                let mut r = tool(&format!("albums-{id}"), &format!("Albums in {name}"), "Yours, and the shared ones", "collection");
                r.insert("route".into(), json!(page(PAGE_ALBUMS, &id, &format!("Albums in {name}"))));
                rows.push(r);
            }
            Ok(whole(rows))
        }
        _ => Ok(SourceAnswer::default()),
    }
}

/// Runs one command for the person. What they may change is decided where the web page's routes
/// decide it, so a button on a television can do no more than the page in a browser.
pub async fn run<H: Hosting>(p: &Pages<'_, H>, name: &str, req: &CommandRequest) -> Result<Answer, Fail> {
    let a = p.albums();
    let item = req.item.clone().unwrap_or_default();
    let text = |k: &str| req.params.get(k).and_then(Value::as_str).unwrap_or_default().to_owned();
    let album = named(req.params.get("album"));
    let body = |v: Value| v.to_string().into_bytes();
    match name {
        "album.make" | "album.change" => {
            if text("name").trim().is_empty() {
                return Ok(Answer::errors([("name", "An album needs a name.")]));
            }
            let shared = req.params.get("shared").and_then(Value::as_bool).unwrap_or(false);
            let mut said = json!({"name": text("name"), "description": text("description"), "shared": shared});
            let done = if name == "album.make" {
                said["libraryId"] = json!(item);
                a.create(&body(said)).await.map(|al| {
                    // The form goes, and the album it made opens.
                    Answer::close().with_go(Action::navigate(page(PAGE_ALBUM, &al.id.to_string(), &al.name)))
                })
            } else {
                a.update(&item, &body(said)).await.map(|()| Answer::close().with_refresh().with_message("Saved", "success"))
            };
            match done {
                // What is wrong with what was written is said in the form, which stays open.
                Err(f) if f.status == 400 || f.status == 409 => Ok(Answer::errors([("name", f.message)])),
                done => done,
            }
        }
        "album.delete" => {
            a.delete(&item)?;
            Ok(Answer::close().with_refresh().with_message("Album deleted. Its pictures are still in the library.", "success"))
        }
        "album.cover" => {
            let al = a.own_album(&album)?;
            a.update(&album, &body(json!({"name": al.name, "description": al.description, "shared": al.shared, "coverId": item}))).await?;
            Ok(Answer::message("This picture is the album's cover", "success"))
        }
        "album.remove" => {
            a.remove(&album, &body(json!({"ids": [item]})))?;
            Ok(Answer::refresh().with_message("Removed from the album", "success"))
        }
        "favorite" => {
            let on = req.params.get("on").and_then(Value::as_bool).ok_or_else(|| Fail::bad("say whether it is a favourite"))?;
            p.favorite(&item, &body(json!({"on": on}))).await?;
            Ok(Answer::refresh().with_message(if on { "Added to your favourites" } else { "Removed from your favourites" }, "success"))
        }
        _ => Err(Fail::not_found()),
    }
}
