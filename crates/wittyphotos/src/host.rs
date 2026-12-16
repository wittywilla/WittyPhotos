// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What the module asks of the server, and how: always as the person who is asking, so an album
//! never shows anyone a picture they couldn't open in the library.

use crate::model::Fail;
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::future::Future;
use witty::{
    Cx,
    host::{HostClient, ListItemsParams},
};

/// The kind of library WittyPhotos serves.
pub const LIBRARY_KIND: &str = "photos";

/// How many calls for single pictures go at once.
const AT_ONCE: usize = 16;

/// What the module needs to know about a picture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ItemInfo {
    /// The photo library it is in.
    pub library: i64,
    /// Its title.
    pub title: String,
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
    fn users(&self) -> impl Future<Output = HashMap<i64, String>> + Send;

    /// The module's settings, as an administrator set them.
    fn settings(&self) -> impl Future<Output = Result<BTreeMap<String, Value>, Fail>> + Send;

    /// Every photo library the server has, whoever may open it.
    fn all_photo_libraries(&self) -> impl Future<Output = Result<HashSet<i64>, Fail>> + Send;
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
                running.spawn(async move { (id, host.get_item(&id.to_string()).await) });
            }
            let Some(done) = running.join_next().await else { break };
            let (id, got) = done.map_err(Fail::failed)?;
            match got {
                Ok(item) => {
                    if let Some(library) = number(&item.library).filter(|l| photo.contains(l)) {
                        out.insert(id, ItemInfo { library, title: item.title });
                    }
                }
                // Not there, or not for this person: not theirs to see.
                Err(p) if p.status == 404 || p.status == 403 => {}
                Err(p) => return Err(Fail::from_host(&p)),
            }
        }
        Ok(out)
    }

    async fn users(&self) -> HashMap<i64, String> {
        match self.0.host_as_module().list_users().await {
            Ok(u) => u.users.into_iter().map(|u| (u.id, u.name)).collect(),
            Err(_) => HashMap::new(),
        }
    }

    async fn settings(&self) -> Result<BTreeMap<String, Value>, Fail> {
        Ok(self.0.host_as_module().get_settings().await.map_err(|p| Fail::from_host(&p))?.values)
    }

    async fn all_photo_libraries(&self) -> Result<HashSet<i64>, Fail> {
        Self::libraries_of(self.0.host_as_module()).await
    }
}
