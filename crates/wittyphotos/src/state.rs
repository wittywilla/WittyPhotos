// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The module's data folder and the database in it: opened when something first needs it, flushed
//! for a backup, closed for an uninstall, and what the server's events and lifecycle do to it.

use crate::model::Fail;
use crate::store::Db;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

enum Slot {
    /// Not opened yet, or let go of.
    Closed,
    /// Open.
    Open(Arc<Db>),
    /// Writes were stopped for good: the process is about to.
    Quiet,
}

/// The module's folder and its database.
pub struct State {
    dir: Option<PathBuf>,
    slot: Mutex<Slot>,
}

impl State {
    /// For the folder the host gave (`WITTY_DATA`), if it did.
    pub fn new(dir: Option<PathBuf>) -> Self {
        Self { dir, slot: Mutex::new(Slot::Closed) }
    }

    fn slot(&self) -> std::sync::MutexGuard<'_, Slot> {
        self.slot.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The database, opened the first time something needs it.
    pub fn db(&self) -> Result<Arc<Db>, Fail> {
        let mut slot = self.slot();
        match &*slot {
            Slot::Open(db) => return Ok(db.clone()),
            Slot::Quiet => return Err(Fail::new(503, "PHOTOS503", "WittyPhotos can't reach its data right now")),
            Slot::Closed => {}
        }
        let opened = match &self.dir {
            Some(d) => Db::open(d),
            None => Err(crate::store::Error::NoFolder),
        };
        match opened {
            Ok(db) => {
                let db = Arc::new(db);
                *slot = Slot::Open(db.clone());
                Ok(db)
            }
            Err(e) => {
                tracing::error!(cat = "library", err = %e, "its database can't be reached");
                Err(Fail::new(503, "PHOTOS503", "WittyPhotos can't reach its data right now"))
            }
        }
    }

    /// A backup is about to copy the folder: what the log holds goes into the file. Nothing open is
    /// nothing to flush.
    pub fn flush(&self) -> Result<(), Fail> {
        let open = match &*self.slot() {
            Slot::Open(db) => Some(db.clone()),
            _ => None,
        };
        open.map_or(Ok(()), |db| db.flush().map_err(Fail::failed))
    }

    /// Finishes writing and takes no more.
    pub fn quiesce(&self) -> Result<(), Fail> {
        let result = self.flush();
        *self.slot() = Slot::Quiet;
        result
    }

    /// The folder was restored from a backup: what was open is let go, and the next call opens what
    /// is there now.
    pub fn restore(&self) {
        *self.slot() = Slot::Closed;
    }

    /// The module is being removed: its folder, and the albums in it, go unless the person keeps them.
    pub fn uninstall(&self, remove_data: bool) -> std::io::Result<()> {
        if !remove_data {
            return Ok(());
        }
        *self.slot() = Slot::Quiet;
        match &self.dir {
            Some(d) => match std::fs::remove_dir_all(d) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
                _ => Ok(()),
            },
            None => Ok(()),
        }
    }

    /// An event of the server's: an account that goes takes its albums with it, and so does a
    /// photo library an administrator removes.
    pub fn heard(&self, kind: &str, data: &Value) -> Result<(), Fail> {
        let number = |k: &str| data.get(k).and_then(Value::as_i64).filter(|&n| n > 0);
        if kind == witty::events::USER_DELETED
            && let Some(user) = number("user")
        {
            self.db()?.forget_user(user)?;
            tracing::info!(cat = "library", user, "an account's albums went with it");
        }
        if kind == witty::events::LIBRARY_REMOVED {
            // The library's number is text on the Host API; the albums keep it as a number.
            let library = data.get("library").and_then(Value::as_str).and_then(|l| l.parse::<i64>().ok()).filter(|&n| n > 0);
            if let Some(library) =
                library.filter(|_| data.get("kind").and_then(Value::as_str).is_none_or(|k| k == crate::host::LIBRARY_KIND))
            {
                self.db()?.forget_library(library)?;
                tracing::info!(cat = "library", library, "a library's albums went with it");
            }
        }
        Ok(())
    }
}
