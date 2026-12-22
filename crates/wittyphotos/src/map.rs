// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The photo map's online map: an administrator's settings (`settings.json`). Without one the map
//! draws the world's outline from the server and asks no one for anything.

use crate::model::MapSource;
use serde_json::Value;
use std::collections::BTreeMap;

/// The settings' keys.
pub mod key {
    /// Whether to use an online map at all.
    pub const ONLINE: &str = "mapOnline";
    /// The address of the map's squares.
    pub const TILES: &str = "mapTiles";
    /// The credit its provider asks for.
    pub const ATTRIBUTION: &str = "mapAttribution";
}

/// The map providers' origins the map view may load squares from: `views.map.images` in
/// `witty.json`, which a test keeps equal to this list. A page of a view can't load a picture from
/// anywhere else, so an address of any other host can't be an online map.
pub const TILE_ORIGINS: &[&str] = &[
    "https://tile.openstreetmap.org",
    "https://a.basemaps.cartocdn.com",
    "https://b.basemaps.cartocdn.com",
    "https://c.basemaps.cartocdn.com",
    "https://tiles.stadiamaps.com",
    "https://tile.thunderforest.com",
    "https://server.arcgisonline.com",
];

/// Whether the address of map squares is on one of the listed origins. `{s}` in the host stands
/// for a, b or c, as providers that share the work between servers write it.
fn listed(v: &str) -> bool {
    let Some(rest) = v.strip_prefix("https://") else { return false };
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    if host.contains('{') && !host.starts_with("{s}.") || host.matches('{').count() > 1 {
        return false;
    }
    let hosts: Vec<String> =
        if host.starts_with("{s}.") { ["a", "b", "c"].map(|s| host.replacen("{s}", s, 1)).to_vec() } else { vec![host.to_owned()] };
    hosts.iter().all(|h| TILE_ORIGINS.iter().any(|o| o.strip_prefix("https://") == Some(h.as_str())))
}

/// Empty (no online map), or an https address of map squares on one of the listed providers.
pub fn valid_map_tiles(v: &str) -> bool {
    if v.is_empty() {
        return true;
    }
    v.starts_with("https://")
        && v.contains("{z}")
        && v.contains("{x}")
        && v.contains("{y}")
        && v.len() < 400
        && !v.contains(['"', '\'', '<', '>', ' '])
        && listed(v)
}

/// One line of plain text, up to 200 characters.
pub fn valid_map_credit(v: &str) -> bool {
    v.len() <= 200 && !v.contains(['<', '>', '\r', '\n'])
}

/// Reads the settings: nothing while the online map is off or its address isn't one of map squares
/// over https. A credit that isn't plain text is left out.
pub fn online_map(settings: &BTreeMap<String, Value>) -> MapSource {
    let on = settings.get(key::ONLINE).and_then(Value::as_bool).unwrap_or(false);
    let text = |k: &str| settings.get(k).and_then(Value::as_str).unwrap_or("").to_owned();
    let tiles = text(key::TILES).trim().to_owned();
    let credit = text(key::ATTRIBUTION);
    if !on || tiles.is_empty() || !valid_map_tiles(&tiles) {
        return MapSource::default();
    }
    let attribution = if valid_map_credit(&credit) { credit.trim().to_owned() } else { String::new() };
    MapSource { tiles, attribution }
}
