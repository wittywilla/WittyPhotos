// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! Pictures' own dates. The server doesn't tell a module what a photo's file says of when it was
//! taken, so the module reads the start of each file itself, once, and keeps what it said.

use crate::host::Hosting;
use crate::photos::{Entry, Precision, clock_seconds};
use crate::store::Db;
use std::time::{Duration, Instant};

/// The most time one question spends reading files. What is left is read by a later one.
pub const BUDGET: Duration = Duration::from_secs(8);

/// Puts each picture's own date over the one from its name or folder, reading until `until`.
pub async fn settle<H: Hosting + ?Sized>(host: &H, db: &Db, entries: &mut [Entry], until: Instant) {
    for e in entries.iter_mut().filter(|e| !e.inside) {
        let said = match db.seen_date(&e.id, e.size) {
            Ok(Some(said)) => said,
            _ if Instant::now() >= until => continue,
            _ => match host.inside_date(e).await {
                Ok(found) => {
                    let found = found.unwrap_or_default();
                    if let Err(err) = db.keep_date(&e.id, e.size, &found) {
                        tracing::debug!(cat = "library", err = %err, "a picture's date couldn't be kept");
                    }
                    found
                }
                Err(_) => continue,
            },
        };
        if let Some(t) = clock_seconds(&said) {
            (e.taken, e.precision, e.inside) = (t, Precision::Day, true);
        }
    }
}
