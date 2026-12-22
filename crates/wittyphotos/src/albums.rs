// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! Albums: a named set of pictures in one photo library. One belongs to the account that made it;
//! a shared one is also seen by every account that can open its library, which still sees only the
//! pictures its own limits allow.

use crate::host::{Hosting, ItemInfo};
use crate::model::{Album, Fail, Who};
use crate::store::{self, Db};
use serde::{Deserialize, Deserializer, de::DeserializeOwned};
use std::collections::{HashMap, HashSet};

/// What one account can keep: far more than a person makes, and each row is a place to store things
/// on someone else's disk. An administrator has no limit.
pub const MAX_ALBUMS_PER_ACCOUNT: usize = 200;

/// The most pictures one call may name.
pub const MAX_ALBUM_BATCH: usize = 2000;

/// The most a call that makes or changes an album may carry, in bytes.
pub const MAX_ALBUM_BODY: usize = 16 << 10;

/// The most a call that adds or removes pictures may carry, in bytes.
pub const MAX_ITEMS_BODY: usize = 256 << 10;

/// The longest id of a library or a picture.
const MAX_ID: usize = 200;

/// A null stands for what isn't said, as it does for the apps that send one.
fn lenient<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(d: D) -> Result<T, D::Error> {
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// What a call that makes or changes an album carries.
#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AlbumBody {
    #[serde(default, deserialize_with = "lenient")]
    library_id: String,
    #[serde(default, deserialize_with = "lenient")]
    name: String,
    #[serde(default, deserialize_with = "lenient")]
    description: String,
    #[serde(default, deserialize_with = "lenient")]
    shared: bool,
    #[serde(default)]
    cover_id: Option<String>,
}

impl AlbumBody {
    /// Trims the words and refuses what is too short or too long.
    fn clean(&mut self) -> Result<(), Fail> {
        self.name = self.name.trim().to_owned();
        self.description = self.description.trim().to_owned();
        if self.name.is_empty() || self.name.len() > 200 {
            return Err(Fail::bad("an album needs a name of up to 200 characters"));
        }
        if self.description.len() > 4000 {
            return Err(Fail::bad("the description is too long"));
        }
        Ok(())
    }
}

/// Reads the first JSON value of a body, as what follows it is none of this module's business.
/// Nothing readable is `None`.
pub fn read_json<T: DeserializeOwned>(body: &[u8]) -> Option<T> {
    serde_json::Deserializer::from_slice(body).into_iter::<T>().next()?.ok()
}

/// A number in a path: an album's.
pub fn path_id(s: &str) -> Option<i64> {
    s.parse::<i64>().ok().filter(|&n| n > 0)
}

/// A library's or a picture's id, as the host gives it.
pub fn host_id(s: &str) -> Option<&str> {
    (!s.is_empty() && s.len() <= MAX_ID && !s.contains(',')).then_some(s)
}

/// What the album routes work with.
pub struct Albums<'a, H: Hosting> {
    /// The database.
    pub db: &'a Db,
    /// The server, as the person asking.
    pub host: &'a H,
    /// The person asking.
    pub who: &'a Who,
    /// How many albums an ordinary account may have.
    pub max_albums: usize,
}

impl<H: Hosting> Albums<'_, H> {
    /// Says whether a library is a photo library the person may open: one of the server's photo
    /// libraries, and, for a profile with limits (which may hold it to some libraries), one the
    /// server shows it something of.
    pub async fn photo_library(&self, id: &str) -> bool {
        if host_id(id).is_none() {
            return false;
        }
        let Ok(libs) = self.host.photo_libraries().await else { return false };
        if !libs.iter().any(|l| l == id) {
            return false;
        }
        if self.who.limited && !self.who.admin {
            return self.host.has_items(id).await.unwrap_or(false);
        }
        true
    }

    /// The pictures of `ids` the person may see (in one library, when `library` isn't empty).
    pub async fn visible(&self, library: &str, ids: &[String]) -> Result<HashMap<String, ItemInfo>, Fail> {
        let mut found = self.host.items(ids).await?;
        if !library.is_empty() {
            found.retain(|_, it| it.library == library);
        }
        Ok(found)
    }

    /// Albums as the person sees them: counts and covers over the pictures they may see.
    pub async fn views(&self, list: &[store::Album]) -> Result<Vec<Album>, Fail> {
        let mut members: HashMap<i64, Vec<String>> = HashMap::new();
        let (mut all, mut seen) = (vec![], HashSet::new());
        for al in list {
            let ids = self.db.items(al.id)?;
            for id in ids.iter().chain((!al.cover.is_empty()).then_some(&al.cover)) {
                if seen.insert(id.clone()) {
                    all.push(id.clone());
                }
            }
            members.insert(al.id, ids);
        }
        let vis = self.visible("", &all).await?;
        let names = self.host.users().await;
        Ok(list
            .iter()
            .map(|al| {
                let mut v = Album {
                    id: al.id,
                    library_id: al.library_id.clone(),
                    owner_id: al.owner_id.clone(),
                    owner: names.get(&al.owner_id).cloned().unwrap_or_default(),
                    name: al.name.clone(),
                    description: al.description.clone(),
                    shared: al.shared,
                    created_at: al.created_at,
                    updated_at: al.updated_at,
                    ..Album::default()
                };
                // Newest added first.
                for id in members[&al.id].iter().filter(|id| vis.contains_key(*id)) {
                    if v.count == 0 {
                        v.cover_id = id.clone();
                    }
                    v.count += 1;
                }
                if !al.cover.is_empty() && vis.contains_key(&al.cover) {
                    v.cover_id = al.cover.clone();
                }
                v.cover_poster = vis.get(&v.cover_id).and_then(|i| i.poster.clone());
                v
            })
            .collect())
    }

    /// GET /albums?library=[&item=]
    pub async fn list(&self, library: Option<&str>, item: Option<&str>) -> Result<Vec<Album>, Fail> {
        let lib = library.unwrap_or_default();
        if !self.photo_library(lib).await {
            return Err(Fail::not_found());
        }
        let mut list = self.db.albums(lib, &self.who.id)?;
        if let Some(v) = item.filter(|v| !v.is_empty()) {
            let item = host_id(v).ok_or_else(|| Fail::bad("item is a picture's id"))?;
            // Asking which albums hold a picture says it is there.
            if !self.visible(lib, &[item.to_owned()]).await?.contains_key(item) {
                return Ok(vec![]);
            }
            let ids: Vec<i64> = list.iter().map(|a| a.id).collect();
            let holding = self.db.holding(&ids, item)?;
            list.retain(|a| holding.contains(&a.id));
        }
        let mut views = self.views(&list).await?;
        // Someone else's album with nothing in it that the person may see would still tell its name and owner.
        views.retain(|v| v.count > 0 || v.owner_id == self.who.id);
        Ok(views)
    }

    /// POST /albums {libraryId, name, description, shared}
    pub async fn create(&self, body: &[u8]) -> Result<Album, Fail> {
        let p = self.who;
        if !p.can_post() {
            return Err(Fail::new(403, "PHOTOS403", "this profile can't make albums"));
        }
        if !p.admin {
            let n = self.db.count_owned(&p.id).map_err(|_| Fail::new(500, "PHOTOS500", "could not check that"))?;
            if n >= self.max_albums {
                let msg = format!("You have {n} albums, which is as many as one account can have. Remove some first.");
                return Err(Fail::new(409, "PHOTOS409", msg));
            }
        }
        let mut b: AlbumBody = read_json(body).ok_or_else(|| Fail::bad("the request isn't readable"))?;
        b.clean()?;
        if !self.photo_library(&b.library_id).await {
            return Err(Fail::not_found());
        }
        let al = self.db.create(&b.library_id, &p.id, &b.name, &b.description, b.shared)?;
        Ok(self.views(&[al]).await?.remove(0))
    }

    /// Loads an album the person may change: their own, or any for an administrator.
    pub fn own_album(&self, id: &str) -> Result<store::Album, Fail> {
        let id = path_id(id).ok_or_else(Fail::not_found)?;
        if !self.who.can_post() {
            return Err(Fail::new(403, "PHOTOS403", "this profile can't change albums"));
        }
        match self.db.album(id, &self.who.id, self.who.admin) {
            Ok(al) if al.owner_id == self.who.id || self.who.admin => Ok(al),
            _ => Err(Fail::not_found()),
        }
    }

    /// PUT /albums/{id} {name, description, shared, coverId}
    pub async fn update(&self, id: &str, body: &[u8]) -> Result<(), Fail> {
        let al = self.own_album(id)?;
        let mut b: AlbumBody = read_json(body).ok_or_else(|| Fail::bad("the request isn't readable"))?;
        b.clean()?;
        if let Some(cover) = b.cover_id.as_ref().filter(|c| !c.is_empty()) {
            let fits = match self.host.items(std::slice::from_ref(cover)).await {
                Ok(found) => found.get(cover).is_some_and(|it| it.library == al.library_id),
                Err(_) => false,
            };
            if !fits {
                return Err(Fail::bad("that picture can't be the cover"));
            }
        }
        Ok(self.db.update(al.id, &b.name, &b.description, b.shared, b.cover_id.as_deref())?)
    }

    /// DELETE /albums/{id}: the pictures stay.
    pub fn delete(&self, id: &str) -> Result<(), Fail> {
        let al = self.own_album(id)?;
        Ok(self.db.delete(al.id)?)
    }

    /// Reads `{ids}`: one to 2000 pictures.
    fn read_ids(body: &[u8]) -> Result<Vec<String>, Fail> {
        #[derive(Deserialize)]
        struct Ids {
            #[serde(default, deserialize_with = "lenient")]
            ids: Vec<String>,
        }
        match read_json::<Ids>(body) {
            Some(b) if !b.ids.is_empty() && b.ids.len() <= MAX_ALBUM_BATCH && b.ids.iter().all(|i| host_id(i).is_some()) => Ok(b.ids),
            _ => Err(Fail::bad("ids must list 1 to 2000 pictures")),
        }
    }

    /// POST /albums/{id}/items {ids}: only pictures the person may see, of the album's library.
    pub async fn add(&self, id: &str, body: &[u8]) -> Result<usize, Fail> {
        let al = self.own_album(id)?;
        let ids = Self::read_ids(body)?;
        let vis = self.visible(&al.library_id, &ids).await?;
        let allowed: Vec<String> = ids.into_iter().filter(|id| vis.contains_key(id)).collect();
        Ok(self.db.add(al.id, &allowed)?)
    }

    /// DELETE /albums/{id}/items {ids}
    pub fn remove(&self, id: &str, body: &[u8]) -> Result<(), Fail> {
        let al = self.own_album(id)?;
        let ids = Self::read_ids(body)?;
        Ok(self.db.remove(al.id, &ids)?)
    }

    /// The pictures of an album the person may see, newest added first.
    pub async fn album_items(&self, al: &store::Album) -> Result<Vec<String>, Fail> {
        let ids = self.db.items(al.id)?;
        let vis = self.visible(&al.library_id, &ids).await?;
        Ok(ids.into_iter().filter(|id| vis.contains_key(id)).collect())
    }

    /// An album the person may open, in a photo library they may open.
    pub async fn openable(&self, id: i64) -> Result<store::Album, Fail> {
        let al = self.db.album(id, &self.who.id, self.who.admin).map_err(|_| Fail::not_found())?;
        if !self.photo_library(&al.library_id).await {
            return Err(Fail::not_found());
        }
        Ok(al)
    }

    /// GET /albums/{id}/items: `{ids}`, for the server's photo lists.
    pub async fn items(&self, id: &str) -> Result<Vec<String>, Fail> {
        let id = path_id(id).ok_or_else(Fail::not_found)?;
        let al = self.openable(id).await?;
        self.album_items(&al).await
    }
}
