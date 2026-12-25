// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The timeline of a library ([`witty_photo_meta::timeline`]), and how a picture of it is read from an item of the
//! server's.

use jiff::tz::TimeZone;
use serde_json::Value;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use witty::host::Item;
pub use witty_photo_meta::clock::clock_seconds;
#[cfg(test)]
pub use witty_photo_meta::clock::year_month;
use witty_photo_meta::names::is_motion_name;
pub use witty_photo_meta::timeline::*;
pub use witty_photo_meta::when::{self, Precision};

/// Which of an item's fields the module wrote, with and without the module's name before it.
fn field<'a>(item: &'a Item, name: &str) -> Option<&'a Value> {
    item.fields.get(&format!("wittyphotos.{name}")).or_else(|| item.fields.get(name))
}

fn number(item: &Item, name: &str) -> Option<f64> {
    field(item, name).and_then(Value::as_f64)
}

fn text(item: &Item, name: &str) -> String {
    field(item, name).and_then(Value::as_str).unwrap_or_default().to_owned()
}

/// The clock's time at a moment, as seconds, the way every date here is kept: a picture from the evening stays on that
/// day. The server reads a camera's clock in the zone of the computer both run on, so that zone gives it back.
fn clock_of(t: witty::Timestamp, zone: &TimeZone) -> i64 {
    t.as_second() + i64::from(zone.to_offset(t).seconds())
}

/// Reads what the server says of an item. None for one without an id the module can keep.
pub fn entry_of(item: &Item) -> Option<Entry> {
    let id = crate::albums::host_id(&item.id)?.to_owned();
    let library = crate::albums::host_id(&item.library)?.to_owned();
    let file = item.files.first();
    let name = file.map_or("", |f| f.name.as_str());
    let (in_name, file_name) = name.rsplit_once(['/', '\\']).unwrap_or(("", name));
    let folder = file.and_then(|f| f.folder.as_deref()).filter(|f| !f.is_empty()).unwrap_or(in_name);
    let video = item.kind == "video" || file.and_then(|f| f.mime.as_deref()).is_some_and(|m| m.starts_with("video/"));
    // What the module read itself first: it is the camera's own clock.
    let said = clock_seconds(&text(item, "taken"))
        .or_else(|| number(item, "takenUnix").map(|n| n as i64))
        .or_else(|| item.detail.as_ref().and_then(|d| d.taken).map(|t| clock_of(t, &TimeZone::system())));
    let inside = said.is_some();
    // The day the server added it is no date of the picture's.
    let (taken, precision) = said.map_or_else(
        || when::outside(file_name, folder, file.and_then(|f| f.modified).map(|t| clock_of(t, &TimeZone::system()))),
        |t| (t, Precision::Day),
    );
    let (lat, lon) = match (number(item, "latitude"), number(item, "longitude")) {
        (Some(a), Some(o)) if a.abs() <= 90.0 && o.abs() <= 180.0 => (Some(a), Some(o)),
        _ => (None, None),
    };
    let live = !video && item.files.iter().skip(1).any(|f| is_motion_name(&f.name));
    Some(Entry {
        id,
        library,
        title: item.title.clone(),
        video,
        live,
        taken,
        precision,
        inside,
        width: number(item, "width").unwrap_or(0.0) as u32,
        height: number(item, "height").unwrap_or(0.0) as u32,
        raw: witty_photo_meta::is_raw(name),
        folder: folder.to_owned(),
        file_name: file_name.to_owned(),
        size: file.map_or(0, |f| f.size),
        make: text(item, "make"),
        model: text(item, "model"),
        lens: text(item, "lens"),
        exposure: text(item, "exposure"),
        f_number: number(item, "fNumber").unwrap_or(0.0),
        iso: number(item, "iso").unwrap_or(0.0),
        focal_mm: number(item, "focalMm").unwrap_or(0.0),
        lat,
        lon,
        alt: number(item, "altitude").unwrap_or(0.0),
    })
}

/// How long what was read of a library stays good.
pub const FRESH: Duration = Duration::from_secs(30);

/// The same for a profile that is held back, whose limits may have just been set.
pub const FRESH_RESTRICTED: Duration = Duration::from_secs(3);

/// How long a person may be answered from what was read before.
pub fn fresh_for(who: &crate::model::Who) -> Duration {
    if who.restricted() { FRESH_RESTRICTED } else { FRESH }
}

/// How many libraries (for each person) are kept at once. With [`MOST_PICTURES`] of
/// [`BYTES_PER_PICTURE`] and [`MOST_ID_BYTES`], two cost at most 20 MB and the names of their folders;
/// on a server, whose ids are short, about 14 MB.
const KEPT: usize = 2;

/// One library read for one person: (person, library, when, what).
type Kept = (String, String, Instant, Arc<Catalogue>);

/// What was read of libraries lately, so a page that asks many questions reads each only once.
#[derive(Default)]
pub struct Recent {
    kept: Mutex<Vec<Kept>>,
    /// One library is read at a time, so reading never costs more than one more catalogue.
    reading: tokio::sync::Mutex<()>,
}

impl Recent {
    /// What was read of a library for a person, if it is still good.
    pub fn get(&self, person: &str, library: &str, fresh: Duration) -> Option<Arc<Catalogue>> {
        let mut kept = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.retain(|k| k.2.elapsed() < FRESH);
        kept.iter().find(|k| k.0 == person && k.1 == library && k.2.elapsed() < fresh).map(|k| k.3.clone())
    }

    /// Waits for a turn to read a library. Hold it while reading, and the least recent library
    /// kept is let go first when the cache is full, so the memory stays within its budget.
    pub async fn turn(&self) -> tokio::sync::MutexGuard<'_, ()> {
        let g = self.reading.lock().await;
        let mut kept = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.retain(|k| k.2.elapsed() < FRESH);
        while kept.len() >= KEPT {
            kept.remove(0);
        }
        g
    }

    /// Keeps what was read.
    pub fn put(&self, person: &str, library: &str, c: Arc<Catalogue>) {
        let mut kept = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.retain(|k| !(k.0 == person && k.1 == library) && k.2.elapsed() < FRESH);
        witty::log("debug", "", format!("library {library} is kept, {} bytes", c.bytes()));
        kept.push((person.to_owned(), library.to_owned(), Instant::now(), c));
        while kept.len() > KEPT {
            kept.remove(0);
        }
    }

    /// A scan finished: what was read of the library is out of date.
    pub fn forget_library(&self, library: &str) {
        self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner).retain(|k| k.1 != library);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_evening_picture_stays_on_its_day() {
        let t: witty::Timestamp = "2025-10-15T02:30:00Z".parse().unwrap();
        let zone = TimeZone::fixed(jiff::tz::offset(-5));
        assert_eq!(Some(clock_of(t, &zone)), clock_seconds("2025-10-14T21:30:00"));
    }
}
