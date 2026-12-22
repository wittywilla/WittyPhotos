// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! Who is asking, what the routes answer, and how they refuse.

use serde::{Deserialize, Serialize};
use witty::{
    Problem,
    web::{IntoResponse, Response},
};

/// Who is asking, as the server said.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Who {
    /// The account's number.
    pub id: String,
    /// Its name.
    pub name: String,
    /// An administrator.
    pub admin: bool,
    /// The kind of profile: `adult`, `kids` or `guest`. Empty when the account has none.
    pub kind: String,
    /// The profile has limits set (age, libraries, screen time).
    pub limited: bool,
}

impl Who {
    /// The profile is held back in some way. A kind that isn't a grown-up's counts, whatever limits it has.
    pub fn restricted(&self) -> bool {
        !self.admin && (self.limited || !(self.kind == "adult" || self.kind.is_empty()))
    }

    /// Whether the person may see where pictures were taken, by the administrator's setting. A value this
    /// version doesn't know is the narrowest one.
    pub fn sees_places(&self, setting: Option<&str>) -> bool {
        match setting {
            Some("everyone") => true,
            None | Some("unrestricted") => !self.restricted(),
            Some(_) => self.admin,
        }
    }

    /// Albums are for grown-up accounts. Kids and Guests can look at shared ones.
    pub fn can_post(&self) -> bool {
        self.admin || self.kind == "adult" || self.kind.is_empty()
    }
}

/// A refusal: the status, and the words for the person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail {
    /// The HTTP status.
    pub status: u16,
    /// A code for programs: a module's own, or what a caller acts on.
    pub code: &'static str,
    /// What to tell the person.
    pub message: String,
}

impl Fail {
    /// A refusal.
    pub fn new(status: u16, code: &'static str, message: impl Into<String>) -> Self {
        Self { status, code, message: message.into() }
    }

    /// Nothing there, or nothing the person may see.
    pub fn not_found() -> Self {
        Self::new(404, "PHOTOS404", "not found")
    }

    /// The request can't be done as it is written.
    pub fn bad(message: impl Into<String>) -> Self {
        Self::new(400, "PHOTOS400", message)
    }

    /// The server or the database failed. What it was is logged, not told.
    pub fn failed(what: impl std::fmt::Display) -> Self {
        tracing::warn!(cat = "library", err = %what, "a call failed");
        Self::new(500, "PHOTOS500", "WittyPhotos couldn't do that just now")
    }

    /// What the host said about a call it refused or failed: nothing found, or not for this person, is
    /// nothing found.
    pub fn from_host(p: &Problem) -> Self {
        if p.status == 404 || p.status == 403 { Self::not_found() } else { Self::failed(p) }
    }
}

impl From<Fail> for Problem {
    fn from(f: Fail) -> Self {
        Problem::new(f.status, f.code, &f.message, "")
    }
}

impl From<crate::store::Error> for Fail {
    fn from(e: crate::store::Error) -> Self {
        match e {
            crate::store::Error::NotFound => Self::not_found(),
            e => Self::failed(e),
        }
    }
}

impl IntoResponse for Fail {
    fn into_response(self) -> Response {
        // A problem in the host's own shape, with `error` too: what the apps read from this module's
        // routes since before there was a problem shape.
        let body = serde_json::json!({
            "title": self.message,
            "status": self.status,
            "detail": self.message,
            "code": self.code,
            "error": self.message,
        });
        let status = witty::web::StatusCode::from_u16(self.status).unwrap_or(witty::web::StatusCode::INTERNAL_SERVER_ERROR);
        let headers = [(witty::web::header::CONTENT_TYPE, "application/problem+json"), (witty::web::header::CACHE_CONTROL, "no-store")];
        (status, headers, body.to_string()).into_response()
    }
}

/// An album as the apps are given it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Album {
    /// Its number.
    pub id: i64,
    /// The photo library it is in.
    pub library_id: String,
    /// The account that made it.
    pub owner_id: String,
    /// That account's name, when known.
    pub owner: String,
    /// Its name.
    pub name: String,
    /// What it says about itself.
    pub description: String,
    /// Every account that can open the library sees it.
    pub shared: bool,
    /// How many of its pictures this person may see.
    pub count: usize,
    /// The cover, a picture this person may see, or empty.
    pub cover_id: String,
    /// The server's picture id of the cover's upright picture, for the sources. Not sent by the routes.
    #[serde(skip)]
    pub cover_poster: Option<String>,
    /// When it was made, in Unix seconds.
    pub created_at: i64,
    /// When it last changed, in Unix seconds.
    pub updated_at: i64,
}

/// Where the map's squares come from, and the credit its provider asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MapSource {
    /// The address of the squares, or empty for no online map.
    pub tiles: String,
    /// The credit to show.
    pub attribution: String,
}
