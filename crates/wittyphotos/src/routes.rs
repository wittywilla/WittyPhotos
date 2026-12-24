// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The module's own routes (`api.json`): the albums, the map, and what a photo says about itself.
//! The server passes them on at /api/v2/modules/wittyphotos/..., once it has checked that someone is
//! signed in.

use crate::albums::{Albums, MAX_ALBUM_BODY, MAX_ALBUMS_PER_ACCOUNT, MAX_ITEMS_BODY};
use crate::host::{CxHost, Hosting};
use crate::map::online_map;
use crate::model::{Fail, Who};
use crate::pages::{Ask, Pages};
use crate::photos::Recent;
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
use witty_photo_meta::kept;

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
    ("PUT", "/map/outline", "setMapOutline"),
    ("GET", "/me", "getMe"),
    ("GET", "/kept", "exportKept"),
    ("POST", "/kept", "importKept"),
    ("GET", "/libraries", "listLibraries"),
    ("GET", "/libraries/{id}/scan", "getScan"),
    ("POST", "/libraries/{id}/scan", "startScan"),
    ("GET", "/photos", "listPhotos"),
    ("GET", "/photos/months", "listMonths"),
    ("GET", "/photos/folders", "listFolders"),
    ("GET", "/photos/places", "listPlaces"),
    ("GET", "/photos/{id}", "getPhoto"),
    ("PUT", "/photos/{id}/favorite", "setFavorite"),
    ("GET", "/photos/{id}/original", "getOriginal"),
    ("GET", "/photos/{id}/picture", "getPictureState"),
    ("GET", "/exif", "readExif"),
    ("GET", "/preview", "getRawPreview"),
];

/// What the routes share.
pub struct App {
    /// The data folder and its database.
    pub state: State,
    /// What was read of libraries lately.
    pub recent: Recent,
}

impl App {
    /// An app over the module's data folder.
    pub fn new(state: State) -> Self {
        Self { state, recent: Recent::default() }
    }
}

/// Who is asking, from what the host said with the call.
pub fn who(cx: &Cx) -> Result<Who, Fail> {
    who_of(cx.person())
}

/// [`who`], for a person the host named.
pub fn who_of(person: Option<&witty::module::Person>) -> Result<Who, Fail> {
    let p = person.ok_or_else(|| Fail::new(401, "PHOTOS401", "sign in first"))?;
    Ok(Who {
        id: p.id.clone(),
        name: p.name.clone(),
        admin: p.admin,
        kind: p.profile.clone().unwrap_or_default(),
        limited: p.limited,
        sees_places: p.sees_places == Some(true),
    })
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

/// GET /map: `{tiles, attribution, outline}`; the first two are empty while there's no online map,
/// and `outline` is this person's choice of the outline over it.
pub async fn do_map<H: Hosting>(host: &H) -> Done {
    let mut m = json!(online_map(&host.settings().await?));
    let mine = host.my_settings().await.unwrap_or_default();
    m["outline"] = json!(mine.get(crate::pages::OUTLINE).and_then(Value::as_bool).unwrap_or(false));
    Ok((200, m))
}

/// PUT /map/outline {outline}
pub async fn do_outline<H: Hosting>(p: &Pages<'_, H>, body: &[u8]) -> Done {
    limit(body, MAX_ALBUM_BODY)?;
    Ok((200, json!({"outline": p.set_outline(body).await?})))
}

/// GET /me: who is looking, and what the pages may offer them.
pub async fn do_me<H: Hosting>(host: &H, who: &Who) -> Done {
    // With no one else there is nobody to share with, so the pages don't offer it. A host that won't say is
    // taken to have others.
    let others = host.users().await.len() != 1;
    Ok((
        200,
        json!({"id": who.id, "name": who.name, "admin": who.admin, "canPost": who.can_post(), "canReact": who.kind != "guest", "others": others}),
    ))
}

/// GET /libraries
pub async fn do_libraries<H: Hosting>(p: &Pages<'_, H>) -> Done {
    Ok((200, json!(p.libraries().await?)))
}

/// GET /libraries/{id}/scan
pub async fn do_scan_state<H: Hosting>(p: &Pages<'_, H>, id: &str) -> Done {
    Ok((200, json!(p.scan_state(id).await?)))
}

/// POST /libraries/{id}/scan
pub async fn do_scan<H: Hosting>(p: &Pages<'_, H>, id: &str) -> Done {
    Ok((202, json!(p.scan(id).await?)))
}

/// GET /photos/months?library=[&favorites=1][&album=][&folder=][&search=]
pub async fn do_months<H: Hosting>(p: &Pages<'_, H>, q: &[(String, String)]) -> Done {
    Ok((200, json!(p.months(&Ask::from_query(q)?).await?)))
}

/// GET /photos?library=&ym=[&limit=][&cursor=] and the filters of the months
pub async fn do_photos<H: Hosting>(p: &Pages<'_, H>, q: &[(String, String)]) -> Done {
    Ok((200, json!(p.list(&Ask::from_query(q)?, first(q, "cursor"), first(q, "limit")).await?)))
}

/// GET /photos/folders?library=
pub async fn do_folders<H: Hosting>(p: &Pages<'_, H>, q: &[(String, String)]) -> Done {
    Ok((200, json!(p.folders(&Ask::from_query(q)?).await?)))
}

/// GET /photos/places?library=[&zoom=][&bbox=][&fit=1]
pub async fn do_places<H: Hosting>(p: &Pages<'_, H>, q: &[(String, String)]) -> Done {
    Ok((200, json!(p.places(&Ask::from_query(q)?, first(q, "zoom"), first(q, "fit") == Some("1")).await?)))
}

/// GET /photos/{id}
pub async fn do_photo<H: Hosting>(p: &Pages<'_, H>, id: &str) -> Done {
    Ok((200, json!(p.detail(id).await?)))
}

/// GET /photos/{id}/picture: `{why}`: `making`, `unreadable` or `none`.
pub async fn do_picture_state<H: Hosting>(p: &Pages<'_, H>, id: &str) -> Done {
    Ok((200, json!({"why": p.picture_state(id).await?})))
}

/// PUT /photos/{id}/favorite {on}
pub async fn do_favorite<H: Hosting>(p: &Pages<'_, H>, id: &str, body: &[u8]) -> Done {
    limit(body, MAX_ALBUM_BODY)?;
    Ok((200, json!({"favorite": p.favorite(id, body).await?})))
}

/// GET /kept: the person's favourites and own albums, of the pictures they may see now.
pub async fn do_export_kept<H: Hosting>(a: &Albums<'_, H>) -> Done {
    let mut items = a.db.kept(&a.who.id)?;
    let ids: Vec<String> = items.keys().cloned().collect();
    let visible = a.visible("", &ids).await?;
    items.retain(|id, _| visible.contains_key(id));
    Ok((200, kept::document(&items)))
}

/// POST /kept: takes in what was exported. A picture the person may not see gets nothing, a guest keeps no
/// favourites, and a profile that can't change albums makes none.
pub async fn do_import_kept<H: Hosting>(a: &Albums<'_, H>, body: &[u8]) -> Done {
    limit(body, kept::MAX_KEPT)?;
    if a.who.kind == "guest" {
        return Err(Fail::new(403, "PHOTOS403", "a guest can't keep favourites"));
    }
    let items = kept::read(body).ok_or_else(|| Fail::bad("that isn't a document of favourites and albums"))?;
    let ids: Vec<String> = items.keys().cloned().collect();
    let visible = a.visible("", &ids).await?;
    let most = (!a.who.admin).then_some(a.max_albums);
    let mut taken = 0;
    for (id, k) in &items {
        if let Some(info) = visible.get(id) {
            taken += a.db.take_kept(&a.who.id, id, &info.library, k, a.who.can_post(), most)?;
        }
    }
    Ok((200, json!({"taken": taken})))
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

macro_rules! pages {
    ($app:ident, $cx:ident, $p:ident) => {
        let who = who(&$cx)?;
        let db = $app.state.db()?;
        let host = CxHost(&$cx);
        let $p = Pages { db: &db, host: &host, who: &who, recent: &$app.recent };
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

async fn set_map_outline(witty::web::State(app): AppState, cx: Cx, body: Bytes) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_outline(&p, &body).await)
}

async fn get_me(cx: Cx) -> Result<Response, Fail> {
    let who = who(&cx)?;
    done(do_me(&CxHost(&cx), &who).await)
}

async fn list_libraries(witty::web::State(app): AppState, cx: Cx) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_libraries(&p).await)
}

async fn get_scan(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_scan_state(&p, &id).await)
}

async fn start_scan(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_scan(&p, &id).await)
}

async fn list_months(witty::web::State(app): AppState, cx: Cx, Query(q): Params) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_months(&p, &q).await)
}

async fn list_photos(witty::web::State(app): AppState, cx: Cx, Query(q): Params) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_photos(&p, &q).await)
}

async fn list_folders(witty::web::State(app): AppState, cx: Cx, Query(q): Params) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_folders(&p, &q).await)
}

async fn list_places(witty::web::State(app): AppState, cx: Cx, Query(q): Params) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_places(&p, &q).await)
}

async fn get_photo(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_photo(&p, &id).await)
}

async fn get_picture_state(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_picture_state(&p, &id).await)
}

async fn set_favorite(witty::web::State(app): AppState, cx: Cx, Path(id): Path<String>, body: Bytes) -> Result<Response, Fail> {
    pages!(app, cx, p);
    done(do_favorite(&p, &id, &body).await)
}

async fn export_kept(witty::web::State(app): AppState, cx: Cx) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_export_kept(&a).await)
}

async fn import_kept(witty::web::State(app): AppState, cx: Cx, body: Bytes) -> Result<Response, Fail> {
    albums!(app, cx, a);
    done(do_import_kept(&a, &body).await)
}

/// An original for someone: as it is, or without where it was taken when they may not see places.
pub async fn original_for(files: &impl scan::Files, item: &str, sees_places: bool) -> Result<scan::Original, Fail> {
    let o = scan::original(files, item).await?;
    if sees_places {
        return Ok(o);
    }
    let bytes = scan::cleaned(o.len, o.body).await?;
    Ok(scan::Original { len: bytes.len() as u64, body: bytes.into() })
}

/// What a photo's EXIF says, for someone.
pub async fn exif_for(files: &impl scan::Files, item: &str, index: i64, sees_places: bool) -> Result<serde_json::Map<String, Value>, Fail> {
    let mut fields = scan::exif(files, item, index).await?;
    if !sees_places {
        without_place(&mut fields);
    }
    Ok(fields)
}

/// A RAW file's preview for someone. It carries the camera's own notes, its place among them.
pub async fn preview_for(files: &impl scan::Files, item: &str, index: i64, sees_places: bool) -> Result<scan::Preview, Fail> {
    let p = scan::preview(files, item, index).await?;
    if sees_places {
        return Ok(p);
    }
    let bytes = scan::cleaned(p.len, p.body).await?;
    Ok(scan::Preview { len: bytes.len() as u64, body: bytes.into() })
}

/// GET /photos/{id}/original: the picture's first file, as the library holds it, for the page to save.
async fn get_original(cx: Cx, Path(id): Path<String>) -> Result<Response, Fail> {
    let who = who(&cx)?;
    let item = crate::albums::host_id(&id).ok_or_else(Fail::not_found)?;
    Ok(original_response(original_for(&CxFiles { cx: &cx, as_module: false }, item, who.sees_places).await?))
}

/// The bytes of an original, with the headers a download of it has.
pub fn original_response(o: scan::Original) -> Response {
    let h = [
        (header::CONTENT_TYPE, "application/octet-stream".to_owned()),
        (header::CONTENT_LENGTH, o.len.to_string()),
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_owned()),
    ];
    (StatusCode::OK, h, o.body).into_response()
}

/// Takes out of what a photo's EXIF says everything that says where.
pub fn without_place(fields: &mut serde_json::Map<String, Value>) {
    fields.retain(|k, _| {
        let k = k.to_lowercase();
        !["latitude", "longitude", "altitude", "gps", "location", "place"].iter().any(|w| k.contains(w))
    });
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
    let who = who(&cx)?;
    let (item, index) = file_of(&q)?;
    Ok(reply(200, &exif_for(&CxFiles { cx: &cx, as_module: false }, item, index, who.sees_places).await?))
}

/// GET /preview?item=[&file=]: the JPEG a camera RAW file carries.
async fn get_raw_preview(witty::web::State(app): AppState, cx: Cx, Query(q): Params) -> Result<Response, Fail> {
    let who = who(&cx)?;
    let (item, index) = file_of(&q)?;
    let files = CxFiles { cx: &cx, as_module: false };
    let p = match preview_for(&files, item, index, who.sees_places).await {
        Ok(p) => p,
        Err(e) => {
            // Once for each picture, by its path in the library.
            if app.state.db().is_ok_and(|db| db.first_warning(item).unwrap_or(false)) {
                let listed = scan::Files::files(&files, item).await.unwrap_or_default();
                let path = listed.into_iter().find(|f| f.index == index).map(|f| f.name).unwrap_or_default();
                tracing::warn!(cat = "library", item, path = %path, reason = %e.message, "a picture can't be made");
            }
            return Err(e);
        }
    };
    let h = [
        (header::CONTENT_TYPE, "image/jpeg".to_owned()),
        (header::CONTENT_LENGTH, p.len.to_string()),
        (header::CACHE_CONTROL, "private, no-store".to_owned()),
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
        .route("/map/outline", put(set_map_outline))
        .route("/me", get(get_me))
        .route("/kept", get(export_kept).post(import_kept))
        .route("/libraries", get(list_libraries))
        .route("/libraries/{id}/scan", get(get_scan).post(start_scan))
        .route("/photos", get(list_photos))
        .route("/photos/months", get(list_months))
        .route("/photos/folders", get(list_folders))
        .route("/photos/places", get(list_places))
        .route("/photos/{id}", get(get_photo))
        .route("/photos/{id}/favorite", put(set_favorite))
        .route("/photos/{id}/original", get(get_original))
        .route("/photos/{id}/picture", get(get_picture_state))
        .route("/exif", get(read_exif))
        .route("/preview", get(get_raw_preview))
        .with_state(app)
}
