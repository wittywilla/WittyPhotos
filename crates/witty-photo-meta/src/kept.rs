// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What a person keeps, as it moves between a server, an app and another computer (the `witty-kept` document,
//! docs/DATA.md): per picture, whether it is a favourite and which of the person's own albums hold it.

use crate::store::{Db, Error};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::BTreeMap;

/// The most bytes of a document that is taken in.
pub const MAX_KEPT: usize = 32 << 20;
/// The longest an album's name may be.
const MAX_NAME: usize = 200;
/// The longest its description may be.
const MAX_DESCRIPTION: usize = 4000;

/// An album that holds a picture.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct InAlbum {
    /// Its name, which is what joins it with an album that is already here.
    pub name: String,
    /// What it says about itself.
    pub description: String,
}

/// What is kept about one picture.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Item {
    /// The person keeps it under the heart.
    pub favourite: bool,
    /// Their own albums that hold it.
    pub albums: Vec<InAlbum>,
}

/// The document's `items` as JSON.
pub fn document(items: &BTreeMap<String, Item>) -> Value {
    json!({"items": items})
}

/// Reads a document's `items`. None when it isn't one or is too large.
pub fn read(body: &[u8]) -> Option<BTreeMap<String, Item>> {
    #[derive(Deserialize)]
    struct Doc {
        items: BTreeMap<String, Item>,
    }
    (body.len() <= MAX_KEPT).then(|| serde_json::from_slice::<Doc>(body).ok())?.map(|d| d.items)
}

impl Db {
    /// A person's favourites and their own albums, by picture. Albums others shared aren't theirs to take.
    pub fn kept(&self, user: &str) -> Result<BTreeMap<String, Item>, Error> {
        let c = self.c();
        let mut all: BTreeMap<String, Item> = BTreeMap::new();
        let mut q = c.prepare("SELECT item_id FROM favorites WHERE user_id = ?")?;
        for id in q.query_map([user], |r| r.get::<_, String>(0))? {
            all.entry(id?).or_default().favourite = true;
        }
        let mut q = c.prepare(
            "SELECT i.item_id, a.name, a.description FROM album_items i JOIN albums a ON a.id = i.album_id
             WHERE a.owner_id = ? ORDER BY a.id, i.added_at",
        )?;
        let rows = q.query_map([user], |r| Ok((r.get::<_, String>(0)?, InAlbum { name: r.get(1)?, description: r.get(2)? })))?;
        for row in rows {
            let (id, album) = row?;
            all.entry(id).or_default().albums.push(album);
        }
        Ok(all)
    }

    /// Takes in what is kept of one picture of `library`. An album is the person's own of that name in that
    /// library, made private when there is none; `most` bounds how many they may have (None: no bound), and
    /// `albums` says whether this person may change albums at all. Returns how many things were added.
    pub fn take_kept(&self, user: &str, item: &str, library: &str, kept: &Item, albums: bool, most: Option<usize>) -> Result<usize, Error> {
        let mut taken = 0;
        if kept.favourite && !self.favorites(user, library)?.contains(item) {
            self.set_favorite(user, item, library, true)?;
            taken += 1;
        }
        for a in kept.albums.iter().filter(|_| albums) {
            let name = a.name.trim();
            if name.is_empty() || name.len() > MAX_NAME || a.description.len() > MAX_DESCRIPTION {
                continue;
            }
            let here: Option<i64> = self
                .c()
                .query_row(
                    "SELECT id FROM albums WHERE owner_id = ? AND library_id = ? AND name = ? ORDER BY id LIMIT 1",
                    params![user, library, name],
                    |r| r.get(0),
                )
                .optional()?;
            let id = match here {
                Some(id) => id,
                None if most.is_none_or(|m| self.count_owned(user).is_ok_and(|n| n < m)) => {
                    self.create(library, user, name, a.description.trim(), false)?.id
                }
                None => continue,
            };
            taken += self.add(id, &[item.to_owned()])?;
        }
        Ok(taken)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn trip(favourite: bool) -> Item {
        Item { favourite, albums: vec![InAlbum { name: "Trip".into(), description: String::new() }] }
    }

    #[test]
    fn albums_come_back_private_and_within_their_bounds() {
        let d = tempfile::tempdir().unwrap();
        let db = Db::open(d.path()).unwrap();
        assert_eq!(db.take_kept("1", "p", "7", &trip(true), true, Some(1)).unwrap(), 2);
        assert_eq!(db.take_kept("1", "p", "7", &trip(true), true, Some(1)).unwrap(), 0, "twice is once");
        assert!(!db.albums("7", "1").unwrap()[0].shared);
        assert_eq!(db.take_kept("2", "p", "7", &trip(false), false, None).unwrap(), 0, "a profile that can't change albums makes none");
        assert_eq!(db.take_kept("1", "p", "8", &trip(false), true, Some(1)).unwrap(), 0, "no more albums than a person may have");
        assert!(db.kept("2").unwrap().is_empty(), "nobody else's");
        db.forget_user("1").unwrap();
        assert!(db.kept("1").unwrap().is_empty());
    }
}
