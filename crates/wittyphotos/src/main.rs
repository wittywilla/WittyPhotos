// SPDX-License-Identifier: AGPL-3.0-or-later
//
// WittyPhotos - Photo libraries: what a photo says about itself, including RAW files, without decoding it.
// Copyright (C) 2026 WittyWilla and contributors
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU Affero General Public License as published
// by the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the
// GNU Affero General Public License for more details.
//
// You should have received a copy of the GNU Affero General Public License
// along with this program. If not, see <https://www.gnu.org/licenses/>.

//! WittyPhotos, a module for WittyMediaServer (module API 7): what a photo says about itself for
//! the server's scans (EXIF, picture sizes, RAW files), the albums and the map, kept in its own
//! database, and the sources of its pages. What a person may see is always asked of the server as
//! that person.

mod albums;
mod dates;
mod host;
mod map;
mod model;
mod pages;
mod photos;
mod routes;
mod scan;
mod sources;
mod state;
#[cfg(test)]
mod tests;

// Reading, the data model and its storage are the core crate's; the module is what stands between it and the server.
#[cfg(test)]
pub(crate) use witty_photo_meta::names;
pub(crate) use witty_photo_meta::store;

use host::{CxHost, Hosting};
use pages::Pages;
use routes::App;
use scan::CxFiles;
use std::sync::Arc;
use std::time::{Duration, Instant};
use witty::{
    Answer, Cx, Module, Problem, events,
    module::{BackupPrepared, CommandRequest, Describe, Described, Event, Identified, Identify, SourceAnswer, SourceRequest, Uninstall},
};

/// An account was deleted, or a library removed: what the module kept of it goes too.
async fn forget(app: Arc<App>, event: Event) -> Result<(), Problem> {
    if event.r#type == events::LIBRARY_REMOVED
        && let Some(library) = event.data.get("library").and_then(|v| v.as_str())
    {
        app.recent.forget_library(library);
    }
    Ok(app.state.heard(&event.r#type, &event.data)?)
}

/// A scan finished: what was read of the library is read again.
async fn scan_finished(app: Arc<App>, event: Event) -> Result<(), Problem> {
    if let Some(library) = event.data.get("library").and_then(|v| v.as_str()) {
        app.recent.forget_library(library);
    }
    Ok(())
}

/// Reads the dates of pictures not read yet, in every photo library.
async fn read_dates(app: Arc<App>, cx: Cx) -> Result<(), Problem> {
    let until = Instant::now() + Duration::from_secs(9 * 60);
    let db = app.state.db()?;
    let host = CxHost(&cx);
    for library in host.photo_libraries().await? {
        if dates::sweep(&host, &db, &library, until).await? > 0 {
            app.recent.forget_library(&library);
        }
    }
    Ok(())
}

/// Answers a source for the person who asked.
async fn source(app: Arc<App>, cx: Cx, name: &'static str, req: SourceRequest) -> Result<SourceAnswer, Problem> {
    let who = routes::who(&cx).ok();
    let db = app.state.db()?;
    Ok(sources::answer(&db, &CxHost(&cx), who.as_ref(), name, &req).await?)
}

/// Runs a page's command for the person who pressed it.
async fn command(app: Arc<App>, cx: Cx, name: &'static str, req: CommandRequest) -> Result<Answer, Problem> {
    let who = routes::who(&cx)?;
    let db = app.state.db()?;
    let pages = Pages { db: &db, host: &CxHost(&cx), who: &who, recent: &app.recent };
    Ok(sources::run(&pages, name, &req).await?)
}

/// The module is being removed.
async fn uninstall(app: Arc<App>, u: Uninstall) -> Result<(), Problem> {
    app.state.uninstall(u.remove_data).map_err(|e| Problem::new(500, "PHOTOS500", "WittyPhotos couldn't remove its data", e.to_string()))
}

// One thread is enough for work that is mostly waiting, and it keeps the module small.
#[tokio::main(flavor = "current_thread")]
async fn main() -> std::process::ExitCode {
    let app = Arc::new(App::new(state::State::new(witty::data())));
    // Each handler holds the app, and hands a copy to every call.
    let [c, d, e, f, g, h, i, j] = std::array::from_fn::<Arc<App>, 8, _>(|_| app.clone());
    let mut module = Module::new();
    for name in sources::SOURCES {
        let app = app.clone();
        module = module.source(name.strip_prefix("wittyphotos.").unwrap_or(name), move |cx, r| source(app.clone(), cx, name, r));
    }
    for name in sources::COMMANDS {
        let app = app.clone();
        module = module.command(name, move |cx, r| command(app.clone(), cx, name, r));
    }
    module
        .routes(routes::router(app.clone()))
        .job("dates", move |cx, _| read_dates(j.clone(), cx))
        .identify(|_, r: Identify| async move { Ok::<Identified, Problem>(scan::identify(&r)) })
        .describe(|cx, r: Describe| async move {
            let files = CxFiles { cx: &cx, as_module: true };
            Ok::<Described, Problem>(scan::describe(&files, &r).await?)
        })
        .event(events::USER_DELETED, move |_, ev| forget(c.clone(), ev))
        .event(events::LIBRARY_REMOVED, move |_, ev| forget(i.clone(), ev))
        .event(events::LIBRARY_SCAN_FINISHED, move |_, ev| scan_finished(d.clone(), ev))
        .backup(move |_| {
            let app = e.clone();
            async move { Ok(app.state.flush().map(|()| BackupPrepared::default())?) }
        })
        .quiesce(move |_| {
            let app = f.clone();
            async move { Ok(app.state.quiesce()?) }
        })
        .restore(move |_| {
            let app = g.clone();
            async move {
                app.state.restore();
                Ok(())
            }
        })
        .uninstall(move |_, u| uninstall(h.clone(), u))
        .run()
        .await
}
