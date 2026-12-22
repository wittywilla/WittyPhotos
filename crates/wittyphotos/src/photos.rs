// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What the pages of WittyPhotos ask of a library: its pictures by month, its folders, the places on
//! its map, one picture's details. The module has no copy of the server's pictures. It reads a
//! library through the Host API as the person looking, keeps what the timeline needs of each
//! picture (a few bytes) for a short while, and answers from that. What the person may not see is
//! never in it, because the server never lists it.

use crate::names::{date_from_name, is_motion_name};
use serde::Serialize;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use witty::host::Item;

/// The pictures of a library the module will look at: more is cut off, and said so.
pub const MOST_PICTURES: usize = 200_000;

/// The most room the ids of a library may take, in bytes: 25 each for [`MOST_PICTURES`]. A host with
/// longer ids gets fewer pictures instead of a module over its memory limit.
pub const MOST_ID_BYTES: usize = 5_000_000;

/// How long what was read of a library stays good.
pub const FRESH: Duration = Duration::from_secs(30);

/// How many libraries (for each person) are kept at once. With [`MOST_PICTURES`] of
/// [`BYTES_PER_PICTURE`] and [`MOST_ID_BYTES`], two cost at most 20 MB and the names of their folders;
/// on a server, whose ids are short, about 14 MB.
const KEPT: usize = 2;

/// What the timeline keeps of one picture, in bytes.
pub const BYTES_PER_PICTURE: usize = std::mem::size_of::<Slim>();

/// The most distinct folders of a library told apart: pictures of more are put under "Other folders".
pub const MOST_FOLDERS: usize = 20_000;

/// The most one page of the timeline may hold.
pub const MOST_PER_PAGE: usize = 500;

/// The most groups the map answers at once.
pub const MOST_GROUPS: usize = 300;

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

/// Seconds since 1970 of a clock reading, as if the clock were UTC: "2019-07-04T15:30:00". Every
/// picture is placed by the clock on its camera, so a morning is a morning wherever it is read.
pub fn clock_seconds(clock: &str) -> Option<i64> {
    let b = clock.as_bytes();
    let n = |from: usize, len: usize| clock.get(from..from + len)?.parse::<i64>().ok();
    if b.len() < 19 || b[4] != b'-' || b[7] != b'-' || (b[10] != b'T' && b[10] != b' ') {
        return None;
    }
    let (y, m, d, hh, mm, ss) = (n(0, 4)?, n(5, 2)?, n(8, 2)?, n(11, 2)?, n(14, 2)?, n(17, 2)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    let y = y - i64::from(m <= 2);
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    Some((era * 146_097 + doe - 719_468) * 86_400 + hh * 3600 + mm * 60 + ss)
}

/// Year and month of seconds from [`clock_seconds`], as 201907. 0 for a picture with no date.
pub fn year_month(t: i64) -> i64 {
    if t <= 0 {
        return 0;
    }
    let z = t.div_euclid(86_400) + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    y * 100 + m
}

/// What the module reads of one picture.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entry {
    /// The item's id.
    pub id: String,
    /// The library it is in.
    pub library: String,
    /// Its title.
    pub title: String,
    /// A video, not a picture.
    pub video: bool,
    /// A picture with a short clip beside it (a live photo).
    pub live: bool,
    /// Seconds from [`clock_seconds`]; 0 when nothing says when.
    pub taken: i64,
    /// Its width, 0 when unknown.
    pub width: u32,
    /// Its height, 0 when unknown.
    pub height: u32,
    /// A camera RAW file.
    pub raw: bool,
    /// The folder of its first file in the library, "" for the top.
    pub folder: String,
    /// The name of its first file.
    pub file_name: String,
    /// The size of its first file.
    pub size: i64,
    /// The camera's maker.
    pub make: String,
    /// The camera's model.
    pub model: String,
    /// The lens.
    pub lens: String,
    /// The shutter time.
    pub exposure: String,
    /// The f-number, 0 when unknown.
    pub f_number: f64,
    /// The film speed, 0 when unknown.
    pub iso: f64,
    /// The focal length in millimetres, 0 when unknown.
    pub focal_mm: f64,
    /// Where it was taken: degrees north.
    pub lat: Option<f64>,
    /// Where it was taken: degrees east.
    pub lon: Option<f64>,
    /// Metres above the sea.
    pub alt: f64,
}

/// Reads what the server says of an item. None for one without an id the module can keep.
pub fn entry_of(item: &Item) -> Option<Entry> {
    let id = crate::albums::host_id(&item.id)?.to_owned();
    let library = crate::albums::host_id(&item.library)?.to_owned();
    let taken = clock_seconds(&text(item, "taken"))
        .or_else(|| number(item, "takenUnix").map(|n| n as i64))
        .or_else(|| {
            let name = item.files.first()?.name.rsplit(['/', '\\']).next()?;
            clock_seconds(&date_from_name(name)?)
        })
        .or_else(|| item.added.map(|t| t.as_second()))
        .unwrap_or(0);
    let file = item.files.first();
    let name = file.map_or("", |f| f.name.as_str());
    let (folder, file_name) = name.rsplit_once(['/', '\\']).unwrap_or(("", name));
    let video = item.kind == "video" || file.and_then(|f| f.mime.as_deref()).is_some_and(|m| m.starts_with("video/"));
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

/// A picture as the timeline and the map are given it.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Photo {
    /// The item's id.
    pub id: String,
    /// Its title.
    pub title: String,
    /// `photo` or `video`.
    pub kind: &'static str,
    /// When it was taken: seconds, as if the camera's clock were UTC. 0 when unknown.
    pub taken_at: i64,
    /// Its width, 0 when unknown.
    pub width: u32,
    /// Its height, 0 when unknown.
    pub height: u32,
    /// A camera RAW file.
    pub raw: bool,
    /// Kept under the heart by this person.
    pub favorite: bool,
}

/// Everything about one picture, for its details.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    /// The picture as the grids have it.
    #[serde(flatten)]
    pub photo: Photo,
    /// The name of its file.
    pub file_name: String,
    /// The folder in the library, "" for the top.
    pub folder: String,
    /// The file's size in bytes.
    pub size_bytes: i64,
    /// The camera's maker.
    pub make: String,
    /// The camera's model.
    pub model: String,
    /// The lens.
    pub lens: String,
    /// The shutter time.
    pub exposure: String,
    /// The f-number, 0 when unknown.
    pub f_number: f64,
    /// The film speed, 0 when unknown.
    pub iso: f64,
    /// The focal length in millimetres, 0 when unknown.
    pub focal_mm: f64,
    /// Degrees north, when it says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lat: Option<f64>,
    /// Degrees east, when it says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lon: Option<f64>,
    /// Metres above the sea.
    pub alt: f64,
    /// A live photo: the clip beside it plays when asked.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub live: bool,
}

impl Entry {
    /// For a grid.
    pub fn photo(&self, favorite: bool) -> Photo {
        Photo {
            id: self.id.clone(),
            title: self.title.clone(),
            kind: if self.video { "video" } else { "photo" },
            taken_at: self.taken,
            width: self.width,
            height: self.height,
            raw: self.raw,
            favorite,
        }
    }

    /// For the details panel.
    pub fn detail(&self, favorite: bool) -> Detail {
        Detail {
            photo: self.photo(favorite),
            file_name: self.file_name.clone(),
            folder: self.folder.clone(),
            size_bytes: self.size,
            make: self.make.clone(),
            model: self.model.clone(),
            lens: self.lens.clone(),
            exposure: self.exposure.clone(),
            f_number: self.f_number,
            iso: self.iso,
            focal_mm: self.focal_mm,
            lat: self.lat,
            lon: self.lon,
            alt: self.alt,
            live: self.live,
        }
    }

    /// Whether the words are in its name, folder or camera: every word, in any of them.
    pub fn matches(&self, words: &[String]) -> bool {
        let hay = format!("{} {} {} {} {} {}", self.title, self.file_name, self.folder, self.make, self.model, self.lens).to_lowercase();
        words.iter().all(|w| hay.contains(w.as_str()))
    }
}

/// The words of a search, lower case.
pub fn words(q: &str) -> Vec<String> {
    q.split_whitespace().take(8).map(str::to_lowercase).collect()
}

const VIDEO: u8 = 1;
const PLACED: u8 = 2;

const OTHER_FOLDERS: &str = "Other folders";

/// What the timeline keeps of a picture.
#[derive(Debug, Clone, Copy)]
struct Slim {
    /// Where its id starts in [`Catalogue::ids`], and how long it is.
    id: u32,
    len: u8,
    folder: u16,
    flags: u8,
    taken: i64,
    lat: f32,
    lon: f32,
}

fn id_in<'a>(ids: &'a str, p: &Slim) -> &'a str {
    &ids[p.id as usize..p.id as usize + usize::from(p.len)]
}

/// A library as the person sees it, newest first.
#[derive(Debug, Default)]
pub struct Catalogue {
    pics: Vec<Slim>,
    /// Every picture's id, one after the other: a few bytes each, and no allocation of its own.
    ids: String,
    folders: Vec<String>,
}

/// Builds a [`Catalogue`] from pages of what the server says.
#[derive(Default)]
pub struct Builder {
    pics: Vec<Slim>,
    ids: String,
    folders: Vec<String>,
    at: HashMap<String, u16>,
    cut: bool,
}

impl Builder {
    /// Whether more pictures would be too many.
    pub fn full(&self) -> bool {
        self.pics.len() >= MOST_PICTURES || self.ids.len() >= MOST_ID_BYTES
    }

    /// Adds a picture.
    pub fn add(&mut self, e: &Entry) {
        if self.full() {
            self.cut = true;
            return;
        }
        // Ids are at most 200 characters (`host_id`), so both fit; one that didn't is left out, and said so.
        let (Ok(id), Ok(len)) = (u32::try_from(self.ids.len()), u8::try_from(e.id.len())) else {
            self.cut = true;
            return;
        };
        self.ids.push_str(&e.id);
        let folder = match self.at.get(&e.folder) {
            Some(&i) => i,
            None if self.folders.len() < MOST_FOLDERS => {
                let i = self.folders.len() as u16;
                self.folders.push(e.folder.clone());
                self.at.insert(e.folder.clone(), i);
                i
            }
            None => match self.at.get(OTHER_FOLDERS) {
                Some(&i) => i,
                None => {
                    let i = self.folders.len() as u16;
                    self.folders.push(OTHER_FOLDERS.to_owned());
                    self.at.insert(OTHER_FOLDERS.to_owned(), i);
                    i
                }
            },
        };
        let (lat, lon, placed) = match (e.lat, e.lon) {
            (Some(a), Some(o)) => (a as f32, o as f32, PLACED),
            _ => (0.0, 0.0, 0),
        };
        self.pics.push(Slim { id, len, taken: e.taken, folder, lat, lon, flags: placed | if e.video { VIDEO } else { 0 } });
    }

    /// The library, newest first. A picture with no date comes last.
    pub fn finish(mut self) -> Catalogue {
        self.pics.shrink_to_fit();
        self.ids.shrink_to_fit();
        self.folders.shrink_to_fit();
        // Taken at the same moment: the later id first (a longer number is a later one).
        let ids = &self.ids;
        let key = |p: &Slim| (p.taken > 0, p.taken, p.len, id_in(ids, p));
        self.pics.sort_unstable_by(|a, b| key(b).cmp(&key(a)));
        if self.cut {
            tracing::warn!(cat = "library", most = MOST_PICTURES, "a library has more pictures than the timeline reads");
        }
        Catalogue { pics: self.pics, ids: self.ids, folders: self.folders }
    }
}

/// Which pictures of a library a question is about.
#[derive(Debug, Default, Clone)]
pub struct Filter {
    /// Only these pictures (an album's, the favourites).
    pub only: Option<HashSet<String>>,
    /// Only this folder, "" for the top one.
    pub folder: Option<String>,
    /// Only this month, 0 for those with no date.
    pub month: Option<i64>,
    /// Only what is inside this box.
    pub bbox: Option<BBox>,
}

/// A box on the map: west > east crosses the date line.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BBox {
    /// Degrees north of the bottom edge.
    pub south: f64,
    /// Degrees east of the left edge.
    pub west: f64,
    /// Degrees north of the top edge.
    pub north: f64,
    /// Degrees east of the right edge.
    pub east: f64,
}

impl BBox {
    /// Reads "south,west,north,east".
    pub fn parse(s: &str) -> Option<Self> {
        let n: Vec<f64> = s.split(',').map(|p| p.trim().parse::<f64>()).collect::<Result<_, _>>().ok()?;
        let [south, west, north, east] = n[..] else { return None };
        let ok = |v: f64, m: f64| v.is_finite() && v.abs() <= m;
        (ok(south, 90.0) && ok(north, 90.0) && ok(west, 180.0) && ok(east, 180.0) && south <= north).then_some(Self {
            south,
            west,
            north,
            east,
        })
    }

    fn holds(&self, lat: f64, lon: f64) -> bool {
        let across = if self.west <= self.east { lon >= self.west && lon <= self.east } else { lon >= self.west || lon <= self.east };
        lat >= self.south && lat <= self.north && across
    }
}

impl Catalogue {
    /// A picture's id.
    fn id(&self, p: &Slim) -> &str {
        id_in(&self.ids, p)
    }

    /// What it costs in memory, in bytes: the pictures at their capacity, their ids, and the folder names.
    pub fn bytes(&self) -> usize {
        self.pics.capacity() * BYTES_PER_PICTURE
            + self.ids.capacity()
            + self.folders.capacity() * std::mem::size_of::<String>()
            + self.folders.iter().map(String::capacity).sum::<usize>()
    }

    fn pick<'a>(&'a self, f: &'a Filter) -> impl Iterator<Item = &'a Slim> + 'a {
        let folder = f.folder.as_ref().map(|name| self.folders.iter().position(|x| x == name).map(|i| i as u32));
        self.pics.iter().filter(move |p| {
            f.only.as_ref().is_none_or(|s| s.contains(self.id(p)))
                && folder.is_none_or(|i| i == Some(u32::from(p.folder)))
                && f.month.is_none_or(|m| year_month(p.taken) == m)
                && f.bbox.is_none_or(|b| p.flags & PLACED != 0 && b.holds(deg(p.lat), deg(p.lon)))
        })
    }

    /// The months with pictures, newest first, and how many each has. Pictures with no date are month 0.
    pub fn months(&self, f: &Filter) -> Vec<(i64, usize)> {
        let mut out: Vec<(i64, usize)> = vec![];
        for p in self.pick(f) {
            let m = year_month(p.taken);
            match out.last_mut() {
                Some((last, n)) if *last == m => *n += 1,
                _ => out.push((m, 1)),
            }
        }
        out
    }

    /// A page of ids, newest first, starting `from` pictures in; and where the next starts.
    pub fn page(&self, f: &Filter, from: usize, limit: usize) -> (Vec<String>, Option<usize>) {
        let limit = limit.clamp(1, MOST_PER_PAGE);
        let mut it = self.pick(f).skip(from);
        let ids: Vec<String> = it.by_ref().take(limit).map(|p| self.id(p).to_owned()).collect();
        let more = it.next().is_some();
        let next = more.then_some(from + ids.len());
        (ids, next)
    }

    /// The folders, with how many pictures each holds and the newest as its cover. A folder with
    /// none of the filter's pictures is left out.
    pub fn folders(&self, f: &Filter) -> Vec<FolderRow> {
        let mut rows: Vec<Option<FolderRow>> = vec![None; self.folders.len()];
        for p in self.pick(f) {
            let r = rows[p.folder as usize].get_or_insert_with(|| FolderRow {
                folder: self.folders[p.folder as usize].clone(),
                count: 0,
                cover_id: self.id(p).to_owned(),
            });
            r.count += 1;
        }
        let mut out: Vec<FolderRow> = rows.into_iter().flatten().collect();
        out.sort_by_key(|f| f.folder.to_lowercase());
        out
    }

    /// Where the pictures with a place are: the box around all of them.
    pub fn bounds(&self, f: &Filter) -> Option<Bounds> {
        let mut b: Option<Bounds> = None;
        for p in self.pick(f).filter(|p| p.flags & PLACED != 0) {
            let (la, lo) = (deg(p.lat), deg(p.lon));
            let r = b.get_or_insert(Bounds { south: la, west: lo, north: la, east: lo, count: 0 });
            r.south = r.south.min(la);
            r.north = r.north.max(la);
            r.west = r.west.min(lo);
            r.east = r.east.max(lo);
            r.count += 1;
        }
        b
    }

    /// The pictures with a place inside the box, grouped as the map at this zoom can tell them
    /// apart: groups are never closer than a pin's width. The biggest groups, when there are too many.
    pub fn groups(&self, f: &Filter, zoom: u32) -> (Vec<Group>, bool) {
        let cell = 1.0 / (4.0 * f64::from(1u32 << zoom.min(20)));
        let mut cells: HashMap<(i64, i64), Group> = HashMap::new();
        for p in self.pick(f).filter(|p| p.flags & PLACED != 0) {
            let (la, lo) = (deg(p.lat), deg(p.lon));
            let key = (((lo + 180.0) / 360.0 / cell).floor() as i64, (merc_y(la) / cell).floor() as i64);
            let g = cells.entry(key).or_insert_with(|| Group {
                lat: 0.0,
                lon: 0.0,
                count: 0,
                cover_id: self.id(p).to_owned(),
                south: la,
                west: lo,
                north: la,
                east: lo,
                from: p.taken,
                to: p.taken,
            });
            g.count += 1;
            g.lat += la;
            g.lon += lo;
            g.south = g.south.min(la);
            g.north = g.north.max(la);
            g.west = g.west.min(lo);
            g.east = g.east.max(lo);
            if p.taken > 0 {
                g.from = if g.from > 0 { g.from.min(p.taken) } else { p.taken };
                g.to = g.to.max(p.taken);
            }
        }
        let mut all: Vec<Group> = cells.into_values().collect();
        for g in &mut all {
            g.lat /= g.count as f64;
            g.lon /= g.count as f64;
        }
        let cut = all.len() > MOST_GROUPS;
        all.sort_by(|a, b| b.count.cmp(&a.count).then(a.cover_id.cmp(&b.cover_id)));
        all.truncate(MOST_GROUPS);
        (all, cut)
    }
}

/// A degree kept in a few bytes comes back to the metre.
fn deg(v: f32) -> f64 {
    (f64::from(v) * 1e5).round() / 1e5
}

fn merc_y(lat: f64) -> f64 {
    let r = lat.clamp(-85.051_128_78, 85.051_128_78).to_radians();
    (0.5 - (std::f64::consts::FRAC_PI_4 + r / 2.0).tan().ln() / (2.0 * std::f64::consts::PI)).clamp(0.0, 1.0)
}

/// One folder of a library.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FolderRow {
    /// Its path in the library, "" for the top.
    pub folder: String,
    /// How many pictures it holds.
    pub count: usize,
    /// The newest.
    pub cover_id: String,
}

/// The box around the pictures with a place.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Bounds {
    /// Degrees north of the bottom edge.
    pub south: f64,
    /// Degrees east of the left edge.
    pub west: f64,
    /// Degrees north of the top edge.
    pub north: f64,
    /// Degrees east of the right edge.
    pub east: f64,
    /// How many pictures have a place.
    pub count: usize,
}

/// Pictures that are close together on the map.
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Group {
    /// Where the pin goes: the middle of its pictures.
    pub lat: f64,
    /// Where the pin goes: the middle of its pictures.
    pub lon: f64,
    /// How many pictures.
    pub count: usize,
    /// The newest, as the pin's picture.
    pub cover_id: String,
    /// The box round its pictures.
    pub south: f64,
    /// The box round its pictures.
    pub west: f64,
    /// The box round its pictures.
    pub north: f64,
    /// The box round its pictures.
    pub east: f64,
    /// The earliest taken, 0 when none has a date.
    pub from: i64,
    /// The latest taken.
    pub to: i64,
}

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
    pub fn get(&self, person: &str, library: &str) -> Option<Arc<Catalogue>> {
        let mut kept = self.kept.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        kept.retain(|k| k.2.elapsed() < FRESH);
        kept.iter().find(|k| k.0 == person && k.1 == library).map(|k| k.3.clone())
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
        tracing::debug!(cat = "library", library, bytes = c.bytes(), "a library is kept");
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
