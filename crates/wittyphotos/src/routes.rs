// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The module's own routes (`api.json`): the albums, the map, and what a photo says about itself.
//! The server passes them on at /api/modules/wittyphotos/..., once it has checked that someone is
//! signed in.

use crate::albums::{Albums, MAX_ALBUM_BODY, MAX_ALBUMS_PER_ACCOUNT, MAX_ITEMS_BODY};
use crate::host::{CxHost, Hosting};
use crate::map::online_map;
use crate::model::{Fail, Who};
use crate::scan::{self, CxFiles};
use crate::state::State;
use bytes::Bytes;
use serde::Serialize;
use serde_json::{Value, json};
use std::sync::Arc;
use witty::{
    Cx,
    web::{IntoResponse, Path, Query, Response, Router, StatusCode, get, header, put},
};

/// Every route, as `api.json` names them: the method, the path and the operation.
#[cfg(test)]
pub const ROUTES: &[(&str, &str, &str)] = &[
    ("GET", "/albums", "listAlbums"),
    ("POST", "/albums", "createAlbum"),
    ("PUT", "/albums/{id}", "updateAlbum"),
    ("DELETE", "/albums/{id}", "deleteAlbum"),
    ("GET", "/albums/{id}/items", "listAlbumItems"),
    ("POST", "/albums/{id}/items", "addAlbumItems"),
    ("DELETE", "/albums/{id}/items", "removeAlbumItems"),
    ("GET", "/map", "getMap"),
    ("GET", "/exif", "readExif"),
    ("GET", "/preview", "getRawPreview"),
];

/// What the routes share.
pub struct App {
    /// The data folder and its database.
    pub state: State,
}

/// Who is asking, from what the host said with the call.
pub fn who(cx: &Cx) -> Result<Who, Fail> {
    who_of(cx.person())
}

/// [`who`], for a person the host named.
pub fn who_of(person: Option<&witty::module::Person>) -> Result<Who, Fail> {
    let p = person.ok_or_else(|| Fail::new(401, "PHOTOS401", "sign in first"))?;
    Ok(Who { id: p.id, name: p.name.clone(), admin: p.admin, kind: p.profile.clone().unwrap_or_default(), limited: !p.limits.is_empty() })
}

/// An answer in JSON that nobody keeps.
fn reply<T: Serialize>(status: u16, v: &T) -> Response {
    let body = serde_json::to_vec(v).unwrap_or_default();
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::OK);
    (status, [(header::CONTENT_TYPE, "application/json"), (header::CACHE_CONTROL, "no-store")], body).into_response()
}

/// Refuses a body larger than the route takes.
fn limit(body: &[u8], most: usize) -> Result<(), Fail> {
    if body.len() > most { Err(Fail::new(413, "PHOTOS413", "the request is too large")) } else { Ok(()) }
}

/// The first value of a query's parameter.
fn first<'a>(q: &'a [(String, String)], name: &str) -> Option<&'a str> {
    q.iter().find(|(k, _)| k == name).map(|(_, v)| v.as_str())
}

/// What a route answers: the status and the JSON.
pub type Done = Result<(u16, Value), Fail>;

/// GET /albums?library=[&item=]
pub async fn do_list<H: Hosting>(a: &Albums<'_, H>, q: &[(String, String)]) -> Done {
    Ok((200, json!(a.list(first(q, "library"), first(q, "item")).await?)))
}

/// POST /albums {libraryId, name, description, shared}
pub async fn do_create<H: Hosting>(a: &Albums<'_, H>, body: &[u8]) -> Done {
    limit(body, MAX_ALBUM_BODY)?;
    Ok((201, json!(a.create(body).await?)))
}

/// PUT /albums/{id} {name, description, shared, coverId}
pub async fn do_update<H: Hosting>(a: &Albums<'_, H>, id: &str, body: &[u8]) -> Done {
    limit(body, MAX_ALBUM_BODY)?;
    a.update(id, body).await?;
    Ok((200, json!({"ok": true})))
}

/// DELETE /albums/{id}: the pictures stay.
pub fn do_delete<H: Hosting>(a: &Albums<'_, H>, id: &str) -> Done {
    a.delete(id)?;
    Ok((200, json!({"ok": true})))
}

/// GET /albums/{id}/items: `{ids}`.
pub async fn do_items<H: Hosting>(a: &Albums<'_, H>, id: &str) -> Done {
    Ok((200, json!({"ids": a.items(id).await?})))
}

/// POST /albums/{id}/items {ids}
pub async fn do_add<H: Hosting>(a: &Albums<'_, H>, id: &str, body: &[u8]) -> Done {
    limit(body, MAX_ITEMS_BODY)?;
    Ok((200, json!({"added": a.add(id, body).await?})))
}

/// DELETE /albums/{id}/items {ids}
pub fn do_remove<H: Hosting>(a: &Albums<'_, H>, id: &str, body: &[u8]) -> Done {
    limit(body, MAX_ITEMS_BODY)?;
    a.remove(id, body)?;
    Ok((200, json!({"ok": true})))
}

/// GET /map: `{tiles, attribution}`, both empty while there's no online map.
pub async fn do_map<H: Hosting>(host: &H) -> Done {
    Ok((200, json!(online_map(&host.settings().await?))))
}

fn done(d: Done) -> Result<Response, Fail> {
    d.map(|(status, v)| reply(status, &v))
}

macro_rules! albums {
    ($app:ident, $cx:ident, $a:ident) => {
        let who = who(&$cx)?;
        let db = $app.state.db()?;
        let host = CxHost(&$cx);
        let $a = Albums { db: &db, host: &host, who: &who, max_albums: MAX_ALBUMS_PER_ACCOUNT };
    };
}

type AppState = witty::web::State<Arc<App>>;
type Params = Query<Vec<(String, String)>>;

async fn list_albums(witty::web::State(app): AppState, cx: Cx, Query(q): Params) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_list(&a, &q).await)
}

async fn create_album(witty::web::State(app): AppState, cx: Cx, body: Bytes) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_create(&a, &body).await)
}

async fn update_album(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>, body: Bytes) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_update(&a, &id, &body).await)
}

async fn delete_album(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_delete(&a, &id))
}

async fn list_album_items(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_items(&a, &id).await)
}

async fn add_album_items(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>, body: Bytes) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_add(&a, &id, &body).await)
}

async fn remove_album_items(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>, body: Bytes) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_remove(&a, &id, &body))
}

async fn get_map(cx: Cx) -> Result<Response, Fail> {
    who(&cx)?;
    done(do_map(&CxHost(&cx)).await)
}

/// What names a file: the item, and which of its files (the first by default).
fn file_of(q: &[(String, String)]) -> Result<(&str, i64), Fail> {
    let item = first(q, "item").filter(|i| !i.is_empty()).ok_or_else(|| Fail::new(400, "bad-call", "no item was given"))?;
    let index = match first(q, "file").filter(|f| !f.is_empty()) {
        None => 0,
        Some(f) => f.parse().map_err(|_| Fail::new(400, "bad-call", "file is a number"))?,
    };
    Ok((item, index))
}

/// GET /exif?item=[&file=]: what the photo's EXIF says.
async fn read_exif(cx: Cx, Query(q): Params) -> Result<Response, Fail> {
    who(&cx)?;
    let (item, index) = file_of(&q)?;
    Ok(reply(200, &scan::exif(&CxFiles { cx: &cx, as_module: false }, item, index).await?))
}

/// GET /preview?item=[&file=]: the JPEG a camera RAW file carries.
async fn get_raw_preview(cx: Cx, Query(q): Params) -> Result<Response, Fail> {
    who(&cx)?;
    let (item, index) = file_of(&q)?;
    let p = scan::preview(&CxFiles { cx: &cx, as_module: false }, item, index).await?;
    let h = [
        (header::CONTENT_TYPE, "image/jpeg".to_owned()),
        (header::CONTENT_LENGTH, p.len.to_string()),
        (header::CACHE_CONTROL, "private, max-age=86400".to_owned()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
    ];
    Ok((StatusCode::OK, h, p.body).into_response())
}

/// The routes, over the module's state.
pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .route("/albums", get(list_albums).post(create_album))
        .route("/albums/{id}", put(update_album).delete(delete_album))
        .route("/albums/{id}/items", get(list_album_items).post(add_album_items).delete(remove_album_items))
        .route("/map", get(get_map))
        .route("/exif", get(read_exif))
        .route("/preview", get(get_raw_preview))
        .with_state(app)
}
