// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! Pictures' own dates. The server doesn't tell a module what a photo's file says of when it was
//! taken, so the module reads the start of each file itself, once, and keeps what it said.

use crate::host::Hosting;
use crate::model::Fail;
use crate::photos::{Entry, Precision, clock_seconds};
use crate::store::Db;
use std::time::{Duration, Instant};

/// The most time one question spends reading files. What is left is read by a later one.
pub const BUDGET: Duration = Duration::from_secs(8);

/// Puts each picture's own date over the one from its name or folder, reading until `until`.
/// Answers how many files it read.
pub async fn settle<H: Hosting + ?Sized>(host: &H, db: &Db, entries: &mut [Entry], until: Instant) -> usize {
    let mut read = 0;
    for e in entries.iter_mut().filter(|e| !e.inside) {
        let said = match db.seen_date(&e.id, e.size) {
            Ok(Some(said)) => said,
            _ if Instant::now() >= until => continue,
            _ => match host.inside_date(e).await {
                Ok(found) => {
                    read += 1;
                    let found = found.unwrap_or_default();
                    if let Err(err) = db.keep_date(&e.id, e.size, &found) {
                        witty::log("debug", "", format!("a picture's date couldn't be kept: {err}"));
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
    read
}

/// How many files are read before a rest, and how long the rest is.
const BATCH: usize = 10;
const REST: Duration = Duration::from_millis(500);

/// Reads every picture not read yet, a few at a time, so dates come right with nobody asking.
/// What is left at `until` is read by the next run.
pub async fn sweep<H: Hosting + ?Sized>(host: &H, db: &Db, library: &str, until: Instant) -> Result<usize, Fail> {
    let (mut read, mut cursor) = (0, None);
    loop {
        let (mut page, next) = host.page(library, cursor).await?;
        for batch in page.chunks_mut(BATCH) {
            let now = settle(host, db, batch, until).await;
            read += now;
            if now > 0 {
                tokio::time::sleep(REST).await;
            }
        }
        match next {
            Some(n) if Instant::now() < until => cursor = Some(n),
            _ => return Ok(read),
        }
    }
}
