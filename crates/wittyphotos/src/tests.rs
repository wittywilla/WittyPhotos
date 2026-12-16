// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The tests of the Go module, with the same inputs and the same expectations, over a stand-in for
//! the server's Host API: two photo libraries (1 and 2) and a films library (9), the items in them,
//! who may see which, the accounts, and the module's settings.

use crate::albums::{Albums, MAX_ALBUMS_PER_ACCOUNT};
use crate::host::{Hosting, ItemInfo};
use crate::map::{online_map, valid_map_credit, valid_map_tiles};
use crate::model::{Album, Fail, MapSource, Who};
use crate::routes::{self, ROUTES, who_of};
use crate::scan::{self, FileRef, Files};
use crate::sources::{self, SOURCE_ALBUM, SOURCE_ALBUMS};
use crate::state::State;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};
use witty::module::{Describe, Identify, Person, SourceRequest};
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

struct FakeHost {
    server: Arc<Server>,
    user: i64,
}

impl Hosting for FakeHost {
    async fn photo_libraries(&self) -> Result<Vec<i64>, Fail> {
        Ok(vec![1, 2])
    }

    async fn has_items(&self, library: i64) -> Result<bool, Fail> {
        Ok(self.server.items.iter().any(|(&id, &lib)| lib == library && self.server.sees(self.user, id)))
    }

    async fn items(&self, ids: &[i64]) -> Result<HashMap<i64, ItemInfo>, Fail> {
        Ok(ids
            .iter()
            .filter(|&&id| self.server.sees(self.user, id))
            .map(|&id| (id, ItemInfo { library: self.server.items[&id], title: format!("IMG_{id}") }))
            .collect())
    }

    async fn users(&self) -> HashMap<i64, String> {
        [(1, "admin"), (2, "ann"), (3, "bob"), (4, "kid")].into_iter().map(|(i, n)| (i, n.to_owned())).collect()
    }

    async fn settings(&self) -> Result<BTreeMap<String, Value>, Fail> {
        Ok(self.server.settings.lock().unwrap().clone())
    }

    async fn all_photo_libraries(&self) -> Result<HashSet<i64>, Fail> {
        Ok(HashSet::from([1, 2]))
    }
}

/// A person, as the host says it.
#[derive(Clone)]
struct P {
    id: i64,
    admin: bool,
    kind: &'static str,
    limited: bool,
}

const ADMIN: P = P { id: 1, admin: true, kind: "adult", limited: false };
const ANN: P = P { id: 2, admin: false, kind: "adult", limited: false };
const BOB: P = P { id: 3, admin: false, kind: "adult", limited: false };
const KID: P = P { id: 4, admin: false, kind: "kids", limited: false };
const GUEST: P = P { id: 5, admin: false, kind: "guest", limited: false };
const NOBODY: P = P { id: 0, admin: false, kind: "", limited: false };

impl P {
    fn person(&self) -> Option<Person> {
        (self.id > 0).then(|| Person {
            id: self.id,
            name: format!("person {}", self.id),
            admin: self.admin,
            profile: Some(self.kind.to_owned()).filter(|k| !k.is_empty()),
            limits: if self.limited { vec!["age".into()] } else { vec![] },
        })
    }
}

struct TestApp {
    state: State,
    server: Arc<Server>,
    max_albums: usize,
    dir: tempfile::TempDir,
}

impl TestApp {
    fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let mut items: HashMap<i64, i64> = (1..=1200).map(|i| (i, 1)).collect();
        items.extend((2001..=2010).map(|i| (i, 2)));
        items.insert(9001, 9);
        let server = Arc::new(Server { settings: Mutex::default(), items, hidden: Mutex::default(), libs_of: Mutex::default() });
        let state = State::new(Some(dir.path().join("data")));
        Self { state, server, max_albums: MAX_ALBUMS_PER_ACCOUNT, dir }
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
            _ => panic!("{method} {target} isn't a route"),
        };
        match done {
            Ok(r) => r,
            Err(f) => (f.status, json!({"error": f.message})),
        }
    }

    async fn make(&self, u: &P, lib: i64, name: &str, shared: bool) -> Album {
        let (code, v) = self.call("POST", "/albums", u, Some(json!({"libraryId": lib, "name": name, "shared": shared}))).await;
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
        serde_json::from_value(v["ids"].clone()).unwrap()
    }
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
    assert!(mine.name == "Summer" && mine.owner == "ann" && mine.library_id == 1 && mine.count == 0, "{mine:?}");
    let shared = ta.make(&ANN, 1, "Shared", true).await;
    ta.make(&ANN, 2, "Elsewhere", true).await;
    // Bob sees the shared one only; ann both.
    let got = ta.albums("/albums?library=1", &BOB).await;
    assert!(got.len() == 1 && got[0].id == shared.id && got[0].owner == "ann", "bob: {got:?}");
    assert_eq!(ta.albums("/albums?library=1", &ANN).await.len(), 2, "ann");
    // Not a photo library, or none at all.
    for lib in ["9", "0", "x", "77"] {
        assert_eq!(ta.call("GET", &format!("/albums?library={lib}"), &ANN, None).await.0, 404, "library {lib}");
        let c = ta.call("POST", "/albums", &ANN, Some(json!({"libraryId": lib.parse::<i64>().unwrap_or(0), "name": "x"}))).await.0;
        assert_eq!(c, 404, "make in {lib}");
    }
    // A profile with limits is shown a library only when it may see something in it.
    ta.server.libs_of.lock().unwrap().insert(6, HashSet::from([2]));
    let lim = P { id: 6, admin: false, kind: "adult", limited: true };
    assert_eq!(ta.call("GET", "/albums?library=1", &lim, None).await.0, 404, "limited");
    assert_eq!(ta.call("GET", "/albums?library=2", &lim, None).await.0, 200, "limited, its own library");
}

#[tokio::test]
async fn names_and_limits() {
    let mut ta = TestApp::new();
    for body in [
        json!({"libraryId": 1, "name": "  "}),
        json!({"libraryId": 1, "name": "a".repeat(201)}),
        json!({"libraryId": 1, "name": "a", "description": "d".repeat(4001)}),
    ] {
        assert_eq!(ta.call("POST", "/albums", &ANN, Some(body.clone())).await.0, 400, "{}", body["name"]);
    }
    assert_eq!(ta.call("POST", "/albums", &ANN, Some(json!("not an album"))).await.0, 400, "unreadable");
    ta.max_albums = 2;
    ta.make(&ANN, 1, "a", false).await;
    ta.make(&ANN, 1, "b", false).await;
    let (code, v) = ta.call("POST", "/albums", &ANN, Some(json!({"libraryId": 1, "name": "c"}))).await;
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
    ta.call("POST", &format!("/albums/{}/items", al.id), &ANN, Some(json!({"ids": [1, 2]}))).await;
    for u in [KID, GUEST] {
        let (code, _) = ta.call("POST", "/albums", &u, Some(json!({"libraryId": 1, "name": "mine"}))).await;
        assert_eq!(code, 403, "{} makes", u.kind);
        for (m, p) in [("PUT", ""), ("DELETE", ""), ("POST", "/items"), ("DELETE", "/items")] {
            let (code, _) = ta.call(m, &format!("/albums/{}{p}", al.id), &u, Some(json!({"name": "x", "ids": [1]}))).await;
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
        ("POST", "/items", Some(json!({"ids": [1]}))),
        ("DELETE", "/items", Some(json!({"ids": [1]}))),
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
    ta.call("POST", &format!("{path}/items"), &ANN, Some(json!({"ids": [1]}))).await;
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
    let mut ids: Vec<i64> = (1..=1100).collect();
    ids.extend([2001, 9001, 424_242]);
    ta.hide(2, &[7]); // ann may not see 7
    let (_, got) = ta.call("POST", &items, &ANN, Some(json!({"ids": ids}))).await;
    assert_eq!(got["added"], 1099, "added {got}");
    let (_, got) = ta.call("POST", &items, &ANN, Some(json!({"ids": [1, 2]}))).await;
    assert_eq!(got["added"], 0, "again: {got}");
    // Bob may not see 10; the album shows him one fewer, and never 10.
    ta.hide(3, &[10]);
    let got = ta.item_ids(al.id, &BOB).await;
    assert!(got.len() == 1098 && !got.contains(&10), "bob sees {}", got.len());
    assert_eq!(ta.albums("/albums?library=1", &BOB).await[0].count, 1098);
    for bad in [json!({"ids": []}), json!({"ids": vec![0; 2001]}), json!("x")] {
        assert_eq!(ta.call("POST", &items, &ANN, Some(bad.clone())).await.0, 400, "batch");
        assert_eq!(ta.call("DELETE", &items, &ANN, Some(bad)).await.0, 400, "remove batch");
    }
    assert_eq!(ta.call("DELETE", &items, &ANN, Some(json!({"ids": [1, 2, 3]}))).await.0, 200);
    let got = ta.item_ids(al.id, &ANN).await;
    assert!(got.len() == 1096 && !got.contains(&1), "after removing: {}", got.len());
}

#[tokio::test]
async fn newest_first_and_covers() {
    let ta = TestApp::new();
    let al = ta.make(&ANN, 1, "Trip", true).await;
    let items = format!("/albums/{}/items", al.id);
    for id in [5, 6, 7] {
        ta.call("POST", &items, &ANN, Some(json!({"ids": [id]}))).await;
    }
    assert_eq!(ta.item_ids(al.id, &ANN).await, [7, 6, 5]);
    let cover = |u: P| {
        let ta = &ta;
        async move { ta.albums("/albums?library=1", &u).await[0].cover_id }
    };
    assert_eq!(cover(ANN).await, 7, "newest");
    // A chosen cover, while the person may see it.
    let put = format!("/albums/{}", al.id);
    let (code, v) = ta.call("PUT", &put, &ANN, Some(json!({"name": "Trip", "shared": true, "coverId": 5}))).await;
    assert_eq!(code, 200, "{v}");
    assert_eq!(cover(ANN).await, 5, "chosen");
    ta.hide(3, &[5, 7]);
    assert_eq!(cover(BOB).await, 6, "bob's cover");
    // Back to the newest; and covers from elsewhere are refused.
    ta.call("PUT", &put, &ANN, Some(json!({"name": "Trip", "shared": true, "coverId": 0}))).await;
    assert_eq!(cover(ANN).await, 7, "reset");
    for c in [2001, 9001, 999_999] {
        assert_eq!(ta.call("PUT", &put, &ANN, Some(json!({"name": "Trip", "coverId": c}))).await.0, 400, "cover {c}");
    }
    ta.hide(2, &[6]);
    assert_eq!(ta.call("PUT", &put, &ANN, Some(json!({"name": "Trip", "coverId": 6}))).await.0, 400, "a cover ann can't see");
}

#[tokio::test]
async fn albums_holding_an_item() {
    let ta = TestApp::new();
    let a1 = ta.make(&ANN, 1, "One", false).await;
    ta.make(&ANN, 1, "Two", false).await;
    ta.call("POST", &format!("/albums/{}/items", a1.id), &ANN, Some(json!({"ids": [42]}))).await;
    let got = ta.albums("/albums?library=1&item=42", &ANN).await;
    assert!(got.len() == 1 && got[0].id == a1.id, "{got:?}");
    assert_eq!(ta.call("GET", "/albums?library=1&item=x", &ANN, None).await.0, 400);
}

#[tokio::test]
async fn map() {
    let ta = TestApp::new();
    let get = || async { serde_json::from_value::<MapSource>(ta.call("GET", "/map", &GUEST, None).await.1).unwrap() };
    assert_eq!(get().await, MapSource::default(), "default");
    let set = |k: &str, v: Value| {
        ta.server.settings.lock().unwrap().insert(k.to_owned(), v);
    };
    set("mapOnline", json!(true));
    set("mapTiles", json!("https://tiles.example/{z}/{x}/{y}.png"));
    set("mapAttribution", json!("© Example contributors"));
    let m = get().await;
    assert!(m.tiles == "https://tiles.example/{z}/{x}/{y}.png" && m.attribution == "© Example contributors", "on: {m:?}");
    set("mapAttribution", json!("<img src=x onerror=alert(1)>"));
    let m = get().await;
    assert!(m.attribution.is_empty() && !m.tiles.is_empty(), "bad credit: {m:?}");
    set("mapOnline", json!(false));
    assert_eq!(get().await, MapSource::default(), "off");
    set("mapOnline", json!(true));
    for bad in [
        "http://tiles.example/{z}/{x}/{y}.png",
        "https://tiles.example/{z}/{x}.png",
        "https://t.example/{z}/{x}/{y}.png\"><script>",
        "javascript:alert(1)//{z}{x}{y}",
    ] {
        set("mapTiles", json!(bad));
        assert!(get().await.tiles.is_empty(), "{bad:?} passed");
    }
    // Nobody signed in is refused: the route is for people with an account.
    assert_eq!(ta.call("GET", "/map", &NOBODY, None).await.0, 401);
}

#[test]
fn valid_map_tiles_and_credit() {
    let cases = [
        ("", true),
        ("https://a.example/{z}/{x}/{y}.png", true),
        ("https://a.example/{z}/{y}/{x}@2x.png?key=1", true),
        ("http://a.example/{z}/{x}/{y}.png", false),
        ("https://a.example/{z}/{x}.png", false),
        ("https://a.example/{z}/{x}/{y}.png'", false),
        ("https://a.example/{z}/{x}/{y} .png", false),
    ];
    for (v, want) in cases {
        assert_eq!(valid_map_tiles(v), want, "{v:?}");
    }
    assert!(!valid_map_tiles(&format!("https://a.example/{}{{z}}/{{x}}/{{y}}", "a".repeat(400))));
    assert!(!valid_map_credit("a\nb") && !valid_map_credit(&"a".repeat(201)) && valid_map_credit("© OpenStreetMap contributors"));
    assert_eq!(online_map(&BTreeMap::new()), MapSource::default());
}

/// The Go test's name for the same checks.
#[test]
fn valid_map_tiles_checks() {
    valid_map_tiles_and_credit();
}

#[tokio::test]
async fn events_forget() {
    let ta = TestApp::new();
    ta.make(&ANN, 1, "Ann's", true).await;
    ta.make(&BOB, 1, "Bob's", true).await;
    ta.make(&BOB, 2, "Bob's work", true).await;
    // An account that goes, and a library the server no longer has; other events change nothing.
    ta.state.heard("user.deleted", &json!({"user": 2})).unwrap();
    ta.state.heard("something.else", &json!({"user": 3})).unwrap();
    ta.state.forget_gone(&HashSet::from([1])).unwrap();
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
    ta.call("POST", &format!("/albums/{}/items", al.id), &ANN, Some(json!({"ids": [3, 4, 5]}))).await;
    let db = ta.state.db().unwrap();
    let bob = Who { id: 3, kind: "adult".into(), ..Who::default() };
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
            && it["images"]["square"] == "/api/items/5/image?w=480",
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
    let all: Vec<i64> = (1..=300).collect();
    ta.call("POST", &format!("/albums/{}/items", big.id), &ANN, Some(json!({"ids": all}))).await;
    for (limit, rows) in [(None, 60), (Some(0), 60), (Some(201), 60), (Some(200), 200), (Some(7), 7)] {
        let r = req(&[("album", json!(big.id))], limit);
        let ans = sources::answer(&db, &host, Some(&bob), SOURCE_ALBUM, &r).await.unwrap();
        assert_eq!((ans.items.len(), ans.total), (rows, Some(299)), "limit {limit:?}");
    }
}

/// Every route of `api.json` is one the module answers, and the other way round; the albums and
/// the map are the eight routes `integration.json` lists for the web part.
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
    let integration: Value = serde_json::from_str(include_str!("../../../integration.json")).unwrap();
    let mut n = 0;
    for r in integration["http"].as_array().unwrap() {
        for m in r["methods"].as_array().unwrap() {
            n += 1;
            let key = (m.as_str().unwrap().to_owned(), r["path"].as_str().unwrap().to_owned());
            assert!(ROUTES.iter().any(|(rm, rp, _)| (rm.to_string(), rp.to_string()) == key), "{key:?} isn't answered");
        }
    }
    assert_eq!(n, 8, "integration.json lists {n} routes; the module answers 8 of them");
}

/// The refusals for who is asking.
#[test]
fn who_is_asking() {
    assert_eq!(who_of(None).unwrap_err().status, 401);
    let ann = ANN.person();
    let w = who_of(ann.as_ref()).unwrap();
    assert!(w.can_post() && !w.limited && w.id == 2);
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
    let fat = json!({"libraryId": 1, "name": "x", "description": "d".repeat(20_000)});
    assert_eq!(ta.call("POST", "/albums", &ANN, Some(fat.clone())).await.0, 413);
    assert_eq!(ta.call("PUT", &format!("/albums/{}", al.id), &ANN, Some(fat)).await.0, 413);
    let ids: Vec<i64> = vec![1_000_000_000; 7000];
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
    assert!(m["id"] == "wittyphotos" && m["api"] == "7" && m["version"] == "0.7.0-alpha", "{}", m["id"]);
    assert_eq!(m["server"], ">=0.10.0-alpha <0.11.0");
    assert_eq!(m["categories"], json!(["photos"]));
    let caps: Vec<&str> = m["permissions"].as_array().unwrap().iter().map(|p| p["capability"].as_str().unwrap()).collect();
    assert_eq!(caps, ["data", "library.read", "media.read", "users.read"], "no network: nothing leaves the server");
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
    assert_eq!(events, ["user.deleted", "library.scan.finished"]);
    assert_eq!(m["routes"], "api.json");
    assert_eq!(m["settings"], "settings.json");
    assert!(m["processes"]["main"]["limits"]["memory"].as_str().is_some());
}

/// `integration.json` stays for the web part, which is built from it: it still says what the web
/// part expects.
#[test]
fn integration_file() {
    let i: Value = serde_json::from_str(include_str!("../../../integration.json")).unwrap();
    assert_eq!(i["module"], "wittyphotos");
    assert_eq!(i["web"]["takeover"][0]["libraryKind"], "photos");
    assert_eq!(i["web"]["takeover"][0]["route"], "/photos/library/{library}");
    assert_eq!(i["data"]["store"], "sqlite");
    for r in i["http"].as_array().unwrap() {
        assert_eq!(r["auth"], "user", "{}", r["path"]);
    }
}

/// `sdui.json` is a file a server reads: its sources and settings are the ones the module answers
/// and `settings.json` holds.
#[test]
fn sdui_file() {
    let ui: Value = serde_json::from_str(include_str!("../../../sdui.json")).unwrap();
    assert_eq!(ui["module"], "wittyphotos");
    let sources: Vec<&str> = ui["sources"].as_array().unwrap().iter().map(|s| s["type"].as_str().unwrap()).collect();
    assert_eq!(sources, [SOURCE_ALBUMS, SOURCE_ALBUM]);
    let mut keys: Vec<&str> =
        ui["settings"][0]["groups"][0]["rows"].as_array().unwrap().iter().map(|r| r["key"].as_str().unwrap()).collect();
    let schema: Value = serde_json::from_str(include_str!("../../../settings.json")).unwrap();
    let mut have: Vec<&str> = schema["properties"].as_object().unwrap().keys().map(String::as_str).collect();
    have.sort_unstable();
    keys.sort_unstable();
    assert_eq!(keys, have);
    assert_eq!(schema["properties"]["mapOnline"]["default"], false);
    assert_eq!(schema["properties"]["mapTiles"]["default"], "");
}

/// The pages every app draws are in `sdui.json`, with the timeline view the native apps keep.
#[test]
fn server_reads_it() {
    let ui: Value = serde_json::from_str(include_str!("../../../sdui.json")).unwrap();
    assert_eq!(ui["pages"][0]["sections"][0]["props"]["view"], "photoTimeline");
    let ids: Vec<&str> = ui["pages"].as_array().unwrap().iter().map(|p| p["id"].as_str().unwrap()).collect();
    for id in ["wittyphotos-library", "wittyphotos", "wittyphotos-albums", "wittyphotos-album"] {
        assert!(ids.contains(&id), "no page {id}");
    }
}

// ---- What a scan asks

/// Files in memory, by item.
struct FakeFiles(HashMap<String, Vec<Vec<u8>>>);

impl Files for FakeFiles {
    async fn files(&self, item: &str) -> Result<Vec<FileRef>, Fail> {
        let f = self.0.get(item).ok_or_else(Fail::not_found)?;
        Ok(f.iter().enumerate().map(|(i, b)| FileRef { index: i as i64, size: b.len() as u64 }).collect())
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
    let d = scan::describe(&files, &Describe { item: "7".into(), library: "1".into(), kind: "photo".into() }).await.unwrap();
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

#[test]
fn problems_carry_the_old_words() {
    use witty::web::IntoResponse;
    let r = Fail::new(409, "PHOTOS409", "too many").into_response();
    assert_eq!(r.status().as_u16(), 409);
    assert_eq!(r.headers()["content-type"], "application/problem+json");
}
