// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What the module asks of the server, and how: always as the person who is asking, so an album
//! never shows anyone a picture they couldn't open in the library.

use crate::model::Fail;
use crate::photos::{Builder, Catalogue, Entry, entry_of};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use witty::{
    Cx,
    host::{GetItemParams, HostClient, ListItemsParams, PersonSettings},
};

/// The kind of library WittyPhotos serves.
pub const LIBRARY_KIND: &str = "photos";

/// How many calls for single pictures go at once.
const AT_ONCE: usize = 16;

/// How many pictures one call to the server may list.
const PAGE: i64 = 500;

/// What the module needs to know about a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    /// The photo library it is in.
    pub library: i64,
    /// Its title.
    pub title: String,
    /// The id of its upright picture (`pictures.poster`), which an app draws at
    /// `/api/v2/pictures/<id>`. None when the item has none.
    pub poster: Option<String>,
}

/// The server, as the person who is asking.
pub trait Hosting: Send + Sync {
    /// The photo libraries the person may open.
    fn photo_libraries(&self) -> impl Future<Output = Result<Vec<i64>, Fail>> + Send;

    /// Whether the server shows the person at least one picture in a library.
    fn has_items(&self, library: i64) -> impl Future<Output = Result<bool, Fail>> + Send;

    /// Those of these pictures the person may see, in a photo library, with where they are.
    fn items(&self, ids: &[i64]) -> impl Future<Output = Result<HashMap<i64, ItemInfo>, Fail>> + Send;

    /// Account names by number. Empty when the server won't say.
    fn users(&self) -> impl Future<Output = HashMap<String, String>> + Send;

    /// The module's settings, as an administrator set them.
    fn settings(&self) -> impl Future<Output = Result<BTreeMap<String, Value>, Fail>> + Send;

    /// The photo libraries the person may open, with their names, in the server's order.
    fn photo_library_names(&self) -> impl Future<Output = Result<Vec<(i64, String)>, Fail>> + Send;

    /// One page of a photo library as the person sees it, and where the next page starts.
    fn page(&self, library: i64, cursor: Option<String>) -> impl Future<Output = Result<(Vec<Entry>, Option<String>), Fail>> + Send;

    /// What the server says of these pictures, those the person may see, in the order asked. At
    /// most 500 at once.
    fn entries(&self, ids: &[i64]) -> impl Future<Output = Result<Vec<Entry>, Fail>> + Send;

    /// Asks the server to scan a library again.
    fn rescan(&self, library: i64) -> impl Future<Output = Result<(), Fail>> + Send;

    /// What the person has set for themselves, with the defaults filled in.
    fn my_settings(&self) -> impl Future<Output = Result<BTreeMap<String, Value>, Fail>> + Send;

    /// Sets one setting of the person's own.
    fn set_my_setting(&self, key: &str, value: Value) -> impl Future<Output = Result<(), Fail>> + Send;

    /// A library's pictures as the person sees them, read page by page: all of them, or those that
    /// match every one of the words. The most that is read is [`crate::photos::MOST_PICTURES`].
    fn read_library(&self, library: i64, search: &[String]) -> impl Future<Output = Result<Catalogue, Fail>> + Send {
        async move {
            let mut b = Builder::default();
            let mut cursor = None;
            loop {
                let (page, next) = self.page(library, cursor).await?;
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

fn number(id: &str) -> Option<i64> {
    id.parse().ok().filter(|&n| n > 0)
}

impl CxHost<'_> {
    async fn libraries_of(host: &HostClient) -> Result<HashSet<i64>, Fail> {
        let libs = host.list_libraries().await.map_err(|p| Fail::from_host(&p))?;
        Ok(libs.libraries.iter().filter(|l| l.kind == LIBRARY_KIND).filter_map(|l| number(&l.id)).collect())
    }
}

impl Hosting for CxHost<'_> {
    async fn photo_libraries(&self) -> Result<Vec<i64>, Fail> {
        Ok(Self::libraries_of(self.0.host()).await?.into_iter().collect())
    }

    async fn has_items(&self, library: i64) -> Result<bool, Fail> {
        let q = ListItemsParams { library: Some(library.to_string()), limit: Some(1), ..Default::default() };
        let page = self.0.host().list_items(&q).await.map_err(|p| Fail::from_host(&p))?;
        Ok(!page.items.is_empty())
    }

    async fn items(&self, ids: &[i64]) -> Result<HashMap<i64, ItemInfo>, Fail> {
        let mut want: Vec<i64> = ids.iter().copied().filter(|&n| n > 0).collect();
        want.sort_unstable();
        want.dedup();
        if want.is_empty() {
            return Ok(HashMap::new());
        }
        let photo = Self::libraries_of(self.0.host()).await?;
        let mut out = HashMap::new();
        let mut running = tokio::task::JoinSet::new();
        let mut next = want.into_iter();
        loop {
            while running.len() < AT_ONCE {
                let Some(id) = next.next() else { break };
                let host = self.0.host().clone();
                running.spawn(async move { (id, host.get_item(&id.to_string(), &GetItemParams::default()).await) });
            }
            let Some(done) = running.join_next().await else { break };
            let (id, got) = done.map_err(Fail::failed)?;
            match got {
                Ok(item) => {
                    if let Some(library) = number(&item.library).filter(|l| photo.contains(l)) {
                        let poster = item.pictures.and_then(|p| p.poster);
                        out.insert(id, ItemInfo { library, title: item.title, poster });
                    }
                }
                // Not there, or not for this person: not theirs to see.
                Err(p) if p.status == 404 || p.status == 403 => {}
                Err(p) => return Err(Fail::from_host(&p)),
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

    async fn photo_library_names(&self) -> Result<Vec<(i64, String)>, Fail> {
        let libs = self.0.host().list_libraries().await.map_err(|p| Fail::from_host(&p))?;
        Ok(libs.libraries.into_iter().filter(|l| l.kind == LIBRARY_KIND).filter_map(|l| Some((number(&l.id)?, l.name))).collect())
    }

    async fn page(&self, library: i64, cursor: Option<String>) -> Result<(Vec<Entry>, Option<String>), Fail> {
        let q = ListItemsParams { library: Some(library.to_string()), limit: Some(PAGE), cursor, ..Default::default() };
        let page = self.0.host().list_items(&q).await.map_err(|p| Fail::from_host(&p))?;
        Ok((page.items.iter().filter_map(entry_of).collect(), page.next))
    }

    async fn entries(&self, ids: &[i64]) -> Result<Vec<Entry>, Fail> {
        if ids.is_empty() {
            return Ok(vec![]);
        }
        let list = ids.iter().take(PAGE as usize).map(i64::to_string).collect::<Vec<_>>().join(",");
        let q = ListItemsParams { ids: Some(list), limit: Some(PAGE), ..Default::default() };
        let page = self.0.host().list_items(&q).await.map_err(|p| Fail::from_host(&p))?;
        Ok(page.items.iter().filter_map(entry_of).collect())
    }

    async fn rescan(&self, library: i64) -> Result<(), Fail> {
        self.0.host_as_module().rescan_library(&library.to_string()).await.map(drop).map_err(|p| Fail::from_host(&p))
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
