// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! WittyPhotos' own database: a SQLite file in the module's own folder, with migrations it owns.
//! It holds albums, and refers to the server's library, item and user ids as they are. A file made
//! by an earlier version opens as it is.

use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use std::collections::HashSet;
use std::path::Path;
use std::sync::Mutex;

/// The database's name in the module's folder.
pub const FILE: &str = "wittyphotos.db";

/// What went wrong.
#[derive(Debug)]
pub enum Error {
    /// No such album, or one the account may not see.
    NotFound,
    /// The database said no.
    Db(rusqlite::Error),
    /// The folder couldn't be made.
    Io(std::io::Error),
    /// There is no data folder.
    NoFolder,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotFound => f.write_str("not found"),
            Self::Db(e) => e.fmt(f),
            Self::Io(e) => e.fmt(f),
            Self::NoFolder => f.write_str("no data folder (WITTY_DATA): WittyPhotos needs the data permission"),
        }
    }
}

impl std::error::Error for Error {}

impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Self::Db(e)
    }
}

/// The schema, in order; each runs once. The first is albums: one belongs to the account that made
/// it; a shared one is also seen by every account that can open its library, which still sees only
/// the pictures it may.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS albums (
	   id INTEGER PRIMARY KEY,
	   library_id INTEGER NOT NULL,
	   owner_id INTEGER NOT NULL,
	   name TEXT NOT NULL,
	   description TEXT NOT NULL DEFAULT '',
	   shared INTEGER NOT NULL DEFAULT 0,
	   cover_item INTEGER,
	   created_at INTEGER NOT NULL,
	   updated_at INTEGER NOT NULL);
	 CREATE INDEX IF NOT EXISTS albums_lib ON albums(library_id, name);
	 CREATE INDEX IF NOT EXISTS albums_owner ON albums(owner_id);
	 CREATE TABLE IF NOT EXISTS album_items (
	   album_id INTEGER NOT NULL REFERENCES albums(id) ON DELETE CASCADE,
	   item_id INTEGER NOT NULL,
	   added_at INTEGER NOT NULL,
	   PRIMARY KEY(album_id, item_id));
	 CREATE INDEX IF NOT EXISTS album_items_item ON album_items(item_id);",
    // Favourites: the pictures a person keeps under the heart, one list for each account.
    "CREATE TABLE IF NOT EXISTS favorites (
	   user_id INTEGER NOT NULL,
	   item_id INTEGER NOT NULL,
	   library_id INTEGER NOT NULL,
	   added_at INTEGER NOT NULL,
	   PRIMARY KEY(user_id, item_id));
	 CREATE INDEX IF NOT EXISTS favorites_lib ON favorites(library_id, user_id);",
];

/// One album's row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Album {
    /// Its number.
    pub id: i64,
    /// The photo library it is in.
    pub library_id: i64,
    /// The account that made it.
    pub owner_id: i64,
    /// Its name.
    pub name: String,
    /// What it says about itself.
    pub description: String,
    /// Every account that can open the library sees it.
    pub shared: bool,
    /// The picture chosen as its cover, 0 for none.
    pub cover: i64,
    /// When it was made, in Unix seconds.
    pub created_at: i64,
    /// When it last changed, in Unix seconds.
    pub updated_at: i64,
}

const ALBUM_COLS: &str = "id, library_id, owner_id, name, description, shared, IFNULL(cover_item, 0), created_at, updated_at";

fn album(r: &rusqlite::Row) -> rusqlite::Result<Album> {
    Ok(Album {
        id: r.get(0)?,
        library_id: r.get(1)?,
        owner_id: r.get(2)?,
        name: r.get(3)?,
        description: r.get(4)?,
        shared: r.get(5)?,
        cover: r.get(6)?,
        created_at: r.get(7)?,
        updated_at: r.get(8)?,
    })
}

/// WittyPhotos' database.
pub struct Db {
    conn: Mutex<Connection>,
    now: Box<dyn Fn() -> i64 + Send + Sync>,
}

fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

impl Db {
    /// Opens (and makes, or brings up to date) the database in `dir`.
    pub fn open(dir: &Path) -> Result<Self, Error> {
        if dir.as_os_str().is_empty() {
            return Err(Error::NoFolder);
        }
        make_folder(dir).map_err(Error::Io)?;
        let conn = Connection::open(dir.join(FILE))?;
        conn.busy_timeout(std::time::Duration::from_millis(5000))?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let db = Self { conn: Mutex::new(conn), now: Box::new(unix_now) };
        db.migrate()?;
        Ok(db)
    }

    fn c(&self) -> std::sync::MutexGuard<'_, Connection> {
        // A panic while holding it leaves the database itself sound.
        self.conn.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn migrate(&self) -> Result<(), Error> {
        let mut c = self.c();
        c.execute("CREATE TABLE IF NOT EXISTS schema (version INTEGER NOT NULL)", [])?;
        let v: i64 = c.query_row("SELECT COALESCE(MAX(version), 0) FROM schema", [], |r| r.get(0))?;
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(v as usize) {
            let tx = c.transaction()?;
            tx.execute_batch(sql)?;
            tx.execute("DELETE FROM schema", [])?;
            tx.execute("INSERT INTO schema(version) VALUES(?)", [i as i64 + 1])?;
            tx.commit()?;
        }
        Ok(())
    }

    /// Writes what the write-ahead log holds into the file, so a copy of the file is whole.
    pub fn flush(&self) -> Result<(), Error> {
        self.c().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).optional()?;
        Ok(())
    }

    /// The albums of a library an account sees: its own, and the shared ones, by name.
    pub fn albums(&self, library: i64, user: i64) -> Result<Vec<Album>, Error> {
        let c = self.c();
        let mut q = c.prepare(&format!(
            "SELECT {ALBUM_COLS} FROM albums WHERE library_id = ? AND (owner_id = ? OR shared = 1) ORDER BY name COLLATE NOCASE LIMIT 2000"
        ))?;
        Ok(q.query_map(params![library, user], album)?.collect::<Result<_, _>>()?)
    }

    /// One album: `NotFound` when the account may not see it (not its own, not shared, and not an
    /// administrator).
    pub fn album(&self, id: i64, user: i64, admin: bool) -> Result<Album, Error> {
        let a =
            self.c().query_row(&format!("SELECT {ALBUM_COLS} FROM albums WHERE id = ?"), [id], album).optional()?.ok_or(Error::NotFound)?;
        if !a.shared && a.owner_id != user && !admin {
            return Err(Error::NotFound);
        }
        Ok(a)
    }

    /// How many albums an account has made.
    pub fn count_owned(&self, user: i64) -> Result<usize, Error> {
        let n: i64 = self.c().query_row("SELECT COUNT(*) FROM albums WHERE owner_id = ?", [user], |r| r.get(0))?;
        Ok(n as usize)
    }

    /// Makes an album.
    pub fn create(&self, library: i64, owner: i64, name: &str, description: &str, shared: bool) -> Result<Album, Error> {
        let now = (self.now)();
        let id = {
            let c = self.c();
            c.execute(
                "INSERT INTO albums(library_id, owner_id, name, description, shared, created_at, updated_at) VALUES(?,?,?,?,?,?,?)",
                params![library, owner, name, description, shared, now, now],
            )?;
            c.last_insert_rowid()
        };
        self.album(id, owner, true)
    }

    /// Changes an album's name, description and sharing, and its cover when `cover` is given (0
    /// goes back to the newest picture).
    pub fn update(&self, id: i64, name: &str, description: &str, shared: bool, cover: Option<i64>) -> Result<(), Error> {
        let mut c = self.c();
        let tx = c.transaction()?;
        if let Some(cover) = cover {
            tx.execute("UPDATE albums SET cover_item = ? WHERE id = ?", params![Some(cover).filter(|&c| c != 0), id])?;
        }
        tx.execute(
            "UPDATE albums SET name = ?, description = ?, shared = ?, updated_at = ? WHERE id = ?",
            params![name, description, shared, (self.now)(), id],
        )?;
        Ok(tx.commit()?)
    }

    /// Removes an album; the pictures stay.
    pub fn delete(&self, id: i64) -> Result<(), Error> {
        self.c().execute("DELETE FROM albums WHERE id = ?", [id])?;
        Ok(())
    }

    /// Puts items in an album, and says how many weren't there yet.
    pub fn add(&self, album: i64, ids: &[i64]) -> Result<usize, Error> {
        let now = (self.now)();
        let mut c = self.c();
        let tx = c.transaction()?;
        let mut added = 0;
        for id in ids {
            added += tx.execute("INSERT OR IGNORE INTO album_items(album_id, item_id, added_at) VALUES(?,?,?)", params![album, id, now])?;
        }
        tx.execute("UPDATE albums SET updated_at = ? WHERE id = ?", params![now, album])?;
        tx.commit()?;
        Ok(added)
    }

    /// Takes items out of an album.
    pub fn remove(&self, album: i64, ids: &[i64]) -> Result<(), Error> {
        let mut c = self.c();
        let tx = c.transaction()?;
        for id in ids {
            tx.execute("DELETE FROM album_items WHERE album_id = ? AND item_id = ?", params![album, id])?;
        }
        Ok(tx.commit()?)
    }

    /// An album's items, newest added first.
    pub fn items(&self, album: i64) -> Result<Vec<i64>, Error> {
        let c = self.c();
        let mut q = c.prepare("SELECT item_id FROM album_items WHERE album_id = ? ORDER BY added_at DESC, rowid DESC")?;
        Ok(q.query_map([album], |r| r.get(0))?.collect::<Result<_, _>>()?)
    }

    /// The albums, of those given, that hold an item.
    pub fn holding(&self, albums: &[i64], item: i64) -> Result<HashSet<i64>, Error> {
        if albums.is_empty() {
            return Ok(HashSet::new());
        }
        let marks = vec!["?"; albums.len()].join(",");
        let c = self.c();
        let mut q = c.prepare(&format!("SELECT album_id FROM album_items WHERE item_id = ? AND album_id IN ({marks})"))?;
        let args = std::iter::once(item).chain(albums.iter().copied());
        Ok(q.query_map(params_from_iter(args), |r| r.get(0))?.collect::<Result<_, _>>()?)
    }

    /// The pictures an account keeps as favourites in a library.
    pub fn favorites(&self, user: i64, library: i64) -> Result<HashSet<i64>, Error> {
        let c = self.c();
        let mut q = c.prepare("SELECT item_id FROM favorites WHERE user_id = ? AND library_id = ?")?;
        Ok(q.query_map(params![user, library], |r| r.get(0))?.collect::<Result<_, _>>()?)
    }

    /// Keeps a picture as a favourite of an account, or lets it go.
    pub fn set_favorite(&self, user: i64, item: i64, library: i64, on: bool) -> Result<(), Error> {
        if on {
            let now = (self.now)();
            self.c().execute(
                "INSERT OR IGNORE INTO favorites(user_id, item_id, library_id, added_at) VALUES(?, ?, ?, ?)",
                params![user, item, library, now],
            )?;
        } else {
            self.c().execute("DELETE FROM favorites WHERE user_id = ? AND item_id = ?", params![user, item])?;
        }
        Ok(())
    }

    /// Removes the albums an account made, and its favourites.
    pub fn forget_user(&self, user: i64) -> Result<(), Error> {
        self.c().execute("DELETE FROM albums WHERE owner_id = ?", [user])?;
        self.c().execute("DELETE FROM favorites WHERE user_id = ?", [user])?;
        Ok(())
    }

    /// Removes the albums and favourites of a library that went.
    pub fn forget_library(&self, library: i64) -> Result<(), Error> {
        self.c().execute("DELETE FROM albums WHERE library_id = ?", [library])?;
        self.c().execute("DELETE FROM favorites WHERE library_id = ?", [library])?;
        Ok(())
    }

    /// The libraries that have albums or favourites.
    pub fn libraries(&self) -> Result<Vec<i64>, Error> {
        let c = self.c();
        let mut q = c.prepare("SELECT library_id FROM albums UNION SELECT library_id FROM favorites")?;
        Ok(q.query_map([], |r| r.get(0))?.collect::<Result<_, _>>()?)
    }

    /// How many rows of a table there are. For tests of what a delete left.
    #[cfg(test)]
    pub fn count(&self, sql: &str) -> i64 {
        self.c().query_row(sql, [], |r| r.get(0)).unwrap()
    }
}

/// Makes the folder, for its owner alone.
fn make_folder(dir: &Path) -> std::io::Result<()> {
    let mut b = std::fs::DirBuilder::new();
    b.recursive(true);
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn store() {
        let dir = tempfile::tempdir().unwrap();
        let d = Db::open(dir.path()).unwrap();
        let a = d.create(1, 2, "Mine", "", false).unwrap();
        assert!(a.owner_id == 2 && a.library_id == 1, "{a:?}");
        assert!(matches!(d.album(a.id, 3, false), Err(Error::NotFound)), "someone else saw a private album");
        assert!(d.album(a.id, 3, true).is_ok(), "an admin didn't");
        assert_eq!(d.add(a.id, &[5, 6, 5]).unwrap(), 2);
        assert_eq!(d.items(a.id).unwrap(), [6, 5]);
        let h = d.holding(&[a.id, 99], 6).unwrap();
        assert!(h.contains(&a.id) && !h.contains(&99), "{h:?}");
        d.update(a.id, "Renamed", "d", true, Some(5)).unwrap();
        let got = d.album(a.id, 3, false).unwrap();
        assert!(got.name == "Renamed" && got.cover == 5 && got.shared, "{got:?}");
        d.remove(a.id, &[6]).unwrap();
        assert_eq!(d.count_owned(2).unwrap(), 1);
        drop(d);
        // Opened again, it's all there, and the schema isn't run twice.
        let d = Db::open(dir.path()).unwrap();
        assert_eq!(d.items(a.id).unwrap(), [5]);
        assert_eq!(d.count("SELECT COUNT(*) FROM schema"), 1);
        d.delete(a.id).unwrap();
        assert_eq!(d.count("SELECT COUNT(*) FROM album_items"), 0, "an album's items stayed after it went");
        assert!(matches!(Db::open(Path::new("")), Err(Error::NoFolder)), "no folder, no error");
    }

    /// A database the Go version made, with its tables and its one schema row, opens unchanged.
    #[test]
    fn a_database_made_by_the_go_version_opens() {
        let dir = tempfile::tempdir().unwrap();
        {
            let c = Connection::open(dir.path().join(FILE)).unwrap();
            c.execute("CREATE TABLE schema (version INTEGER NOT NULL)", []).unwrap();
            c.execute_batch(MIGRATIONS[0]).unwrap();
            c.execute("INSERT INTO schema(version) VALUES(1)", []).unwrap();
            c.execute(
                "INSERT INTO albums(library_id, owner_id, name, description, shared, cover_item, created_at, updated_at) VALUES(1,2,'Old','x',1,7,10,11)",
                [],
            )
            .unwrap();
            c.execute("INSERT INTO album_items(album_id, item_id, added_at) VALUES(1,7,10)", []).unwrap();
        }
        let d = Db::open(dir.path()).unwrap();
        let a = d.album(1, 9, false).unwrap();
        assert!(a.name == "Old" && a.cover == 7 && a.shared && a.created_at == 10 && a.updated_at == 11, "{a:?}");
        assert_eq!(d.items(1).unwrap(), [7]);
        assert_eq!(d.count("SELECT COUNT(*) FROM schema"), 1);
    }
}
