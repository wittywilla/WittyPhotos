// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The module's tests, over a stand-in for
//! the server's Host API: two photo libraries (1 and 2) and a films library (9), the items in them,
//! who may see which, the accounts, and the module's settings. The stand-in counts its libraries and
//! pictures; the module is given their ids as text, as the host gives them.

use crate::albums::{Albums, MAX_ALBUMS_PER_ACCOUNT};
use crate::host::{Hosting, ItemInfo};
use crate::map::{online_map, valid_map_credit, valid_map_server, valid_map_squares};
use crate::model::{Album, Fail, MapSource, Who};
use crate::pages::{OUTLINE, Pages, ScanState};
use crate::photos::{BBox, Entry, Recent, clock_seconds, entry_of, year_month};
use crate::routes::{self, ROUTES, who_of};
use crate::scan::{self, FileRef, Files};
use crate::sources::{self, SOURCE_ALBUM, SOURCE_ALBUMS, SOURCE_FAVORITES, SOURCE_FORM, SOURCE_PLACES, SOURCE_TOOLS};
use crate::state::State;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use witty::module::{CommandRequest, Describe, Identify, Person, SourceRequest};
use witty::web::Body;

/// The server, as far as the module can tell.
struct Server {
    settings: Mutex<BTreeMap<String, Value>>,
    /// Item to its library.
    items: HashMap<i64, i64>,
    /// An account to the items it may not see.
    hidden: Mutex<HashMap<i64, HashSet<i64>>>,
    /// An account to the only libraries it may open (none listed: all).
    libs_of: Mutex<HashMap<i64, HashSet<i64>>>,
    /// The libraries the server was asked to scan.
    rescans: Mutex<Vec<i64>>,
    /// What each account set for itself.
    mine: Mutex<HashMap<i64, BTreeMap<String, Value>>>,
    /// How many pages of a library's pictures the server was asked for.
    pages: Mutex<usize>,
    /// The scans that are running, by library.
    scans: Mutex<HashMap<i64, ScanState>>,
}

/// What the server says of a picture. Library 1 is a plain run of pictures, one a day from the
/// first of March 2020; library 2 is a small trip: three pictures in March 2021 (two in Paris, one
/// in Sydney, in folders), two in April 2021 (the second a video at the top), and one with no date.
fn entry(id: i64, library: i64) -> Entry {
    let at = |clock: &str| clock_seconds(clock).unwrap();
    let mut e = Entry {
        id: id.to_string(),
        library: library.to_string(),
        title: format!("IMG_{id}"),
        width: 4000,
        height: 3000,
        file_name: format!("IMG_{id}.jpg"),
        ..Entry::default()
    };
    match id {
        1..=1200 => e.taken = at("2020-03-01T12:00:00") + (id - 1) * 86_400,
        2001 => (e.taken, e.folder, e.lat, e.lon) = (at("2021-03-10T09:00:00"), "Trip/Day1".into(), Some(48.8566), Some(2.3522)),
        2002 => (e.taken, e.folder, e.lat, e.lon) = (at("2021-03-10T09:30:00"), "Trip/Day1".into(), Some(48.8606), Some(2.3376)),
        2003 => (e.taken, e.folder, e.lat, e.lon) = (at("2021-03-20T18:00:00"), "Trip/Day2".into(), Some(-33.8688), Some(151.2093)),
        2004 => (e.taken, e.folder, e.make, e.model) = (at("2021-04-02T08:00:00"), "Trip".into(), "Acme".into(), "Cam 5".into()),
        2005 => (e.taken, e.video) = (at("2021-04-03T08:00:00"), true),
        2006 => {}
        _ => e.taken = at("2021-01-01T00:00:00"),
    }
    if id == 2001 {
        (e.lens, e.exposure, e.f_number, e.iso, e.focal_mm, e.alt, e.size) =
            ("24-70".into(), "1/250".into(), 2.8, 200.0, 35.0, 35.0, 4_000_000);
    }
    e
}

impl Server {
    fn sees(&self, user: i64, item: i64) -> bool {
        let Some(&lib) = self.items.get(&item) else { return false };
        // Films aren't WittyPhotos' to see.
        if lib == 9 || self.hidden.lock().unwrap().get(&user).is_some_and(|h| h.contains(&item)) {
            return false;
        }
        self.libs_of.lock().unwrap().get(&user).is_none_or(|only| only.contains(&lib))
    }
}

/// The number of an id, 0 for one the server never gave.
fn num(id: &str) -> i64 {
    id.parse().unwrap_or(0)
}

struct FakeHost {
    server: Arc<Server>,
    user: i64,
}

impl Hosting for FakeHost {
    async fn photo_libraries(&self) -> Result<Vec<String>, Fail> {
        Ok(vec!["1".into(), "2".into()])
    }

    async fn has_items(&self, library: &str) -> Result<bool, Fail> {
        Ok(self.server.items.iter().any(|(&id, &lib)| lib == num(library) && self.server.sees(self.user, id)))
    }

    async fn items(&self, ids: &[String]) -> Result<HashMap<String, ItemInfo>, Fail> {
        Ok(ids
            .iter()
            .filter(|id| self.server.sees(self.user, num(id)))
            .map(|id| {
                let library = self.server.items[&num(id)].to_string();
                (id.clone(), ItemInfo { library, title: format!("IMG_{id}"), poster: Some(format!("pic-{id}")) })
            })
            .collect())
    }

    async fn users(&self) -> HashMap<String, String> {
        [("1", "admin"), ("2", "ann"), ("3", "bob"), ("4", "kid")].into_iter().map(|(i, n)| (i.to_owned(), n.to_owned())).collect()
    }

    async fn settings(&self) -> Result<BTreeMap<String, Value>, Fail> {
        Ok(self.server.settings.lock().unwrap().clone())
    }

    async fn photo_library_names(&self) -> Result<Vec<(String, String)>, Fail> {
        let only = self.server.libs_of.lock().unwrap().get(&self.user).cloned();
        Ok([(1, "Family"), (2, "Trips")]
            .into_iter()
            .filter(|(id, _)| only.as_ref().is_none_or(|o| o.contains(id)))
            .map(|(i, n): (i64, _)| (i.to_string(), n.to_owned()))
            .collect())
    }

    async fn page(&self, library: &str, cursor: Option<String>) -> Result<(Vec<Entry>, Option<String>), Fail> {
        let library = num(library);
        *self.server.pages.lock().unwrap() += 1;
        let mut ids: Vec<i64> =
            self.server.items.iter().filter(|(id, lib)| **lib == library && self.server.sees(self.user, **id)).map(|(id, _)| *id).collect();
        ids.sort_unstable();
        let from: usize = cursor.map_or(0, |c| c.parse().unwrap());
        let end = ids.len().min(from + 500);
        let next = (end < ids.len()).then(|| end.to_string());
        Ok((ids[from..end].iter().map(|&id| entry(id, library)).collect(), next))
    }

    async fn entries(&self, ids: &[String]) -> Result<Vec<Entry>, Fail> {
        Ok(ids.iter().map(|id| num(id)).filter(|&id| self.server.sees(self.user, id)).map(|id| entry(id, self.server.items[&id])).collect())
    }

    async fn inside_date(&self, _: &Entry) -> Result<Option<String>, Fail> {
        Ok(None)
    }

    async fn readable(&self, _: &Entry) -> bool {
        true
    }

    async fn rescan(&self, library: &str) -> Result<(), Fail> {
        self.server.rescans.lock().unwrap().push(num(library));
        self.server.scans.lock().unwrap().insert(num(library), ScanState { scanning: true, ..ScanState::default() });
        Ok(())
    }

    async fn scan(&self, library: &str) -> Result<ScanState, Fail> {
        Ok(self.server.scans.lock().unwrap().get(&num(library)).cloned().unwrap_or_default())
    }

    async fn my_settings(&self) -> Result<BTreeMap<String, Value>, Fail> {
        Ok(self.server.mine.lock().unwrap().get(&self.user).cloned().unwrap_or_default())
    }

    async fn set_my_setting(&self, key: &str, value: Value) -> Result<(), Fail> {
        self.server.mine.lock().unwrap().entry(self.user).or_default().insert(key.to_owned(), value);
        Ok(())
    }
}

/// A person, as the host says it.
#[derive(Clone)]
struct P {
    id: i64,
    admin: bool,
    kind: &'static str,
    limited: bool,
    /// What the server says of them seeing places; `None`: nothing.
    places: Option<bool>,
}

const ADMIN: P = P { id: 1, admin: true, kind: "adult", limited: false, places: Some(true) };
const ANN: P = P { id: 2, admin: false, kind: "adult", limited: false, places: Some(true) };
const BOB: P = P { id: 3, admin: false, kind: "adult", limited: false, places: Some(true) };
const KID: P = P { id: 4, admin: false, kind: "kids", limited: false, places: Some(true) };
const GUEST: P = P { id: 5, admin: false, kind: "guest", limited: false, places: Some(true) };
const NOBODY: P = P { id: 0, admin: false, kind: "", limited: false, places: Some(true) };

impl P {
    fn person(&self) -> Option<Person> {
        (self.id > 0).then(|| Person {
            id: self.id.to_string(),
            name: format!("person {}", self.id),
            admin: self.admin,
            profile: Some(self.kind.to_owned()).filter(|k| !k.is_empty()),
            limited: self.limited,
            sees_places: self.places,
            ..Person::default()
        })
    }
}

struct TestApp {
    recent: Recent,
    state: State,
    server: Arc<Server>,
    max_albums: usize,
    dir: tempfile::TempDir,
}

impl TestApp {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut items: HashMap<i64, i64> = (1..=1200).map(|i| (i, 1)).collect();
        items.extend((2001..=2006).map(|i| (i, 2)));
        items.insert(9001, 9);
        let server = Arc::new(Server {
            settings: Mutex::default(),
            items,
            hidden: Mutex::default(),
            libs_of: Mutex::default(),
            rescans: Mutex::default(),
            mine: Mutex::default(),
            pages: Mutex::default(),
            scans: Mutex::default(),
        });
        let state = State::new(Some(dir.path().join("data")));
        Self { recent: Recent::default(), state, server, max_albums: MAX_ALBUMS_PER_ACCOUNT, dir }
    }

    fn hide(&self, user: i64, items: &[i64]) {
        self.server.hidden.lock().unwrap().insert(user, items.iter().copied().collect());
    }

    /// Runs a route as the server would pass it on: the method, the path with its query, a person
    /// and a body. Answers the status and the JSON (`{"error": ...}` for a refusal).
    async fn call(&self, method: &str, target: &str, u: &P, body: Option<Value>) -> (u16, Value) {
        let who = match who_of(u.person().as_ref()) {
            Ok(w) => w,
            Err(f) => return (f.status, json!({"error": f.message})),
        };
        let db = self.state.db().unwrap();
        let host = FakeHost { server: self.server.clone(), user: u.id };
        let a = Albums { db: &db, host: &host, who: &who, max_albums: self.max_albums };
        let p = Pages { db: &db, host: &host, who: &who, recent: &self.recent };
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let q: Vec<(String, String)> = query
            .split('&')
            .filter(|p| !p.is_empty())
            .map(|p| p.split_once('=').unwrap_or((p, "")))
            .map(|(k, v)| (k.into(), v.into()))
            .collect();
        let bytes = body.map(|b| serde_json::to_vec(&b).unwrap()).unwrap_or_default();
        let parts: Vec<&str> = path.trim_start_matches('/').split('/').collect();
        let done = match (method, parts.as_slice()) {
            ("GET", ["albums"]) => routes::do_list(&a, &q).await,
            ("POST", ["albums"]) => routes::do_create(&a, &bytes).await,
            ("PUT", ["albums", id]) => routes::do_update(&a, id, &bytes).await,
            ("DELETE", ["albums", id]) => routes::do_delete(&a, id),
            ("GET", ["albums", id, "items"]) => routes::do_items(&a, id).await,
            ("POST", ["albums", id, "items"]) => routes::do_add(&a, id, &bytes).await,
            ("DELETE", ["albums", id, "items"]) => routes::do_remove(&a, id, &bytes),
            ("GET", ["map"]) => routes::do_map(&host).await,
            ("PUT", ["map", "outline"]) => routes::do_outline(&p, &bytes).await,
            ("GET", ["me"]) => routes::do_me(&host, &who).await,
            ("GET", ["kept"]) => routes::do_export_kept(&a).await,
            ("GET", ["libraries"]) => routes::do_libraries(&p).await,
            ("GET", ["libraries", id, "scan"]) => routes::do_scan_state(&p, id).await,
            ("POST", ["libraries", id, "scan"]) => routes::do_scan(&p, id).await,
            ("GET", ["photos"]) => routes::do_photos(&p, &q).await,
            ("GET", ["photos", "months"]) => routes::do_months(&p, &q).await,
            ("GET", ["photos", "folders"]) => routes::do_folders(&p, &q).await,
            ("GET", ["photos", "places"]) => routes::do_places(&p, &q).await,
            ("GET", ["photos", id]) => routes::do_photo(&p, id).await,
            ("PUT", ["photos", id, "favorite"]) => routes::do_favorite(&p, id, &bytes).await,
            _ => panic!("{method} {target} isn't a route"),
        };
        match done {
            Ok(r) => r,
            Err(f) => (f.status, json!({"error": f.message})),
        }
    }

    async fn make(&self, u: &P, lib: i64, name: &str, shared: bool) -> Album {
        let (code, v) = self.call("POST", "/albums", u, Some(json!({"libraryId": lib.to_string(), "name": name, "shared": shared}))).await;
        assert_eq!(code, 201, "make {name}: {v}");
        serde_json::from_value(v).unwrap()
    }

    async fn albums(&self, target: &str, u: &P) -> Vec<Album> {
        let (code, v) = self.call("GET", target, u, None).await;
        assert_eq!(code, 200, "{target}: {v}");
        serde_json::from_value(v).unwrap()
    }

    async fn item_ids(&self, album: i64, u: &P) -> Vec<i64> {
        let (code, v) = self.call("GET", &format!("/albums/{album}/items"), u, None).await;
        assert_eq!(code, 200, "{v}");
        v["ids"].as_array().unwrap().iter().map(|i| num(i.as_str().unwrap())).collect()
    }
}

/// Ids as the pages send them.
fn ids(list: impl IntoIterator<Item = i64>) -> Value {
    json!({"ids": list.into_iter().map(|i| i.to_string()).collect::<Vec<_>>()})
}

#[tokio::test]
async fn nobody_signed_in() {
    let ta = TestApp::new();
    assert_eq!(ta.call("GET", "/albums?library=1", &NOBODY, None).await.0, 401);
}

#[tokio::test]
async fn albums_made_and_seen() {
    let ta = TestApp::new();
    let mine = ta.make(&ANN, 1, "  Summer  ", false).await;
    assert!(mine.name == "Summer" && mine.owner == "ann" && mine.library_id == "1" && mine.count == 0, "{mine:?}");
    let shared = ta.make(&ANN, 1, "Shared", true).await;
    ta.make(&ANN, 2, "Elsewhere", true).await;
    ta.call("POST", &format!("/albums/{}/items", shared.id), &ANN, Some(ids([1]))).await;
    // Bob sees the shared one only; ann both.
    let got = ta.albums("/albums?library=1", &BOB).await;
    assert!(got.len() == 1 && got[0].id == shared.id && got[0].owner == "ann", "bob: {got:?}");
    assert_eq!(ta.albums("/albums?library=1", &ANN).await.len(), 2, "ann");
    // Not a photo library, or none at all.
    for lib in ["9", "0", "x", "77"] {
        assert_eq!(ta.call("GET", &format!("/albums?library={lib}"), &ANN, None).await.0, 404, "library {lib}");
        let c = ta.call("POST", "/albums", &ANN, Some(json!({"libraryId": lib, "name": "x"}))).await.0;
        assert_eq!(c, 404, "make in {lib}");
    }
    // A profile with limits is shown a library only when it may see something in it.
    ta.server.libs_of.lock().unwrap().insert(6, HashSet::from([2]));
    let lim = P { id: 6, admin: false, kind: "adult", limited: true, places: Some(true) };
    assert_eq!(ta.call("GET", "/albums?library=1", &lim, None).await.0, 404, "limited");
    assert_eq!(ta.call("GET", "/albums?library=2", &lim, None).await.0, 200, "limited, its own library");
}

#[tokio::test]
async fn names_and_limits() {
    let mut ta = TestApp::new();
    for body in [
        json!({"libraryId": "1", "name": "  "}),
        json!({"libraryId": "1", "name": "a".repeat(201)}),
        json!({"libraryId": "1", "name": "a", "description": "d".repeat(4001)}),
    ] {
        assert_eq!(ta.call("POST", "/albums", &ANN, Some(body.clone())).await.0, 400, "{}", body["name"]);
    }
    assert_eq!(ta.call("POST", "/albums", &ANN, Some(json!("not an album"))).await.0, 400, "unreadable");
    ta.max_albums = 2;
    ta.make(&ANN, 1, "a", false).await;
    ta.make(&ANN, 1, "b", false).await;
    let (code, v) = ta.call("POST", "/albums", &ANN, Some(json!({"libraryId": "1", "name": "c"}))).await;
    assert!(code == 409 && v["error"] == "You have 2 albums, which is as many as one account can have. Remove some first.", "{code} {v}");
    // An administrator has no limit.
    for n in ["a", "b", "c"] {
        ta.make(&ADMIN, 1, n, false).await;
    }
}

#[tokio::test]
async fn kids_and_guests_only_look() {
    let ta = TestApp::new();
    let al = ta.make(&ANN, 1, "Shared", true).await;
    ta.call("POST", &format!("/albums/{}/items", al.id), &ANN, Some(ids([1, 2]))).await;
    for u in [KID, GUEST] {
        let (code, _) = ta.call("POST", "/albums", &u, Some(json!({"libraryId": "1", "name": "mine"}))).await;
        assert_eq!(code, 403, "{} makes", u.kind);
        for (m, p) in [("PUT", ""), ("DELETE", ""), ("POST", "/items"), ("DELETE", "/items")] {
            let (code, _) = ta.call(m, &format!("/albums/{}{p}", al.id), &u, Some(json!({"name": "x", "ids": ["1"]}))).await;
            assert_eq!(code, 403, "{} {m} {p}", u.kind);
        }
        let got = ta.albums("/albums?library=1", &u).await;
        assert!(got.len() == 1 && got[0].count == 2, "{} sees: {got:?}", u.kind);
        assert_eq!(ta.item_ids(al.id, &u).await.len(), 2, "{} items", u.kind);
    }
}

#[tokio::test]
async fn owner_or_admin_changes() {
    let ta = TestApp::new();
    let al = ta.make(&ANN, 1, "Ann's", true).await;
    let path = format!("/albums/{}", al.id);
    let cases = [
        ("PUT", "", Some(json!({"name": "Bob's now"}))),
        ("POST", "/items", Some(ids([1]))),
        ("DELETE", "/items", Some(ids([1]))),
        ("DELETE", "", None),
    ];
    for (m, p, body) in cases {
        assert_eq!(ta.call(m, &format!("{path}{p}"), &BOB, body).await.0, 404, "bob {m} {p}");
    }
    let (code, v) = ta.call("PUT", &path, &ADMIN, Some(json!({"name": "Renamed", "description": "by the admin", "shared": false}))).await;
    assert_eq!(code, 200, "admin: {v}");
    // Private now: bob doesn't see it at all.
    assert!(ta.albums("/albums?library=1", &BOB).await.is_empty());
    assert_eq!(ta.call("GET", &format!("{path}/items"), &BOB, None).await.0, 404, "bob items of a private album");
    let got = ta.albums("/albums?library=1", &ANN).await;
    assert!(got[0].name == "Renamed" && got[0].description == "by the admin" && !got[0].shared, "{:?}", got[0]);
    ta.call("POST", &format!("{path}/items"), &ANN, Some(ids([1]))).await;
    assert_eq!(ta.call("DELETE", &path, &ANN, None).await.0, 200);
    assert_eq!(ta.call("PUT", &path, &ANN, Some(json!({"name": "x"}))).await.0, 404, "gone");
    assert_eq!(ta.call("PUT", "/albums/x", &ANN, Some(json!({"name": "x"}))).await.0, 404, "bad id");
    // The pictures' links went with the album.
    assert_eq!(ta.state.db().unwrap().count("SELECT COUNT(*) FROM album_items"), 0);
}

#[tokio::test]
async fn items_visible_only() {
    let ta = TestApp::new();
    let al = ta.make(&ANN, 1, "Big", true).await;
    let items = format!("/albums/{}/items", al.id);
    // More than one host call's worth, with pictures of another library, films and nothing.
    let many = (1..=1100).chain([2001, 9001, 424_242]);
    ta.hide(2, &[7]); // ann may not see 7
    let (_, got) = ta.call("POST", &items, &ANN, Some(ids(many))).await;
    assert_eq!(got["added"], 1099, "added {got}");
    let (_, got) = ta.call("POST", &items, &ANN, Some(ids([1, 2]))).await;
    assert_eq!(got["added"], 0, "again: {got}");
    // Bob may not see 10; the album shows him one fewer, and never 10.
    ta.hide(3, &[10]);
    let got = ta.item_ids(al.id, &BOB).await;
    assert!(got.len() == 1098 && !got.contains(&10), "bob sees {}", got.len());
    assert_eq!(ta.albums("/albums?library=1", &BOB).await[0].count, 1098);
    for bad in [json!({"ids": []}), json!({"ids": vec!["1"; 2001]}), json!({"ids": ["a,b"]}), json!({"ids": [""]}), json!("x")] {
        assert_eq!(ta.call("POST", &items, &ANN, Some(bad.clone())).await.0, 400, "batch");
        assert_eq!(ta.call("DELETE", &items, &ANN, Some(bad)).await.0, 400, "remove batch");
    }
    assert_eq!(ta.call("DELETE", &items, &ANN, Some(ids([1, 2, 3]))).await.0, 200);
    let got = ta.item_ids(al.id, &ANN).await;
    assert!(got.len() == 1096 && !got.contains(&1), "after removing: {}", got.len());
}

#[tokio::test]
async fn newest_first_and_covers() {
    let ta = TestApp::new();
    let al = ta.make(&ANN, 1, "Trip", true).await;
    let items = format!("/albums/{}/items", al.id);
    for id in [5, 6, 7] {
        ta.call("POST", &items, &ANN, Some(ids([id]))).await;
    }
    assert_eq!(ta.item_ids(al.id, &ANN).await, [7, 6, 5]);
    let cover = |u: P| {
        let ta = &ta;
        async move { num(&ta.albums("/albums?library=1", &u).await[0].cover_id) }
    };
    assert_eq!(cover(ANN).await, 7, "newest");
    // A chosen cover, while the person may see it.
    let put = format!("/albums/{}", al.id);
    let (code, v) = ta.call("PUT", &put, &ANN, Some(json!({"name": "Trip", "shared": true, "coverId": "5"}))).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(cover(ANN).await, 5, "chosen");
    ta.hide(3, &[5, 7]);
    assert_eq!(cover(BOB).await, 6, "bob's cover");
    // Back to the newest; and covers from elsewhere are refused.
    ta.call("PUT", &put, &ANN, Some(json!({"name": "Trip", "shared": true, "coverId": ""}))).await;
    assert_eq!(cover(ANN).await, 7, "reset");
    for c in [2001, 9001, 999_999] {
        assert_eq!(ta.call("PUT", &put, &ANN, Some(json!({"name": "Trip", "coverId": c.to_string()}))).await.0, 400, "cover {c}");
    }
    ta.hide(2, &[6]);
    assert_eq!(ta.call("PUT", &put, &ANN, Some(json!({"name": "Trip", "coverId": "6"}))).await.0, 400, "a cover ann can't see");
}

#[tokio::test]
async fn albums_holding_an_item() {
    let ta = TestApp::new();
    let a1 = ta.make(&ANN, 1, "One", false).await;
    ta.make(&ANN, 1, "Two", false).await;
    ta.call("POST", &format!("/albums/{}/items", a1.id), &ANN, Some(ids([42]))).await;
    let got = ta.albums("/albums?library=1&item=42", &ANN).await;
    assert!(got.len() == 1 && got[0].id == a1.id, "{got:?}");
    assert_eq!(ta.albums("/albums?library=1&item=none-such", &ANN).await.len(), 0);
    assert_eq!(ta.call("GET", "/albums?library=1&item=a,b", &ANN, None).await.0, 400, "not an id");
}

#[tokio::test]
async fn map() {
    let ta = TestApp::new();
    let get = || async { serde_json::from_value::<MapSource>(ta.call("GET", "/map", &GUEST, None).await.1).unwrap() };
    // The person's own choice of the outline comes with it.
    assert_eq!(ta.call("GET", "/map", &ANN, None).await.1["outline"], false);
    assert_eq!(get().await, MapSource::default(), "default");
    let set = |k: &str, v: Value| {
        ta.server.settings.lock().unwrap().insert(k.to_owned(), v);
    };
    set("mapOnline", json!(true));
    assert_eq!(get().await, MapSource::default(), "on, with no server named");
    set("mapServer", json!("https://tiles.example.org/"));
    set("mapSquares", json!("/{z}/{x}/{y}.png"));
    set("mapAttribution", json!("© Example contributors"));
    let m = get().await;
    assert!(m.tiles == "https://tiles.example.org/{z}/{x}/{y}.png" && m.attribution == "© Example contributors", "on: {m:?}");
    set("mapAttribution", json!("<img src=x onerror=alert(1)>"));
    let m = get().await;
    assert!(m.attribution.is_empty() && !m.tiles.is_empty(), "bad credit: {m:?}");
    set("mapOnline", json!(false));
    assert_eq!(get().await, MapSource::default(), "off");
    set("mapOnline", json!(true));
    set("mapServer", json!("http://tiles.example.org"));
    assert!(get().await.tiles.is_empty(), "not https");
    set("mapServer", json!("https://tiles.example.org"));
    set("mapSquares", json!("/{z}/{x}.png"));
    assert!(get().await.tiles.is_empty(), "no row");
    // Nobody signed in is refused: the route is for people with an account.
    assert_eq!(ta.call("GET", "/map", &NOBODY, None).await.0, 401);
}

#[test]
fn valid_map_addresses_and_credit() {
    // A server is a name on the internet, over https: the rule the host has for what a view may load.
    for (v, want) in [
        ("https://tiles.example.org", true),
        ("https://Tiles.example.org:8443/styles/plain/", true),
        ("", false),
        ("http://tiles.example.org", false),
        ("https://tiles", false),
        ("https://192.168.1.2", false),
        ("https://0x7f.1", false),
        ("https://[::1]", false),
        ("https://nas.local", false),
        ("https://tiles.home.arpa", false),
        ("https://someone@tiles.example.org", false),
        ("https://{s}.example.org", false),
        ("https://tiles..org", false),
        ("https://tiles.example.org:0", false),
        ("https://tiles.example.org/?key=1", false),
        ("https://tiles.example.org/\"><script>", false),
    ] {
        assert_eq!(valid_map_server(v), want, "{v:?}");
    }
    for (v, want) in [
        ("/{z}/{x}/{y}.png", true),
        ("/{z}/{y}/{x}@2x.png?key=1", true),
        ("/{z}/{x}.png", false),
        ("{z}/{x}/{y}.png", false),
        ("//elsewhere.example.org/{z}/{x}/{y}.png", false),
        ("/{z}/{x}/{y}.png'", false),
        ("/{z}/{x}/{y} .png", false),
    ] {
        assert_eq!(valid_map_squares(v), want, "{v:?}");
    }
    assert!(!valid_map_squares(&format!("/{}{{z}}/{{x}}/{{y}}", "a".repeat(400))));
    assert!(!valid_map_credit("a\nb") && !valid_map_credit(&"a".repeat(201)) && valid_map_credit("© Example contributors"));
    assert_eq!(online_map(&BTreeMap::new()), MapSource::default());
}

#[tokio::test]
async fn events_forget() {
    let ta = TestApp::new();
    ta.make(&ANN, 1, "Ann's", true).await;
    let bobs = ta.make(&BOB, 1, "Bob's", true).await;
    ta.call("POST", &format!("/albums/{}/items", bobs.id), &BOB, Some(ids([1]))).await;
    ta.make(&BOB, 2, "Bob's work", true).await;
    // An account that goes, and a library an administrator removes; other events change nothing.
    ta.state.heard("user.deleted", &json!({"user": "2"})).unwrap();
    ta.state.heard("something.else", &json!({"user": 3})).unwrap();
    ta.state.heard("library.removed", &json!({"library": "1", "kind": "movies"})).unwrap();
    assert_eq!(
        ta.state.db().unwrap().count("SELECT COUNT(*) FROM albums WHERE library_id = 1"),
        1,
        "a library of another kind is not ours"
    );
    ta.state.heard("library.removed", &json!({"library": "nonsense", "kind": "photos"})).unwrap();
    ta.state.heard("library.removed", &json!({"kind": "photos"})).unwrap();
    assert_eq!(ta.state.db().unwrap().count("SELECT COUNT(*) FROM albums"), 2, "no library named, nothing forgotten");
    ta.state.heard("library.removed", &json!({"library": "2", "kind": "photos"})).unwrap();
    let got = ta.albums("/albums?library=1", &ADMIN).await;
    assert!(got.len() == 1 && got[0].name == "Bob's", "{got:?}");
    assert_eq!(ta.state.db().unwrap().count("SELECT COUNT(*) FROM albums WHERE library_id = 2"), 0, "library 2 kept some");
}

#[tokio::test]
async fn uninstall() {
    let ta = TestApp::new();
    ta.make(&ANN, 1, "a", false).await;
    let folder = ta.dir.path().join("data");
    ta.state.uninstall(false).unwrap();
    assert!(folder.exists(), "kept data went");
    ta.state.uninstall(true).unwrap();
    assert!(!folder.exists(), "its folder stayed");
    assert_eq!(ta.state.db().err().map(|f| f.status), Some(503), "it still answers, and says so");
}

#[tokio::test]
async fn sources() {
    let ta = TestApp::new();
    let al = ta.make(&ANN, 1, "Holiday", true).await;
    ta.call("POST", &format!("/albums/{}/items", al.id), &ANN, Some(ids([3, 4, 5]))).await;
    let db = ta.state.db().unwrap();
    let bob = Who { id: "3".into(), kind: "adult".into(), ..Who::default() };
    ta.hide(3, &[4]);
    let host = FakeHost { server: ta.server.clone(), user: 3 };
    let req = |pairs: &[(&str, Value)], limit: Option<i64>| SourceRequest {
        params: pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect(),
        limit,
        ..SourceRequest::default()
    };
    let ans = sources::answer(&db, &host, Some(&bob), SOURCE_ALBUMS, &req(&[("library", json!(1.0))], None)).await.unwrap();
    assert_eq!(ans.items.len(), 1, "{ans:?}");
    let it = &ans.items[0];
    let text = |k: &str| it[k].as_str().unwrap_or_default().to_owned();
    assert!(
        text("title") == "Holiday"
            && it["count"] == 2
            && text("subtitle") == "2 pictures · from ann"
            && text("route").starts_with("/page/wittyphotos-album?item=")
            && it["images"] == json!({"poster": "/api/v2/pictures/pic-5"}),
        "{it:?}"
    );
    assert!(text("route").ends_with("&name=Holiday"), "{}", text("route"));
    let one = req(&[("album", json!(al.id.to_string()))], Some(1));
    let ans = sources::answer(&db, &host, Some(&bob), SOURCE_ALBUM, &one).await.unwrap();
    assert!(ans.items.len() == 1 && ans.total == Some(2) && ans.next.is_some(), "{ans:?}");
    let it = &ans.items[0];
    assert!(it["kind"] == "photo" && it["route"] == "/item/5" && it["title"] == "IMG_5", "{it:?}");
    // The next page holds the rest, and no more after it.
    let rest = SourceRequest { cursor: ans.next.clone(), ..one.clone() };
    let ans = sources::answer(&db, &host, Some(&bob), SOURCE_ALBUM, &rest).await.unwrap();
    assert!(ans.items.len() == 1 && ans.items[0]["route"] == "/item/3" && ans.next.is_none(), "{ans:?}");
    // Nobody, a library that isn't a photo library, and an album that isn't the person's to see.
    let lib1 = req(&[("library", json!(1))], None);
    assert!(sources::answer(&db, &host, None, SOURCE_ALBUMS, &lib1).await.unwrap().items.is_empty(), "nobody");
    let films = req(&[("library", json!(9))], None);
    assert!(sources::answer(&db, &host, Some(&bob), SOURCE_ALBUMS, &films).await.unwrap().items.is_empty(), "films");
    ta.call("PUT", &format!("/albums/{}", al.id), &ANN, Some(json!({"name": "Holiday", "shared": false}))).await;
    let private = req(&[("album", json!(al.id))], None);
    assert!(sources::answer(&db, &host, Some(&bob), SOURCE_ALBUM, &private).await.unwrap().items.is_empty(), "private");
    // The page size: 60 when none is said or it is out of range.
    let big = ta.make(&ANN, 1, "Big", true).await;
    ta.call("POST", &format!("/albums/{}/items", big.id), &ANN, Some(ids(1..=300))).await;
    for (limit, rows) in [(None, 60), (Some(0), 60), (Some(201), 60), (Some(200), 200), (Some(7), 7)] {
        let r = req(&[("album", json!(big.id))], limit);
        let ans = sources::answer(&db, &host, Some(&bob), SOURCE_ALBUM, &r).await.unwrap();
        assert_eq!((ans.items.len(), ans.total), (rows, Some(299)), "limit {limit:?}");
    }
}

/// Every route of `api.json` is one the module answers, and the other way round.
#[test]
fn integration_routes() {
    let api: Value = serde_json::from_str(include_str!("../../../api.json")).unwrap();
    let mut documented = vec![];
    for (path, item) in api["paths"].as_object().unwrap() {
        for (method, op) in item.as_object().unwrap() {
            documented.push((method.to_uppercase(), path.clone(), op["operationId"].as_str().unwrap().to_owned()));
            assert_eq!(op["x-witty-auth"], "user", "{method} {path}");
        }
    }
    let mut answered: Vec<_> = ROUTES.iter().map(|(m, p, o)| ((*m).to_owned(), (*p).to_owned(), (*o).to_owned())).collect();
    documented.sort();
    answered.sort();
    assert_eq!(documented, answered);
}

/// The refusals for who is asking.
#[test]
fn who_is_asking() {
    assert_eq!(who_of(None).unwrap_err().status, 401);
    let ann = ANN.person();
    let w = who_of(ann.as_ref()).unwrap();
    assert!(w.can_post() && !w.limited && w.id == "2");
    for (u, can) in [(ADMIN, true), (KID, false), (GUEST, false), (P { kind: "", ..ANN }, true)] {
        assert_eq!(who_of(u.person().as_ref()).unwrap().can_post(), can, "{}", u.kind);
    }
    let lim = P { limited: true, ..ANN };
    assert!(who_of(lim.person().as_ref()).unwrap().limited);
}

/// A body over what a route takes is refused with 413, before it is looked at.
#[tokio::test]
async fn bodies_over_the_limit_are_refused() {
    let ta = TestApp::new();
    let al = ta.make(&ANN, 1, "a", false).await;
    let fat = json!({"libraryId": "1", "name": "x", "description": "d".repeat(20_000)});
    assert_eq!(ta.call("POST", "/albums", &ANN, Some(fat.clone())).await.0, 413);
    assert_eq!(ta.call("PUT", &format!("/albums/{}", al.id), &ANN, Some(fat)).await.0, 413);
    let ids: Vec<String> = vec!["1000000000".into(); 30_000];
    assert_eq!(ta.call("POST", &format!("/albums/{}/items", al.id), &ANN, Some(json!({"ids": ids}))).await.0, 413);
    assert_eq!(ta.call("DELETE", &format!("/albums/{}/items", al.id), &ANN, Some(json!({"ids": ids}))).await.0, 413);
}

/// The manifest tells the server which files are RAW without starting the module, so it must list
/// exactly what the crate knows.
#[test]
fn manifest_lists_raw_extensions() {
    let m: Value = serde_json::from_str(include_str!("../../../witty.json")).unwrap();
    let listed: Vec<&str> = m["extends"]["scan"]["extensions"].as_array().unwrap().iter().map(|e| e.as_str().unwrap()).collect();
    for e in &listed {
        assert!(witty_photo_meta::RAW_EXTENSIONS.contains(e), "the manifest lists {e}, which is_raw doesn't know");
    }
    for e in witty_photo_meta::RAW_EXTENSIONS {
        assert!(listed.contains(e), "is_raw knows {e}, which the manifest doesn't list");
    }
    assert_eq!(listed.len(), 25);
}

/// What the manifest says it is and asks for, matching what the program does.
#[test]
fn manifest_matches_the_program() {
    let m: Value = serde_json::from_str(include_str!("../../../witty.json")).unwrap();
    assert!(m["id"] == "wittyphotos" && m["api"] == "7" && m["version"] == env!("CARGO_PKG_VERSION"), "{}", m["id"]);
    assert_eq!(m["server"], ">=0.10.0-alpha <0.11.0");
    assert_eq!(m["categories"], json!(["photos"]));
    let caps: Vec<&str> = m["permissions"].as_array().unwrap().iter().map(|p| p["capability"].as_str().unwrap()).collect();
    assert_eq!(
        caps,
        ["data", "library.read", "library.write", "media.read", "users.read"],
        "no network: the module reaches nothing outside"
    );
    for p in m["permissions"].as_array().unwrap() {
        assert!(!p["why"].as_str().unwrap().is_empty());
    }
    let scan = &m["extends"]["scan"];
    assert!(scan["describe"] == true && scan["identify"] == true && scan["libraryKinds"] == json!(["photos"]));
    assert_eq!(m["data"]["format"], 1);
    assert_eq!(m["data"]["backup"], "library");
    assert_eq!(m["data"]["uninstall"], "ask");
    let events: Vec<String> = m["events"]["subscribe"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e.as_str().or_else(|| e["type"].as_str()).unwrap().to_owned())
        .collect();
    assert_eq!(events, ["user.deleted", "library.removed", "library.scan.finished"]);
    assert_eq!(m["routes"], "api.json");
    assert_eq!(m["settings"], "settings.json");
    assert!(m["processes"]["main"]["limits"]["memory"].as_str().is_some());
}

// ---- The pages

fn rows(v: &Value) -> Vec<(i64, i64)> {
    v.as_array().unwrap().iter().map(|m| (m["ym"].as_i64().unwrap(), m["count"].as_i64().unwrap())).collect()
}

fn ids_of(v: &Value) -> Vec<i64> {
    v["photos"].as_array().unwrap().iter().map(|p| num(p["id"].as_str().unwrap())).collect()
}

#[test]
fn clocks_and_months() {
    // A camera's clock as seconds, and the month it falls in, across the leap day and the new year.
    for (clock, ym) in [
        ("2020-02-29T23:59:59", 202_002),
        ("2020-03-01T00:00:00", 202_003),
        ("2021-12-31T23:59:59", 202_112),
        ("1999-01-01T00:00:00", 199_901),
    ] {
        assert_eq!(year_month(clock_seconds(clock).unwrap()), ym, "{clock}");
    }
    assert_eq!(clock_seconds("1970-01-02T00:00:00"), Some(86_400));
    for bad in ["", "2020-13-01T00:00:00", "2020-02", "not a time at all!!", "2020-02-29T25:00:00"] {
        assert!(clock_seconds(bad).is_none(), "{bad:?}");
    }
    assert_eq!(year_month(0), 0);
}

#[test]
fn entries_read_what_the_server_says() {
    use witty::host::{Item, ItemFile};
    let fields = |pairs: &[(&str, Value)]| pairs.iter().map(|(k, v)| ((*k).to_owned(), v.clone())).collect();
    let item = Item {
        id: "7".into(),
        library: "2".into(),
        kind: "photo".into(),
        title: "Beach".into(),
        files: vec![ItemFile {
            index: 0,
            name: "Trip/Day1/IMG_7.NEF".into(),
            size: 99,
            path: "Trip/Day1/IMG_7.NEF".into(),
            ..Default::default()
        }],
        fields: fields(&[
            ("wittyphotos.taken", json!("2021-03-10T09:00:00")),
            ("wittyphotos.latitude", json!(48.5)),
            ("wittyphotos.longitude", json!(2.5)),
            ("wittyphotos.width", json!(6000)),
            ("make", json!("Acme")),
        ]),
        ..Item::default()
    };
    let e = crate::photos::entry_of(&item).unwrap();
    assert_eq!((e.id.as_str(), e.library.as_str(), e.folder.as_str(), e.file_name.as_str()), ("7", "2", "Trip/Day1", "IMG_7.NEF"));
    assert!(e.raw && !e.video && e.width == 6000 && e.make == "Acme" && e.lat == Some(48.5), "{e:?}");
    assert_eq!(year_month(e.taken), 202_103);
    // A place outside the Earth, and an item without an id, are left out.
    let odd = Item { fields: fields(&[("latitude", json!(120.0)), ("longitude", json!(5.0))]), ..item.clone() };
    assert_eq!(crate::photos::entry_of(&odd).unwrap().lat, None);
    // A host without a server names a picture by its folder and file.
    let named = Item { id: "folder-1a2b-3c4d".into(), library: "folder-1a2b".into(), ..item.clone() };
    assert_eq!(crate::photos::entry_of(&named).unwrap().id, "folder-1a2b-3c4d");
    assert!(crate::photos::entry_of(&Item { id: String::new(), ..item }).is_none());
}

/// PHO-019: the timeline's months, newest first, and the pictures of each; PHO-018: nothing of
/// another library, a film, or what the person can't see.
#[tokio::test]
async fn timeline_months_and_pages() {
    let ta = TestApp::new();
    let (code, v) = ta.call("GET", "/photos/months?library=2", &ANN, None).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(rows(&v), [(202_104, 2), (202_103, 3), (0, 1)], "the undated come last");
    let (_, v) = ta.call("GET", "/photos?library=2&ym=202103", &ANN, None).await;
    assert_eq!(ids_of(&v), [2003, 2002, 2001], "newest first");
    assert_eq!(v["nextCursor"], "");
    let p = &v["photos"][2];
    assert!(p["title"] == "IMG_2001" && p["kind"] == "photo" && p["width"] == 4000 && p["favorite"] == false, "{p}");
    let (_, v) = ta.call("GET", "/photos?library=2&ym=202104", &ANN, None).await;
    assert_eq!(v["photos"][0]["kind"], "video");
    let (_, v) = ta.call("GET", "/photos?library=2&ym=0", &ANN, None).await;
    assert_eq!(ids_of(&v), [2006]);
    // A long library comes in pages of the size asked for, every picture once.
    let mut seen = vec![];
    let mut target = "/photos?library=1&limit=500".to_owned();
    loop {
        let (code, v) = ta.call("GET", &target, &ANN, None).await;
        assert_eq!(code, 200, "{v}");
        seen.extend(ids_of(&v));
        match v["nextCursor"].as_str().unwrap() {
            "" => break,
            c => target = format!("/photos?library=1&limit=500&cursor={c}"),
        }
    }
    assert!(
        seen.len() == 1200 && seen[0] == 1200 && seen[1199] == 1 && seen.iter().collect::<HashSet<_>>().len() == 1200,
        "{}",
        seen.len()
    );
    let (_, v) = ta.call("GET", "/photos/months?library=1", &ANN, None).await;
    assert_eq!(rows(&v).iter().map(|r| r.1).sum::<i64>(), 1200);
    assert!(rows(&v).windows(2).all(|w| w[0].0 > w[1].0), "newest first: {v}");
    // What the person can't see isn't counted, and a library read once isn't read again at once.
    ta.hide(3, &[2001, 2002]);
    let (_, v) = ta.call("GET", "/photos/months?library=2", &BOB, None).await;
    assert_eq!(rows(&v), [(202_104, 2), (202_103, 1), (0, 1)]);
    let before = *ta.server.pages.lock().unwrap();
    ta.call("GET", "/photos?library=2&ym=202104", &BOB, None).await;
    ta.call("GET", "/photos/folders?library=2", &BOB, None).await;
    assert_eq!(*ta.server.pages.lock().unwrap(), before, "asked the server again");
    // Not a photo library, no library, a library the person can't open, nobody, and mistakes.
    for target in ["/photos/months?library=9", "/photos/months", "/photos?library=77", "/photos/folders?library=x"] {
        assert_eq!(ta.call("GET", target, &ANN, None).await.0, 404, "{target}");
    }
    ta.server.libs_of.lock().unwrap().insert(6, HashSet::from([2]));
    let lim = P { id: 6, admin: false, kind: "adult", limited: true, places: Some(true) };
    assert_eq!(ta.call("GET", "/photos/months?library=1", &lim, None).await.0, 404, "a library the profile may not open");
    assert_eq!(ta.call("GET", "/photos/months?library=2", &lim, None).await.0, 200);
    assert_eq!(ta.call("GET", "/photos/months?library=2", &NOBODY, None).await.0, 401);
    for bad in ["limit=x", "cursor=x", "ym=x", "bbox=1,2,3", "album=x"] {
        assert_eq!(ta.call("GET", &format!("/photos?library=2&{bad}"), &ANN, None).await.0, 400, "{bad}");
    }
}

/// The page asks who is looking, to know what to offer: albums for grown-ups, hearts for all but guests.
#[tokio::test]
async fn me() {
    let ta = TestApp::new();
    for (u, post, react) in [(ANN, true, true), (KID, false, true), (GUEST, false, false), (ADMIN, true, true)] {
        let (code, v) = ta.call("GET", "/me", &u, None).await;
        assert!(
            code == 200
                && v["id"].as_str() == Some(u.id.to_string().as_str())
                && v["canPost"] == post
                && v["canReact"] == react
                && v["admin"] == u.admin,
            "{} {v}",
            u.kind
        );
    }
    assert_eq!(ta.call("GET", "/me", &NOBODY, None).await.0, 401);
}

/// PHO-018 (the libraries a person opens), PHO-020 (search), PHO-025 (folders).
#[tokio::test]
async fn libraries_search_and_folders() {
    let ta = TestApp::new();
    let (_, v) = ta.call("GET", "/libraries", &ANN, None).await;
    assert_eq!(v, json!([{"id": "1", "name": "Family"}, {"id": "2", "name": "Trips"}]));
    ta.server.libs_of.lock().unwrap().insert(3, HashSet::from([2]));
    let (_, v) = ta.call("GET", "/libraries", &BOB, None).await;
    assert_eq!(v, json!([{"id": "2", "name": "Trips"}]), "only the libraries the person may open");
    assert_eq!(ta.call("GET", "/libraries", &NOBODY, None).await.0, 401);
    // Words match a picture's name, folder or camera, all of them.
    for (q, want) in [("day1", vec![2002, 2001]), ("ACME", vec![2004]), ("cam", vec![2004]), ("img_2003", vec![2003]), ("nothing", vec![])]
    {
        let (code, v) = ta.call("GET", &format!("/photos?library=2&search={q}"), &ANN, None).await;
        assert_eq!((code, ids_of(&v)), (200, want), "{q}");
    }
    let (_, v) = ta.call("GET", "/photos/months?library=2&search=trip", &ANN, None).await;
    assert_eq!(rows(&v), [(202_104, 1), (202_103, 3)]);
    // Folders: the top one has no name; each with the newest as its cover.
    let (_, v) = ta.call("GET", "/photos/folders?library=2", &ANN, None).await;
    let f: Vec<(String, i64, i64)> = v
        .as_array()
        .unwrap()
        .iter()
        .map(|r| (r["folder"].as_str().unwrap().to_owned(), r["count"].as_i64().unwrap(), num(r["coverId"].as_str().unwrap())))
        .collect();
    assert_eq!(f, [("".into(), 2, 2005), ("Trip".into(), 1, 2004), ("Trip/Day1".into(), 2, 2002), ("Trip/Day2".into(), 1, 2003)]);
    let (_, v) = ta.call("GET", "/photos?library=2&folder=Trip/Day1", &ANN, None).await;
    assert_eq!(ids_of(&v), [2002, 2001], "a folder's own pictures, not its sub-folders'");
    // The top folder's pictures are those in no folder, the dated first.
    let (_, v) = ta.call("GET", "/photos?library=2&folder=", &ANN, None).await;
    assert_eq!(ids_of(&v), [2005, 2006]);
}

/// PHO-021 (favourites) and PHO-031 (the heart on a picture): each person's own, undone on request,
/// never for what they can't see, and gone with the account.
#[tokio::test]
async fn favourites() {
    let ta = TestApp::new();
    let put = |id: i64, on: bool, u: P| {
        let ta = &ta;
        async move { ta.call("PUT", &format!("/photos/{id}/favorite"), &u, Some(json!({"on": on}))).await }
    };
    assert_eq!(put(2001, true, ANN).await, (200, json!({"favorite": true})));
    assert_eq!(put(2003, true, ANN).await.0, 200);
    assert_eq!(put(2003, true, ANN).await.0, 200, "again is fine");
    put(2002, true, BOB).await;
    let fav = |u: P| {
        let ta = &ta;
        async move { ids_of(&ta.call("GET", "/photos?library=2&favorites=1", &u, None).await.1) }
    };
    assert_eq!(fav(ANN).await, [2003, 2001]);
    assert_eq!(fav(BOB).await, [2002], "each person's own");
    let (_, v) = ta.call("GET", "/photos/months?library=2&favorites=1", &ANN, None).await;
    assert_eq!(rows(&v), [(202_103, 2)]);
    let (_, v) = ta.call("GET", "/photos?library=2&ym=202103", &ANN, None).await;
    assert_eq!(v["photos"].as_array().unwrap().iter().map(|p| p["favorite"].as_bool().unwrap()).collect::<Vec<_>>(), [true, false, true]);
    assert_eq!(put(2001, false, ANN).await.1, json!({"favorite": false}));
    assert_eq!(fav(ANN).await, [2003]);
    // Refused: a guest, a picture of a film library, one that can't be seen, nobody, and a bad body.
    assert_eq!(put(2001, true, GUEST).await.0, 403);
    assert_eq!(put(9001, true, ANN).await.0, 404);
    ta.hide(2, &[2004]);
    assert_eq!(put(2004, true, ANN).await.0, 404);
    assert_eq!(put(2001, true, NOBODY).await.0, 401);
    assert_eq!(ta.call("PUT", "/photos/2001/favorite", &ANN, Some(json!({"on": "yes"}))).await.0, 400);
    // The favourites with an album: both must hold.
    let al = ta.make(&ANN, 2, "Paris", false).await;
    ta.call("POST", &format!("/albums/{}/items", al.id), &ANN, Some(ids([2001, 2003]))).await;
    let (_, v) = ta.call("GET", &format!("/photos?library=2&album={}", al.id), &ANN, None).await;
    assert_eq!(ids_of(&v), [2003, 2001], "an album's pictures");
    let (_, v) = ta.call("GET", &format!("/photos?library=2&album={}&favorites=1", al.id), &ANN, None).await;
    assert_eq!(ids_of(&v), [2003]);
    assert_eq!(ta.call("GET", &format!("/photos?library=2&album={}", al.id), &BOB, None).await.0, 404, "a private album");
    assert_eq!(ta.call("GET", &format!("/photos?library=1&album={}", al.id), &ANN, None).await.0, 404, "an album of another library");
    // The account goes, and so do its favourites, and a library the server lost takes its own.
    ta.state.heard("user.deleted", &json!({"user": "3"})).unwrap();
    assert_eq!(fav(BOB).await, Vec::<i64>::new());
    ta.state.heard("library.removed", &json!({"library": "2", "kind": "photos"})).unwrap();
    assert_eq!(ta.state.db().unwrap().count("SELECT COUNT(*) FROM favorites"), 0);
}

/// PHO-033: one picture's details, for the person who may see it.
#[tokio::test]
async fn photo_details() {
    let ta = TestApp::new();
    let (code, v) = ta.call("GET", "/photos/2001", &ANN, None).await;
    assert_eq!(code, 200, "{v}");
    assert!(
        v["title"] == "IMG_2001"
            && v["fileName"] == "IMG_2001.jpg"
            && v["folder"] == "Trip/Day1"
            && v["sizeBytes"] == 4_000_000
            && v["exposure"] == "1/250"
            && v["fNumber"] == 2.8
            && v["iso"] == 200.0
            && v["focalMm"] == 35.0
            && v["lens"] == "24-70"
            && v["lat"] == 48.8566
            && v["lon"] == 2.3522
            && v["alt"] == 35.0
            && v["favorite"] == false,
        "{v}"
    );
    let (_, none) = ta.call("GET", "/photos/2004", &ANN, None).await;
    assert!(none.get("lat").is_none() && none["make"] == "Acme" && none["model"] == "Cam 5", "{none}");
    ta.hide(3, &[2001]);
    for (id, who) in [(2001, BOB), (9001, ANN), (424_242, ANN)] {
        assert_eq!(ta.call("GET", &format!("/photos/{id}"), &who, None).await.0, 404, "{id}");
    }
    assert_eq!(ta.call("GET", "/photos/x", &ANN, None).await.0, 404);
    assert_eq!(ta.call("GET", "/photos/2001", &NOBODY, None).await.0, 401);
}

/// PHO-034: the map's groups split as it zooms, only pictures with a place are on it, and the
/// start view comes from where they all are.
#[tokio::test]
async fn map_groups() {
    let ta = TestApp::new();
    let places = |q: &str, u: P| {
        let ta = &ta;
        let target = format!("/photos/places?library=2{q}");
        async move { ta.call("GET", &target, &u, None).await }
    };
    // Zoomed out, the two in Paris are one pin and Sydney another; zoomed in, three.
    let (code, v) = places("&zoom=0", ANN).await;
    assert_eq!(code, 200, "{v}");
    let c = v["clusters"].as_array().unwrap();
    assert_eq!(c.len(), 2, "{v}");
    assert_eq!((c[0]["count"].as_i64(), c[0]["coverId"].as_str()), (Some(2), Some("2002")), "the newest of the two");
    assert!(
        c[0]["south"].as_f64().unwrap() < c[0]["north"].as_f64().unwrap() && c[0]["from"].as_i64().unwrap() < c[0]["to"].as_i64().unwrap(),
        "{}",
        c[0]
    );
    assert_eq!(c[1]["count"], 1);
    assert_eq!(v["truncated"], false);
    assert_eq!(places("&zoom=14", ANN).await.1["clusters"].as_array().unwrap().len(), 3);
    // Only what is in the box; one that crosses the date line takes both sides.
    let (_, v) = places("&zoom=14&bbox=40,0,60,10", ANN).await;
    assert_eq!(v["clusters"].as_array().unwrap().len(), 2, "Paris only");
    let (_, v) = places("&zoom=14&bbox=-50,100,-20,-170", ANN).await;
    assert_eq!(v["clusters"].as_array().unwrap().len(), 1, "Sydney, across the date line: {v}");
    // Where every one of them is, to start the map around.
    let (_, v) = places("&fit=1", ANN).await;
    let b = &v["bounds"];
    assert!(
        v["clusters"].as_array().unwrap().is_empty()
            && b["count"] == 3
            && b["south"] == -33.8688
            && b["north"] == 48.8606
            && b["west"] == 2.3376
            && b["east"] == 151.2093,
        "{v}"
    );
    assert!(places("&fit=1", ANN).await.1["bounds"].is_object());
    let (_, v) = ta.call("GET", "/photos/places?library=1&fit=1", &ANN, None).await;
    assert!(v.get("bounds").is_none(), "no pictures with a place: {v}");
    // Pictures of a group, for the list under the map.
    let (_, v) = ta.call("GET", "/photos?library=2&bbox=48.8,2.3,48.9,2.4", &ANN, None).await;
    assert_eq!(ids_of(&v), [2002, 2001]);
    // Nobody sees a picture they can't open on the map, and the box has to be one.
    ta.hide(3, &[2001]);
    assert_eq!(places("&zoom=0", BOB).await.1["clusters"][0]["count"], 1);
    for bad in ["&zoom=x", "&bbox=100,0,200,10", "&bbox=a,b,c,d", "&bbox=10,0,5,10"] {
        assert_eq!(places(bad, ANN).await.0, 400, "{bad}");
    }
    let b = BBox::parse("1,2,3,4").unwrap();
    assert_eq!((b.south, b.east), (1.0, 4.0));
}

/// PHO-027: an administrator scans a library from the page; the page says how far it is, and when it is done.
#[tokio::test]
async fn scan_from_the_page() {
    let ta = TestApp::new();
    let still = json!({"scanning": false, "done": 0, "found": 0});
    assert_eq!(ta.call("GET", "/libraries/1/scan", &ANN, None).await, (200, still.clone()));
    assert_eq!(ta.call("POST", "/libraries/1/scan", &ANN, None).await.0, 403, "only an administrator");
    assert!(ta.server.rescans.lock().unwrap().is_empty());
    let (code, v) = ta.call("POST", "/libraries/1/scan", &ADMIN, None).await;
    assert!(code == 202 && v["scanning"] == true, "{v}");
    assert_eq!(*ta.server.rescans.lock().unwrap(), [1]);
    // The host counts: how many it has looked at, how many became pictures, and of how many once it knows.
    ta.server.scans.lock().unwrap().insert(1, ScanState { scanning: true, done: 40, found: 38, total: Some(200) });
    let (_, v) = ta.call("GET", "/libraries/1/scan", &ANN, None).await;
    assert_eq!(v, json!({"scanning": true, "done": 40, "found": 38, "total": 200}));
    assert_eq!(ta.call("GET", "/libraries/2/scan", &ANN, None).await.1, still);
    ta.server.scans.lock().unwrap().clear();
    assert_eq!(ta.call("GET", "/libraries/1/scan", &ANN, None).await.1, still, "done");
    for (m, id) in [("POST", "9"), ("POST", "77"), ("GET", "x"), ("POST", "0")] {
        assert_eq!(ta.call(m, &format!("/libraries/{id}/scan"), &ADMIN, None).await.0, 404, "{m} {id}");
    }
    assert_eq!(ta.call("POST", "/libraries/1/scan", &NOBODY, None).await.0, 401);
}

/// PHO-035: each person's choice of the outline over the online map is theirs, and comes with the map.
#[tokio::test]
async fn map_outline_choice() {
    let ta = TestApp::new();
    let (code, v) = ta.call("PUT", "/map/outline", &ANN, Some(json!({"outline": true}))).await;
    assert_eq!((code, v), (200, json!({"outline": true})));
    assert_eq!(ta.server.mine.lock().unwrap()[&2][OUTLINE], true);
    assert_eq!(ta.call("GET", "/map", &ANN, None).await.1["outline"], true);
    assert_eq!(ta.call("GET", "/map", &BOB, None).await.1["outline"], false, "not Bob's");
    ta.call("PUT", "/map/outline", &ANN, Some(json!({"outline": false}))).await;
    assert_eq!(ta.call("GET", "/map", &ANN, None).await.1["outline"], false);
    assert_eq!(ta.call("PUT", "/map/outline", &ANN, Some(json!({"outline": 3}))).await.0, 400);
    assert_eq!(ta.call("PUT", "/map/outline", &NOBODY, Some(json!({"outline": true}))).await.0, 401);
}

/// PHO-008, PHO-009: the map's page may load pictures from the server an administrator names, and from
/// nowhere else: the manifest names the setting, and the setting is one the host lets it name.
#[test]
fn the_maps_server_is_a_setting() {
    let m: Value = serde_json::from_str(include_str!("../../../witty.json")).unwrap();
    assert_eq!(m["views"]["map"]["imageSettings"], json!([crate::map::key::SERVER]));
    assert!(m["views"]["map"].get("images").is_none() && m["views"]["timeline"].get("imageSettings").is_none());
    let settings: Value = serde_json::from_str(include_str!("../../../settings.json")).unwrap();
    let server = &settings["properties"][crate::map::key::SERVER];
    assert!(server["type"] == "string" && server["format"] == "uri" && server["default"] == "", "{server}");
    assert!(server.get("x-witty-scope").is_none(), "an administrator's, never a person's");
    let squares = settings["properties"][crate::map::key::SQUARES]["default"].as_str().unwrap();
    assert!(valid_map_squares(squares), "{squares}");
    assert_eq!(settings["properties"]["mapOutline"]["x-witty-scope"], "person", "the outline choice is each person's own");
}

/// The buttons and forms of the pages every app draws: who is shown them, and what pressing them does for
/// someone who may, and for someone who may not.
#[tokio::test]
async fn pages_change_only_what_the_person_may() {
    let ta = TestApp::new();
    let db = ta.state.db().unwrap();
    let source = |u: P, name: &'static str, pairs: &[(&str, &str)]| {
        let req = SourceRequest { params: pairs.iter().map(|(k, v)| ((*k).to_owned(), json!(v))).collect(), ..SourceRequest::default() };
        let (db, server) = (db.clone(), ta.server.clone());
        async move {
            let who = who_of(u.person().as_ref()).ok();
            sources::answer(&db, &FakeHost { server, user: u.id }, who.as_ref(), name, &req).await.unwrap().items
        }
    };
    let run = |u: P, name: &'static str, item: &str, params: Value| {
        let params = params.as_object().unwrap().clone().into_iter().collect();
        let req = CommandRequest { item: Some(item.to_owned()), params, ..CommandRequest::default() };
        let ta = &ta;
        let db = db.clone();
        async move {
            let who = who_of(u.person().as_ref())?;
            let host = FakeHost { server: ta.server.clone(), user: u.id };
            let p = Pages { db: &db, host: &host, who: &who, recent: &ta.recent };
            sources::run(&p, name, &req).await.map(|a| serde_json::to_value(a).unwrap())
        }
    };
    // Making one: the way to the form and the form are for those who may, and it opens what it made.
    assert_eq!(source(ANN, SOURCE_TOOLS, &[("library", "1")]).await.len(), 1);
    assert_eq!(source(ANN, SOURCE_FORM, &[("library", "1")]).await.len(), 3);
    for (u, lib) in [(KID, "1"), (GUEST, "1"), (ANN, "9"), (NOBODY, "1")] {
        assert!(source(u.clone(), SOURCE_TOOLS, &[("library", lib)]).await.is_empty(), "{} {lib}", u.kind);
        assert!(source(u.clone(), SOURCE_FORM, &[("library", lib)]).await.is_empty(), "{} {lib}", u.kind);
        assert!(run(u.clone(), "album.make", lib, json!({"name": "x"})).await.is_err(), "{} {lib}", u.kind);
    }
    let said = run(ANN, "album.make", "1", json!({"name": " "})).await.unwrap();
    assert!(said["errors"]["name"].is_string() && ta.albums("/albums?library=1", &ANN).await.is_empty(), "{said}");
    let said = run(ANN, "album.make", "1", json!({"name": "Sea & sand", "description": "", "shared": true})).await.unwrap();
    let al = ta.albums("/albums?library=1", &ANN).await.remove(0);
    assert!(said["go"]["to"] == format!("/page/wittyphotos-album?item={}&name=Sea+%26+sand", al.id) && al.shared, "{said}");
    let album = al.id.to_string();
    ta.call("POST", &format!("/albums/{album}/items"), &ANN, Some(ids([5, 6]))).await;
    // Someone else sees the album and its pictures, with the heart alone, and can change nothing of it.
    let cards = source(BOB, SOURCE_ALBUM, &[("album", &album)]).await;
    assert!(cards.len() == 2 && cards[0]["actions"].as_array().unwrap().len() == 1, "{cards:?}");
    assert!(source(GUEST, SOURCE_ALBUM, &[("album", &album)]).await[0].get("actions").is_none(), "a guest only looks");
    assert_eq!(source(ANN, SOURCE_ALBUM, &[("album", &album)]).await[0]["actions"].as_array().unwrap().len(), 3);
    assert!(source(BOB, SOURCE_TOOLS, &[("album", &album)]).await.is_empty());
    assert!(source(BOB, SOURCE_FORM, &[("album", &album)]).await.is_empty());
    for u in [BOB, KID, GUEST, NOBODY] {
        for (name, item, params) in [
            ("album.change", album.as_str(), json!({"name": "Mine"})),
            ("album.delete", album.as_str(), json!({})),
            ("album.cover", "5", json!({"album": album})),
            ("album.remove", "5", json!({"album": album})),
        ] {
            assert!(run(u.clone(), name, item, params).await.is_err(), "{} {name}", u.kind);
        }
    }
    // Its owner, and an administrator.
    run(ANN, "album.cover", "5", json!({"album": album})).await.unwrap();
    assert_eq!(ta.albums("/albums?library=1", &ANN).await[0].cover_id, "5");
    run(ANN, "album.remove", "6", json!({"album": album})).await.unwrap();
    assert_eq!(ta.item_ids(al.id, &ANN).await, [5]);
    run(ADMIN, "album.change", &album, json!({"name": "Sea", "shared": false})).await.unwrap();
    assert_eq!(source(ANN, SOURCE_FORM, &[("album", &album)]).await[0]["control"]["value"], "Sea");
    assert!(source(BOB, SOURCE_ALBUM, &[("album", &album)]).await.is_empty(), "private now");
    // Hearts: each person's own, none for a guest, and none for what can't be seen.
    run(BOB, "favorite", "7", json!({"on": true})).await.unwrap();
    assert!(run(GUEST, "favorite", "7", json!({"on": true})).await.is_err());
    assert!(run(BOB, "favorite", "7", json!({})).await.is_err(), "on or off has to be said");
    assert_eq!(source(BOB, SOURCE_FAVORITES, &[("library", "1")]).await.len(), 1);
    assert!(source(ANN, SOURCE_FAVORITES, &[("library", "1")]).await.is_empty());
    ta.hide(3, &[7]);
    assert!(source(BOB, SOURCE_FAVORITES, &[("library", "1")]).await.is_empty(), "no longer theirs to see");
    assert!(run(BOB, "favorite", "7", json!({"on": false})).await.is_err());
    // The ways to the maps are to the libraries the person may open.
    ta.server.libs_of.lock().unwrap().insert(3, HashSet::from([2]));
    assert_eq!(source(BOB, SOURCE_PLACES, &[]).await.len(), 2);
    assert!(source(NOBODY, SOURCE_PLACES, &[]).await.is_empty());
    run(ANN, "album.delete", &album, json!({})).await.unwrap();
    assert_eq!(db.count("SELECT COUNT(*) FROM albums"), 0);
}

// ---- What a scan asks

/// Files in memory, by item.
struct FakeFiles(HashMap<String, Vec<Vec<u8>>>);

impl Files for FakeFiles {
    async fn files(&self, item: &str) -> Result<Vec<FileRef>, Fail> {
        let f = self.0.get(item).ok_or_else(Fail::not_found)?;
        Ok(f.iter().enumerate().map(|(i, b)| FileRef { index: i as i64, size: b.len() as u64, name: format!("IMG_{item}.jpg") }).collect())
    }

    async fn read(&self, item: &str, index: i64, start: u64, len: u64) -> Result<Vec<u8>, Fail> {
        let b = &self.0.get(item).ok_or_else(Fail::not_found)?[index as usize];
        let from = (start as usize).min(b.len());
        Ok(b[from..b.len().min(from + len as usize)].to_vec())
    }

    async fn stream(&self, item: &str, index: i64, start: u64, len: u64) -> Result<Body, Fail> {
        Ok(Body::from(self.read(item, index, start, len).await?))
    }
}

/// A JPEG that has the sample EXIF block, and a size.
fn jpeg_with_exif() -> Vec<u8> {
    use witty_photo_meta::pictures::{sample_tiff, small_jpeg};
    let exif = [&b"Exif\x00\x00"[..], &sample_tiff()].concat();
    let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
    j.extend(((exif.len() + 2) as u16).to_be_bytes());
    j.extend(exif);
    j.extend(&small_jpeg(40, 30)[2..]);
    j
}

fn raw_ident(path: &str) -> bool {
    scan::identify(&Identify { library: "1".into(), kind: "photos".into(), path: path.into(), ..Identify::default() }).claim
}

#[test]
fn identify_claims_raw_files() {
    assert!(raw_ident("2023/IMG_0001.CR2") && raw_ident("a/b.NEF") && raw_ident("x.dng"));
    assert!(!raw_ident("a.jpg") && !raw_ident("a.png") && !raw_ident("nef"));
    let r = scan::identify(&Identify { path: "trip/IMG_0001.ARW".into(), ..Identify::default() });
    assert_eq!((r.kind.as_deref(), r.title.as_deref(), r.group.as_deref()), (Some("photo"), Some("IMG_0001"), Some("trip/IMG_0001")));
}

#[tokio::test]
async fn describe_gives_what_the_server_keeps() {
    let files = FakeFiles(HashMap::from([("7".to_owned(), vec![jpeg_with_exif()]), ("8".to_owned(), vec![b"nothing here".to_vec()])]));
    let d = scan::describe(
        &files,
        &Describe { item: "7".into(), library: "1".into(), kind: "photo".into(), path: "Trip/a.jpg".into(), ..Default::default() },
    )
    .await
    .unwrap();
    let f = &d.fields;
    assert!(d.year.is_some_and(|y| y > 1900), "{d:?}");
    assert!(f.contains_key("make") && f.contains_key("model") && f.contains_key("taken") && f.contains_key("takenUnix"), "{f:?}");
    // The size is the header's.
    assert!(f["width"] == 40 && f["height"] == 30, "{f:?}");
    // A file that says nothing: no fields, and no failure.
    let none = scan::describe(&files, &Describe { item: "8".into(), ..Describe::default() }).await.unwrap();
    assert!(none.fields.is_empty() && none.year.is_none(), "{none:?}");
    assert_eq!(scan::describe(&files, &Describe { item: "9".into(), ..Describe::default() }).await.unwrap_err().status, 404);
}

#[tokio::test]
async fn exif_and_preview_keep_their_errors() {
    use http_body_util::BodyExt;
    use witty_photo_meta::pictures::small_jpeg;
    // A box-format "RAW" with two JPEGs in it: the preview is the larger.
    let (small, big) = (small_jpeg(16, 16), small_jpeg(160, 120));
    let mut raw = vec![0, 0, 0, 24];
    raw.extend(b"ftypcrx ");
    raw.extend([0; 64]);
    raw.extend(&small);
    raw.extend(&big);
    let files = FakeFiles(HashMap::from([
        ("1".to_owned(), vec![raw]),
        ("2".to_owned(), vec![b"plain text".to_vec()]),
        ("3".to_owned(), vec![jpeg_with_exif()]),
    ]));
    let p = scan::preview(&files, "1", 0).await.unwrap();
    assert_eq!(p.len, big.len() as u64);
    assert_eq!(p.body.collect().await.unwrap().to_bytes().to_vec(), big);
    let e = scan::preview(&files, "2", 0).await.err().unwrap();
    assert_eq!((e.status, e.code), (404, "no-preview"));
    assert_eq!(scan::preview(&files, "1", 5).await.err().unwrap().status, 404, "no such file");
    let e = scan::exif(&files, "2", 0).await.unwrap_err();
    assert_eq!((e.status, e.code), (404, "no-exif"));
    let f = scan::exif(&files, "3", 0).await.unwrap();
    assert!(f.contains_key("make") && f["width"] == 40, "{f:?}");
}

/// PHO-033: Save original. A module route passes the first file on, whole, up to the 64 MB the bridge's
/// `save` takes; a larger file is refused with the words that say so, before any of it is read.
#[tokio::test]
async fn original_is_passed_on_and_capped() {
    use http_body_util::BodyExt;
    let files = FakeFiles(HashMap::from([("1".to_owned(), vec![jpeg_with_exif(), b"the clip".to_vec()]), ("2".to_owned(), vec![vec![]])]));
    let o = scan::original(&files, "1").await.unwrap();
    assert_eq!(o.len, jpeg_with_exif().len() as u64, "the first file");
    assert_eq!(o.body.collect().await.unwrap().to_bytes().to_vec(), jpeg_with_exif(), "every byte, as it is");
    let empty = scan::original(&files, "2").await.unwrap();
    assert_eq!((empty.len, empty.body.collect().await.unwrap().to_bytes().len()), (0, 0), "an empty file is an empty answer");
    assert_eq!(scan::original(&files, "3").await.err().unwrap().status, 404, "no such picture");
    let headers = routes::original_response(scan::original(&files, "1").await.unwrap());
    assert_eq!(headers.headers()["content-type"], "application/octet-stream");
    assert_eq!(headers.headers()["content-length"], jpeg_with_exif().len().to_string().as_str());
    // The file at the limit goes; one byte more is refused, and nothing of it is read.
    struct OfSize(u64, std::sync::Mutex<u32>);
    impl Files for OfSize {
        async fn files(&self, _: &str) -> Result<Vec<FileRef>, Fail> {
            Ok(vec![FileRef { index: 0, size: self.0, name: "IMG_1.NEF".into() }])
        }
        async fn read(&self, _: &str, _: i64, _: u64, _: u64) -> Result<Vec<u8>, Fail> {
            *self.1.lock().unwrap() += 1;
            Ok(vec![])
        }
        async fn stream(&self, _: &str, _: i64, _: u64, _: u64) -> Result<Body, Fail> {
            *self.1.lock().unwrap() += 1;
            Ok(Body::empty())
        }
    }
    let at = OfSize(scan::MOST_SAVED, Default::default());
    assert_eq!(scan::original(&at, "1").await.unwrap().len, 64 << 20);
    let over = OfSize(scan::MOST_SAVED + 1, Default::default());
    let e = scan::original(&over, "1").await.err().unwrap();
    assert_eq!((e.status, e.code), (413, "too-large"));
    assert!(e.message.contains("larger than 64 MB"), "{}", e.message);
    assert_eq!(*over.1.lock().unwrap(), 0, "a file that is too large is not read");
}

#[test]
fn problems_are_problem_json() {
    use witty::web::IntoResponse;
    let r = Fail::new(409, "PHOTOS409", "too many").into_response();
    assert_eq!(r.status().as_u16(), 409);
    assert_eq!(r.headers()["content-type"], "application/problem+json");
}

/// The most a library costs in memory is known, and fits the budget (witty.json allows the process 32 MB):
/// 200000 pictures in 30000 folders (more than the 20000 told apart) stay under 12 MB, however
/// long the titles and file names are, because the index keeps none of them.
#[test]
fn a_big_library_fits_the_memory_budget() {
    use crate::photos::{Builder, Filter, MOST_FOLDERS, MOST_PICTURES};
    const { assert!(MOST_PICTURES == 200_000 && crate::photos::BYTES_PER_PICTURE <= 24) };
    let mut b = Builder::default();
    for id in 1..=(MOST_PICTURES as i64 + 50) {
        let mut e = entry(id, 1);
        e.title = format!("A long title of a picture, {id}, with words in it to make it heavy");
        e.file_name = format!("{}/{}.jpg", "x".repeat(60), id);
        e.folder = format!("Pictures/2020/Trip number {}", id % 30_000);
        (e.taken, e.lat, e.lon) = (1_500_000_000 + id * 37, Some(1.0), Some(2.0));
        b.add(&e);
    }
    let c = b.finish();
    let cost = c.bytes();
    eprintln!("200000 pictures: {cost} bytes");
    assert!(cost < 12 * 1024 * 1024, "a library of {MOST_PICTURES} pictures costs {cost} bytes");
    // The overflow of folders is one more, not lost.
    let rows = c.folders(&Filter::default());
    assert_eq!(rows.len(), MOST_FOLDERS + 1);
    assert!(rows.iter().any(|r| r.folder == "Other folders"));
    assert_eq!(rows.iter().map(|r| r.count).sum::<usize>(), MOST_PICTURES);
    // The worst moment: one library kept (room is made before a read), and one being read, whose
    // list is copied once more as it grows (at most 3.2 MB beyond itself) with a map of folder names.
    let worst = 2 * cost + 4 * 1024 * 1024;
    assert!(worst < 20 * 1024 * 1024, "reading and keeping libraries costs {worst} bytes at most");
    // A host with long ids: fewer pictures are read, and the room they take is held to its limit.
    let mut b = Builder::default();
    for id in 0..MOST_PICTURES as i64 {
        let mut e = entry(id, 1);
        e.id = format!("folder-{id:0>150}");
        b.add(&e);
    }
    assert!(b.full());
    let cost = b.finish().bytes();
    assert!(cost < 7 * 1024 * 1024, "long ids cost {cost} bytes");
}

/// LIB-096: a picture with no date of its own is dated by its file name, as cameras and phones write it.
#[test]
fn dates_come_from_file_names() {
    use crate::names::{date_from_name, is_motion_name};
    for (name, want) in [
        ("IMG_20230412_153045.jpg", "2023-04-12T15:30:45"),
        ("2021-12-31 23.59.58.png", "2021-12-31T23:59:58"),
        ("Screenshot_20190101-000102.jpg", "2019-01-01T00:01:02"),
        ("holiday 2020-07-04.jpg", "2020-07-04T00:00:00"),
        ("Trip/Day 1/PXL_20240229_101500.mp4", "2024-02-29T10:15:00"),
    ] {
        assert_eq!(date_from_name(name).as_deref(), Some(want), "{name}");
    }
    for name in ["DSC_0001.jpg", "12345678.jpg", "IMG_20231399.jpg", "IMG_20230230.jpg", "IMG_202304121.jpg", ""] {
        assert_eq!(date_from_name(name), None, "{name} has no date");
    }
    assert!(is_motion_name("IMG_1.MOV") && is_motion_name("a.mp4") && !is_motion_name("a.jpg") && !is_motion_name("mov"));
}

/// LIB-096 and PHO-030: the dates and the live photos the module reads from what the server lists.
#[test]
fn entries_read_dates_and_live_photos() {
    use witty::host::ItemFile;
    let file = |name: &str| ItemFile { index: 0, name: name.into(), size: 10, path: name.into(), ..Default::default() };
    let item = |kind: &str, files: Vec<ItemFile>| witty::host::Item {
        id: "5".into(),
        library: "1".into(),
        kind: kind.into(),
        files,
        ..Default::default()
    };
    let e = entry_of(&item("photo", vec![file("Trip/IMG_20230412_153045.heic"), file("Trip/IMG_20230412_153045.MOV")])).unwrap();
    assert!(e.live, "a clip beside the picture");
    assert_eq!(e.taken, clock_seconds("2023-04-12T15:30:45").unwrap(), "dated by its name");
    assert!(e.detail(false).live);
    let plain = entry_of(&item("photo", vec![file("IMG_1.jpg")])).unwrap();
    assert!(!plain.live && plain.taken == 0, "no clip, no date");
    assert!(!entry_of(&item("video", vec![file("a.mp4"), file("b.mov")])).unwrap().live, "a clip is not a live photo");
    let json = serde_json::to_value(plain.detail(false)).unwrap();
    assert!(json.get("live").is_none(), "{json}");
    assert_eq!(serde_json::to_value(e.detail(false)).unwrap()["live"], true);
}

/// LIB-095: what the scan says of a photo comes from the start of its files, never the whole.
#[tokio::test]
async fn describe_reads_headers_only() {
    struct Big(std::sync::Mutex<Vec<u64>>);
    impl Files for Big {
        async fn files(&self, _: &str) -> Result<Vec<FileRef>, Fail> {
            Ok(vec![FileRef { index: 0, size: 4 << 30, name: "IMG_20230412_153045.jpg".into() }])
        }
        async fn read(&self, _: &str, _: i64, start: u64, len: u64) -> Result<Vec<u8>, Fail> {
            self.0.lock().unwrap().push(start + len);
            Ok(b"not a picture".to_vec())
        }
        async fn stream(&self, _: &str, _: i64, _: u64, _: u64) -> Result<Body, Fail> {
            Err(Fail::not_found())
        }
    }
    let big = Big(Default::default());
    let d = scan::describe(&big, &Describe { item: "1".into(), ..Describe::default() }).await.unwrap();
    let reached = big.0.lock().unwrap().iter().copied().max().unwrap();
    assert!(reached <= witty_photo_meta::HEAD_LIMIT as u64, "read {reached} bytes of a 4 GB file");
    // No EXIF: the file's name dates it.
    assert_eq!(d.fields["taken"], "2023-04-12T15:30:45", "{d:?}");
    assert_eq!(d.year, Some(2023));
    // A video's or RAW's claim and the grouping of a RAW beside its picture.
    assert!(raw_ident("a.dng") && !raw_ident("a.mov") && !raw_ident("a.heic"));
}

/// LIB-096: a file that has EXIF keeps its EXIF date, whatever its name says.
#[tokio::test]
async fn exif_date_beats_the_name() {
    let files = FakeFiles(HashMap::from([("20200101_000000".to_owned(), vec![jpeg_with_exif()])]));
    let d = scan::describe(&files, &Describe { item: "20200101_000000".into(), ..Describe::default() }).await.unwrap();
    assert_ne!(d.fields["taken"], "2020-01-01T00:00:00", "{d:?}");
}

/// Where pictures were taken goes only to whom the administrator says.
#[tokio::test]
async fn places_are_for_whom_the_server_says() {
    let ta = TestApp::new();
    let sees = |u: P| {
        let ta = &ta;
        async move {
            let (_, d) = ta.call("GET", "/photos/2001", &u, None).await;
            let (_, m) = ta.call("GET", "/photos/places?library=2&zoom=14", &u, None).await;
            let (_, b) = ta.call("GET", "/photos/places?library=2&fit=1", &u, None).await;
            let on_map = !m["clusters"].as_array().unwrap().is_empty();
            assert_eq!(d.get("lat").is_some(), on_map, "details and map agree");
            assert_eq!(b.get("bounds").is_some(), on_map);
            on_map
        }
    };
    // The server decides, whatever kind of profile it is; one that says nothing means no.
    assert!(sees(ANN).await && sees(ADMIN).await && sees(KID).await);
    for places in [Some(false), None] {
        assert!(!sees(P { places, ..ANN }).await && !sees(P { places, ..ADMIN }).await, "{places:?}");
    }
    let mut fields = serde_json::Map::from_iter([("wittyphotos.latitude".to_owned(), json!(1.0)), ("make".to_owned(), json!("Acme"))]);
    crate::routes::without_place(&mut fields);
    assert_eq!(fields.keys().collect::<Vec<_>>(), ["make"]);
}

/// Without places, no filter, search or export tells where a picture was taken.
#[tokio::test]
async fn no_question_about_a_library_gives_a_place_away() {
    let ta = TestApp::new();
    const BLIND: P = P { places: None, ..ANN };
    let months = |q: &'static str, u: P| {
        let ta = &ta;
        async move { ta.call("GET", &format!("/photos/months?library=2{q}"), &u, None).await.1 }
    };
    // A box holding nothing narrows for whoever sees places, and not for who doesn't.
    let empty = "&bbox=-1,-1,0,0";
    assert_ne!(months(empty, ANN).await, months("", ANN).await);
    assert_eq!(months(empty, BLIND).await, months("", BLIND).await);
    let page = |u: P| {
        let ta = &ta;
        async move { ta.call("GET", "/photos?library=2&bbox=-1,-1,0,0", &u, None).await.1 }
    };
    assert!(!page(BLIND).await["photos"].as_array().unwrap().is_empty());
    for target in ["/photos?library=2", "/photos?library=2&search=52", "/photos/folders?library=2", "/photos/months?library=2", "/kept"] {
        let said = ta.call("GET", target, &BLIND, None).await.1.to_string();
        assert!(!["\"lat\"", "\"lon\"", "latitude", "longitude", "\"alt"].iter().any(|k| said.contains(k)), "{target}: {said}");
    }
}

/// The files the module hands out itself lose where they were taken, or aren't handed out.
#[tokio::test]
async fn files_are_handed_out_without_a_place() {
    use http_body_util::BodyExt;
    let placed = jpeg_with_exif();
    let mut raw = vec![0, 0, 0, 24];
    raw.extend(b"ftypcrx ");
    raw.extend([0; 64]);
    raw.extend(&placed);
    let files = FakeFiles(HashMap::from([
        ("1".to_owned(), vec![placed.clone()]),
        ("2".to_owned(), vec![b"a kind of file that can't be cleaned".to_vec()]),
        ("3".to_owned(), vec![raw]),
    ]));
    let has_exif = |b: &[u8]| b.windows(6).any(|w| w == b"Exif\0\0") && b.len() >= placed.len();
    let o = routes::original_for(&files, "1", false).await.unwrap();
    let bytes = o.body.collect().await.unwrap().to_bytes();
    assert_eq!(o.len, bytes.len() as u64);
    assert!(!has_exif(&bytes), "the EXIF block is gone");
    assert_eq!(routes::original_for(&files, "1", true).await.unwrap().len, placed.len() as u64);
    assert_eq!(routes::original_for(&files, "2", false).await.err().unwrap().status, 403);
    let p = routes::preview_for(&files, "3", 0, false).await.unwrap();
    assert!(!has_exif(&p.body.collect().await.unwrap().to_bytes()));
    let said = routes::exif_for(&files, "1", 0, false).await.unwrap();
    assert!(!said.keys().any(|k| ["latitude", "longitude", "altitude"].contains(&k.as_str())), "{said:?}");
}

/// An album with nothing the person may see isn't named to them.
#[tokio::test]
async fn albums_with_nothing_to_see_are_not_listed() {
    let ta = TestApp::new();
    let al = ta.make(&ANN, 1, "Private trip", true).await;
    ta.call("POST", &format!("/albums/{}/items", al.id), &ANN, Some(ids([42]))).await;
    assert_eq!(ta.albums("/albums?library=1", &BOB).await.len(), 1);
    ta.hide(3, &[42]);
    assert!(ta.albums("/albums?library=1", &BOB).await.is_empty());
    assert!(ta.albums("/albums?library=1&item=42", &BOB).await.is_empty());
    assert_eq!(ta.albums("/albums?library=1", &ANN).await.len(), 1, "their own stays");
}

/// The day the server added a picture is never its date, and the picture's own goes before its name.
#[tokio::test]
async fn the_pictures_date_goes_first_and_the_scans_day_never() {
    use witty::host::ItemFile;
    let file = ItemFile { index: 0, name: "IMG_20230412_153045.jpg".into(), path: "x".into(), size: 10, ..Default::default() };
    let mut item = witty::host::Item { id: "5".into(), library: "1".into(), kind: "photo".into(), files: vec![file], ..Default::default() };
    item.added = "2026-01-01T00:00:00Z".parse().ok();
    let mut found = [entry_of(&item).unwrap()];
    let ta = TestApp::new();
    let db = ta.state.db().unwrap();
    db.keep_date("5", 10, "1999-02-03T04:05:06").unwrap();
    let host = FakeHost { server: ta.server.clone(), user: 1 };
    crate::dates::settle(&host, &db, &mut found, std::time::Instant::now()).await;
    assert_eq!(found[0].taken, clock_seconds("1999-02-03T04:05:06").unwrap());
    // Read ahead, with nobody asking: what was read is kept and not read again.
    assert!(crate::dates::sweep(&host, &db, "1", std::time::Instant::now() + std::time::Duration::from_secs(60)).await.unwrap() > 0);
    assert_eq!(crate::dates::sweep(&host, &db, "1", std::time::Instant::now()).await.unwrap(), 0);
    item.files[0].name = "IMG_1.jpg".into();
    assert_eq!(entry_of(&item).unwrap().taken, 0, "no date is no date");
}
