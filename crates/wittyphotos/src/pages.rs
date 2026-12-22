// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The routes behind WittyPhotos' pages: the library's timeline by month, its folders, its map,
//! one picture's details, favourites, and scanning from the page. Each answers for the person
//! asking, from what the server shows them.

use crate::albums::{Albums, path_id, read_json};
use crate::host::Hosting;
use crate::model::{Fail, Who};
use crate::photos::{BBox, Bounds, Catalogue, Detail, Filter, FolderRow, Group, MOST_PER_PAGE, Photo, Recent, words};
use crate::store::Db;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// How long a scan the page started is taken to be running when no event says it finished.
const SCAN_LASTS: Duration = Duration::from_secs(30 * 60);

/// What the page asks about a library: which of its pictures, as the words of the query say them.
#[derive(Debug, Default, Clone)]
pub struct Ask {
    /// The library.
    pub library: i64,
    /// Only the person's favourites.
    pub favorites: bool,
    /// Only this album's pictures.
    pub album: Option<i64>,
    /// Only this folder.
    pub folder: Option<String>,
    /// Words of a search.
    pub search: Vec<String>,
    /// Only this month (201907), 0 for pictures with no date.
    pub month: Option<i64>,
    /// Only what is in this box.
    pub bbox: Option<BBox>,
}

impl Ask {
    /// Reads a query. A library is a number; the rest is optional.
    pub fn from_query(q: &[(String, String)]) -> Result<Self, Fail> {
        let get = |k: &str| q.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
        let num = |k: &str| -> Result<Option<i64>, Fail> {
            get(k).filter(|v| !v.is_empty()).map(|v| v.parse::<i64>().map_err(|_| Fail::bad(format!("{k} is a number")))).transpose()
        };
        let bbox = match get("bbox").filter(|v| !v.is_empty()) {
            Some(b) => Some(BBox::parse(b).ok_or_else(|| Fail::bad("bbox is south,west,north,east in degrees"))?),
            None => None,
        };
        Ok(Self {
            library: num("library")?.unwrap_or(0),
            favorites: get("favorites") == Some("1"),
            album: num("album")?,
            folder: get("folder").map(str::to_owned),
            search: words(get("search").unwrap_or_default()),
            month: num("ym")?,
            bbox,
        })
    }
}

/// A photo library, as the page lists it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct LibraryRow {
    /// Its number.
    pub id: i64,
    /// Its name.
    pub name: String,
}

/// A month of the timeline.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct MonthRow {
    /// Year and month as 201907; 0 for pictures with no date.
    pub ym: i64,
    /// How many pictures.
    pub count: usize,
}

/// A page of pictures.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PhotoPage {
    /// The pictures, newest first.
    pub photos: Vec<Photo>,
    /// Where the next page starts, empty on the last.
    pub next_cursor: String,
}

/// The map's groups.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Places {
    /// The groups in the box.
    pub clusters: Vec<Group>,
    /// There were more groups than are given: zoom in.
    pub truncated: bool,
    /// Where every picture with a place is, when asked for with `fit`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bounds: Option<Bounds>,
}

/// Whether a scan the page started is still going.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ScanState {
    /// A scan is running.
    pub scanning: bool,
}

/// The scans the page started, until the server says they finished.
#[derive(Default)]
pub struct Scans(Mutex<HashMap<i64, Instant>>);

impl Scans {
    fn map(&self) -> std::sync::MutexGuard<'_, HashMap<i64, Instant>> {
        self.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// A scan of the library was started.
    pub fn started(&self, library: i64) {
        self.map().insert(library, Instant::now());
    }

    /// The server said a scan of the library finished.
    pub fn finished(&self, library: i64) {
        self.map().remove(&library);
    }

    /// Whether a scan started here is still taken to run.
    pub fn running(&self, library: i64) -> bool {
        let mut m = self.map();
        m.retain(|_, at| at.elapsed() < SCAN_LASTS);
        m.contains_key(&library)
    }
}

/// What the page's routes work with.
pub struct Pages<'a, H: Hosting> {
    /// The database.
    pub db: &'a Db,
    /// The server, as the person asking.
    pub host: &'a H,
    /// The person asking.
    pub who: &'a Who,
    /// What was read of libraries lately.
    pub recent: &'a Recent,
    /// The scans the page started.
    pub scans: &'a Scans,
}

/// A body that says a picture is, or isn't, a favourite.
#[derive(Debug, Deserialize)]
struct FavoriteBody {
    on: bool,
}

/// A body that says whether the map wants the outline.
#[derive(Debug, Deserialize)]
struct OutlineBody {
    outline: bool,
}

/// The setting of a person's own that holds their choice of the outline over the online map.
pub const OUTLINE: &str = "mapOutline";

impl<H: Hosting> Pages<'_, H> {
    fn albums(&self) -> Albums<'_, H> {
        Albums { db: self.db, host: self.host, who: self.who, max_albums: crate::albums::MAX_ALBUMS_PER_ACCOUNT }
    }

    /// A photo library the person may open, or nothing found.
    async fn open_library(&self, library: i64) -> Result<(), Fail> {
        if self.albums().photo_library(library).await { Ok(()) } else { Err(Fail::not_found()) }
    }

    /// GET /libraries: the photo libraries the person may open.
    pub async fn libraries(&self) -> Result<Vec<LibraryRow>, Fail> {
        let mut out = vec![];
        for (id, name) in self.host.photo_library_names().await? {
            if self.albums().photo_library(id).await {
                out.push(LibraryRow { id, name });
            }
        }
        Ok(out)
    }

    /// What a library holds for this person: read from the server, or what was read lately.
    async fn catalogue(&self, ask: &Ask) -> Result<Arc<Catalogue>, Fail> {
        self.open_library(ask.library).await?;
        if let Some(c) = self.recent.get(&self.who.id, ask.library).filter(|_| ask.search.is_empty()) {
            return Ok(c);
        }
        // One library is read at a time, and room is made for it first.
        let _turn = self.recent.turn().await;
        if !ask.search.is_empty() {
            return Ok(Arc::new(self.host.read_library(ask.library, &ask.search).await?));
        }
        if let Some(c) = self.recent.get(&self.who.id, ask.library) {
            return Ok(c);
        }
        let c = Arc::new(self.host.read_library(ask.library, &[]).await?);
        self.recent.put(&self.who.id, ask.library, c.clone());
        Ok(c)
    }

    /// Which pictures the question is about.
    async fn filter(&self, ask: &Ask) -> Result<Filter, Fail> {
        let mut only: Option<HashSet<i64>> = None;
        if ask.favorites {
            only = Some(self.db.favorites(&self.who.id, ask.library)?);
        }
        if let Some(id) = ask.album {
            let al = self.albums().openable(id).await?;
            if al.library_id != ask.library {
                return Err(Fail::not_found());
            }
            let ids: HashSet<i64> = self.albums().album_items(&al).await?.into_iter().collect();
            only = Some(match only {
                Some(f) => f.intersection(&ids).copied().collect(),
                None => ids,
            });
        }
        Ok(Filter { only, folder: ask.folder.clone(), month: ask.month, bbox: ask.bbox })
    }

    /// GET /photos/months
    pub async fn months(&self, ask: &Ask) -> Result<Vec<MonthRow>, Fail> {
        let c = self.catalogue(ask).await?;
        let f = Filter { month: None, ..self.filter(ask).await? };
        Ok(c.months(&f).into_iter().map(|(ym, count)| MonthRow { ym, count }).collect())
    }

    /// GET /photos: a page of pictures.
    pub async fn list(&self, ask: &Ask, cursor: Option<&str>, limit: Option<&str>) -> Result<PhotoPage, Fail> {
        let from = match cursor.filter(|c| !c.is_empty()) {
            None => 0,
            Some(c) => c.parse::<usize>().map_err(|_| Fail::bad("that cursor isn't one"))?,
        };
        let limit = match limit.filter(|l| !l.is_empty()) {
            None => 200,
            Some(l) => l.parse::<usize>().map_err(|_| Fail::bad("limit is a number"))?.clamp(1, MOST_PER_PAGE),
        };
        let c = self.catalogue(ask).await?;
        let (ids, next) = c.page(&self.filter(ask).await?, from, limit);
        let fav = self.db.favorites(&self.who.id, ask.library)?;
        let found = self.host.entries(&ids).await?;
        let photos = found.iter().filter(|e| e.library == ask.library).map(|e| e.photo(fav.contains(&e.id))).collect();
        Ok(PhotoPage { photos, next_cursor: next.map(|n| n.to_string()).unwrap_or_default() })
    }

    /// GET /photos/folders
    pub async fn folders(&self, ask: &Ask) -> Result<Vec<FolderRow>, Fail> {
        let c = self.catalogue(ask).await?;
        Ok(c.folders(&Filter::default()))
    }

    /// GET /photos/places: the map's groups for a part of the world at a zoom, or with `fit`, where
    /// all of them are.
    pub async fn places(&self, ask: &Ask, zoom: Option<&str>, fit: bool) -> Result<Places, Fail> {
        let zoom = match zoom.filter(|z| !z.is_empty()) {
            None => 0,
            Some(z) => z.parse::<u32>().map_err(|_| Fail::bad("zoom is a whole number"))?.min(20),
        };
        let c = self.catalogue(ask).await?;
        let f = self.filter(ask).await?;
        if fit {
            return Ok(Places { clusters: vec![], truncated: false, bounds: c.bounds(&f) });
        }
        let (clusters, truncated) = c.groups(&f, zoom);
        Ok(Places { clusters, truncated, bounds: None })
    }

    /// GET /photos/{id}: one picture's details.
    pub async fn detail(&self, id: &str) -> Result<Detail, Fail> {
        let id = path_id(id).ok_or_else(Fail::not_found)?;
        let e = self.host.entries(&[id]).await?.into_iter().next().ok_or_else(Fail::not_found)?;
        self.open_library(e.library).await?;
        let fav = self.db.favorites(&self.who.id, e.library)?.contains(&id);
        Ok(e.detail(fav))
    }

    /// PUT /photos/{id}/favorite {on}
    pub async fn favorite(&self, id: &str, body: &[u8]) -> Result<bool, Fail> {
        if self.who.kind == "guest" {
            return Err(Fail::new(403, "PHOTOS403", "a guest can't keep favourites"));
        }
        let id = path_id(id).ok_or_else(Fail::not_found)?;
        let on = read_json::<FavoriteBody>(body).ok_or_else(|| Fail::bad("say {\"on\": true} or {\"on\": false}"))?.on;
        let e = self.host.entries(&[id]).await?.into_iter().next().ok_or_else(Fail::not_found)?;
        self.open_library(e.library).await?;
        self.db.set_favorite(&self.who.id, id, e.library, on)?;
        Ok(on)
    }

    /// GET /libraries/{id}/scan
    pub async fn scan_state(&self, id: &str) -> Result<ScanState, Fail> {
        let id = path_id(id).ok_or_else(Fail::not_found)?;
        self.open_library(id).await?;
        Ok(ScanState { scanning: self.scans.running(id) })
    }

    /// POST /libraries/{id}/scan: an administrator asks the server for a scan.
    pub async fn scan(&self, id: &str) -> Result<ScanState, Fail> {
        let id = path_id(id).ok_or_else(Fail::not_found)?;
        self.open_library(id).await?;
        if !self.who.admin {
            return Err(Fail::new(403, "PHOTOS403", "only an administrator can scan a library"));
        }
        self.host.rescan(id).await?;
        self.scans.started(id);
        Ok(ScanState { scanning: true })
    }

    /// PUT /map/outline {outline}: this person's choice of the outline over the online map.
    pub async fn set_outline(&self, body: &[u8]) -> Result<bool, Fail> {
        let on = read_json::<OutlineBody>(body).ok_or_else(|| Fail::bad("say {\"outline\": true} or {\"outline\": false}"))?.outline;
        self.host.set_my_setting(OUTLINE, serde_json::json!(on)).await?;
        Ok(on)
    }
}
