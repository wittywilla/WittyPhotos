// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The photo map's online map: an administrator's settings (`settings.json`). Without one the map
//! draws the world's outline from the module's own page and asks no one for anything.
//!
//! The server the squares come from is a setting of its own ([`key::SERVER`]), named by
//! `views.map.imageSettings` in `witty.json`: that is how the host lets the map's page load pictures
//! from it, and from nowhere else. The rest of the address is [`key::SQUARES`], because a setting that
//! names a host is a plain web address, which has no `{z}` in it.

use crate::model::MapSource;
use serde_json::Value;
use std::collections::BTreeMap;

/// The settings' keys.
pub mod key {
    /// Whether to use an online map at all.
    pub const ONLINE: &str = "mapOnline";
    /// The server the map's squares come from.
    pub const SERVER: &str = "mapServer";
    /// Where a square is on it.
    pub const SQUARES: &str = "mapSquares";
    /// The credit its provider asks for.
    pub const ATTRIBUTION: &str = "mapAttribution";
}

/// Endings of names that are in a home or office network, not on the internet.
const HOME: &[&str] = &["local", "localhost", "localdomain", "internal", "intranet", "lan", "home", "corp", "private"];

/// An https address of a server on the internet, by its name: the same rule the host has for the
/// addresses a view may load pictures from. A path may follow; a query may not.
pub fn valid_map_server(v: &str) -> bool {
    let Some(rest) = v.strip_prefix("https://") else { return false };
    let (host, path) = rest.split_once('/').unwrap_or((rest, ""));
    let (name, port) = host.split_once(':').unwrap_or((host, "443"));
    let label = |l: &str| {
        !l.is_empty()
            && l.len() <= 63
            && !l.starts_with('-')
            && !l.ends_with('-')
            && l.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
    };
    let last = name.rsplit('.').next().unwrap_or_default().to_ascii_lowercase();
    v.len() < 300
        && port.parse::<u16>().is_ok_and(|p| p > 0)
        && name.contains('.')
        && name.split('.').all(label)
        // A browser reads a name that ends in a number as an address.
        && !last.starts_with(|c: char| c.is_ascii_digit())
        && !HOME.contains(&last.as_str())
        && !name.to_ascii_lowercase().ends_with(".home.arpa")
        && path.bytes().all(|b| b.is_ascii_alphanumeric() || b"-._~/%@+".contains(&b))
}

/// Where a square is on the server: a path with `{z}`, `{x}` and `{y}` in it.
pub fn valid_map_squares(v: &str) -> bool {
    v.starts_with('/')
        && !v.starts_with("//")
        && v.len() < 400
        && ["{z}", "{x}", "{y}"].iter().all(|p| v.contains(p))
        && !v.contains(['"', '\'', '<', '>', '\\', '#'])
        && !v.contains(char::is_whitespace)
}

/// One line of plain text, up to 200 characters.
pub fn valid_map_credit(v: &str) -> bool {
    v.len() <= 200 && !v.contains(['<', '>', '\r', '\n'])
}

/// Reads the settings: nothing while the online map is off or its address isn't one of map squares
/// over https. A credit that isn't plain text is left out.
pub fn online_map(settings: &BTreeMap<String, Value>) -> MapSource {
    let on = settings.get(key::ONLINE).and_then(Value::as_bool).unwrap_or(false);
    let text = |k: &str| settings.get(k).and_then(Value::as_str).unwrap_or("").trim().to_owned();
    let (server, squares, credit) = (text(key::SERVER), text(key::SQUARES), text(key::ATTRIBUTION));
    if !on || !valid_map_server(&server) || !valid_map_squares(&squares) {
        return MapSource::default();
    }
    let tiles = format!("{}{squares}", server.trim_end_matches('/'));
    MapSource { tiles, attribution: if valid_map_credit(&credit) { credit } else { String::new() } }
}
