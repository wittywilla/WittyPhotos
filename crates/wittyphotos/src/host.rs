// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What the module asks of the server, and how: always as the person who is asking, so an album
//! never shows anyone a picture they couldn't open in the library.

use crate::model::Fail;
use crate::pages::ScanState;
use crate::photos::{Builder, Catalogue, Entry, entry_of};
use crate::scan::{self, CxFiles};
use crate::store::Db;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use witty::{
    Cx,
    host::{HostClient, Item, LibraryScan, ListItemsParams, PersonSettings},
};

/// The kind of library WittyPhotos serves.
pub const LIBRARY_KIND: &str = "photos";

/// How many pictures one call to the server may list.
const PAGE: usize = 500;

/// What the module needs to know about a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    /// The photo library it is in.
    pub library: String,
    /// Its title.
    pub title: String,
    /// The id of its upright picture (`pictures.poster`), which an app draws at
    /// `/api/v2/pictures/<id>`. None when the item has none.
    pub poster: Option<String>,
}

/// The server, as the person who is asking.
pub trait Hosting: Send + Sync {
    /// The photo libraries the person may open.
    fn photo_libraries(&self) -> impl Future<Output = Result<Vec<String>, Fail>> + Send;

    /// Whether the server shows the person at least one picture in a library.
    fn has_items(&self, library: &str) -> impl Future<Output = Result<bool, Fail>> + Send;

    /// Those of these pictures the person may see, in a photo library, with where they are.
    fn items(&self, ids: &[String]) -> impl Future<Output = Result<HashMap<String, ItemInfo>, Fail>> + Send;

    /// Account names by id. Empty when the server won't say.
    fn users(&self) -> impl Future<Output = HashMap<String, String>> + Send;

    /// The module's settings, as an administrator set them.
    fn settings(&self) -> impl Future<Output = Result<BTreeMap<String, Value>, Fail>> + Send;

    /// The photo libraries the person may open, with their names, in the server's order.
    fn photo_library_names(&self) -> impl Future<Output = Result<Vec<(String, String)>, Fail>> + Send;

    /// One page of a photo library as the person sees it, and where the next page starts.
    fn page(&self, library: &str, cursor: Option<String>) -> impl Future<Output = Result<(Vec<Entry>, Option<String>), Fail>> + Send;

    /// What the server says of these pictures, those the person may see, in the order asked. At
    /// most 500 at once.
    fn entries(&self, ids: &[String]) -> impl Future<Output = Result<Vec<Entry>, Fail>> + Send;

    /// Asks the server to scan a library again.
    fn rescan(&self, library: &str) -> impl Future<Output = Result<(), Fail>> + Send;

    /// How far the scan of a library has got.
    fn scan(&self, library: &str) -> impl Future<Output = Result<ScanState, Fail>> + Send;

    /// What the person has set for themselves, with the defaults filled in.
    fn my_settings(&self) -> impl Future<Output = Result<BTreeMap<String, Value>, Fail>> + Send;

    /// Sets one setting of the person's own.
    fn set_my_setting(&self, key: &str, value: Value) -> impl Future<Output = Result<(), Fail>> + Send;

    /// The date a picture's own file says, if it says one.
    fn inside_date(&self, e: &Entry) -> impl Future<Output = Result<Option<String>, Fail>> + Send;

    /// Whether the start of a picture's file can be read and is a picture's.
    fn readable(&self, e: &Entry) -> impl Future<Output = bool> + Send;

    /// A library's pictures as the person sees them, read page by page: all of them, or those that
    /// match every one of the words. The most that is read is [`crate::photos::MOST_PICTURES`].
    fn read_library(&self, db: &Db, library: &str, search: &[String]) -> impl Future<Output = Result<Catalogue, Fail>> + Send {
        async move {
            let mut b = Builder::default();
            let mut cursor = None;
            let until = std::time::Instant::now() + crate::dates::BUDGET;
            loop {
                let (mut page, next) = self.page(library, cursor).await?;
                crate::dates::settle(self, db, &mut page, until).await;
                for e in page.iter().filter(|e| search.is_empty() || e.matches(search)) {
                    b.add(e);
                }
                match next {
                    Some(n) if !b.full() => cursor = Some(n),
                    _ => break,
                }
            }
            Ok(b.finish())
        }
    }
}

/// The server, over a handler's [`Cx`].
pub struct CxHost<'a>(pub &'a Cx);

/// What the host says of a scan, as the page is told it. `total` is newer than the Module SDK this
/// builds with may be, so it is read by its name: a host that doesn't count files first leaves it out.
fn scan_state(s: &LibraryScan) -> ScanState {
    let count = |n: i64| u64::try_from(n).unwrap_or(0);
    let total = serde_json::to_value(s).ok().and_then(|v| v.get("total").and_then(Value::as_u64)).filter(|&t| t > 0);
    ScanState { scanning: s.running, done: count(s.done), found: count(s.found), total }
}

impl CxHost<'_> {
    async fn libraries_of(host: &HostClient) -> Result<HashSet<String>, Fail> {
        let libs = host.list_libraries().await.map_err(|p| Fail::from_host(&p))?;
        Ok(libs.libraries.into_iter().filter(|l| l.kind == LIBRARY_KIND).map(|l| l.id).collect())
    }

    /// Those of these items the person may see, in the order the host gives them. The host leaves out what
    /// isn't there or isn't theirs.
    async fn some(&self, ids: &[String]) -> Result<Vec<Item>, Fail> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let q = ListItemsParams { ids: Some(ids.join(",")), limit: Some(PAGE as i64), detail: Some(true), ..Default::default() };
        Ok(self.0.host().list_items(&q).await.map_err(|p| Fail::from_host(&p))?.items)
    }
}

impl Hosting for CxHost<'_> {
    async fn photo_libraries(&self) -> Result<Vec<String>, Fail> {
        Ok(Self::libraries_of(self.0.host()).await?.into_iter().collect())
    }

    async fn has_items(&self, library: &str) -> Result<bool, Fail> {
        let q = ListItemsParams { library: Some(library.to_owned()), limit: Some(1), ..Default::default() };
        let page = self.0.host().list_items(&q).await.map_err(|p| Fail::from_host(&p))?;
        Ok(!page.items.is_empty())
    }

    async fn items(&self, ids: &[String]) -> Result<HashMap<String, ItemInfo>, Fail> {
        let want: Vec<String> = ids.iter().collect::<std::collections::BTreeSet<_>>().into_iter().cloned().collect();
        if want.is_empty() {
            return Ok(HashMap::new());
        }
        let photo = Self::libraries_of(self.0.host()).await?;
        let mut out = HashMap::new();
        for some in want.chunks(PAGE) {
            for item in self.some(some).await?.into_iter().filter(|i| photo.contains(&i.library)) {
                let poster = item.pictures.and_then(|p| p.poster);
                out.insert(item.id, ItemInfo { library: item.library, title: item.title, poster });
            }
        }
        Ok(out)
    }

    async fn users(&self) -> HashMap<String, String> {
        match self.0.host_as_module().list_users().await {
            Ok(u) => u.users.into_iter().map(|u| (u.id, u.name)).collect(),
            Err(_) => HashMap::new(),
        }
    }

    async fn settings(&self) -> Result<BTreeMap<String, Value>, Fail> {
        Ok(self.0.host_as_module().get_settings().await.map_err(|p| Fail::from_host(&p))?.values)
    }

    async fn photo_library_names(&self) -> Result<Vec<(String, String)>, Fail> {
        let libs = self.0.host().list_libraries().await.map_err(|p| Fail::from_host(&p))?;
        Ok(libs.libraries.into_iter().filter(|l| l.kind == LIBRARY_KIND).map(|l| (l.id, l.name)).collect())
    }

    async fn page(&self, library: &str, cursor: Option<String>) -> Result<(Vec<Entry>, Option<String>), Fail> {
        let q = ListItemsParams {
            library: Some(library.to_owned()),
            limit: Some(PAGE as i64),
            cursor,
            detail: Some(true),
            ..Default::default()
        };
        let page = self.0.host().list_items(&q).await.map_err(|p| Fail::from_host(&p))?;
        Ok((page.items.iter().filter_map(entry_of).collect(), page.next))
    }

    async fn entries(&self, ids: &[String]) -> Result<Vec<Entry>, Fail> {
        let found = self.some(&ids[..ids.len().min(PAGE)]).await?;
        // In the order asked, whatever order the host answers in.
        let mut by_id: HashMap<&str, &Item> = found.iter().map(|i| (i.id.as_str(), i)).collect();
        Ok(ids.iter().filter_map(|id| by_id.remove(id.as_str())).filter_map(entry_of).collect())
    }

    async fn inside_date(&self, e: &Entry) -> Result<Option<String>, Fail> {
        scan::inside_date(&CxFiles { cx: self.0, as_module: false }, &e.id, u64::try_from(e.size).unwrap_or(0), &e.file_name, e.video).await
    }

    async fn readable(&self, e: &Entry) -> bool {
        scan::readable(&CxFiles { cx: self.0, as_module: false }, &e.id, u64::try_from(e.size).unwrap_or(0), &e.file_name).await
    }

    async fn rescan(&self, library: &str) -> Result<(), Fail> {
        self.0.host_as_module().rescan_library(library).await.map(drop).map_err(|p| Fail::from_host(&p))
    }

    async fn scan(&self, library: &str) -> Result<ScanState, Fail> {
        let s = self.0.host_as_module().get_library_scan(library).await.map_err(|p| Fail::from_host(&p))?;
        Ok(scan_state(&s))
    }

    async fn my_settings(&self) -> Result<BTreeMap<String, Value>, Fail> {
        let s = self.0.host().get_settings().await.map_err(|p| Fail::from_host(&p))?;
        Ok(s.person)
    }

    async fn set_my_setting(&self, key: &str, value: Value) -> Result<(), Fail> {
        let body = PersonSettings { values: BTreeMap::from([(key.to_owned(), value)]) };
        self.0.host().put_my_settings(&body).await.map_err(|p| Fail::from_host(&p))
    }
}
