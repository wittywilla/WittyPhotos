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

/// Empty (no online map), or an https address of map squares.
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
