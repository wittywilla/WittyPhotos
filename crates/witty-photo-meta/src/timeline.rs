// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What a photo library is asked: its pictures by month, its folders, the places on
//! its map, one picture's details. The module has no copy of the server's pictures. It reads a
//! library through the Host API as the person looking, keeps what the timeline needs of each
//! picture (a few bytes) for a short while, and answers from that. What the person may not see is
//! never in it, because the server never lists it.

use crate::clock::year_month;
use crate::when::Precision;
use serde::Serialize;
use std::collections::{HashMap, HashSet};

/// The pictures of a library the module will look at: more is cut off, and said so.
pub const MOST_PICTURES: usize = 200_000;

/// The most room the ids of a library may take, in bytes: 25 each for [`MOST_PICTURES`]. A host with
/// longer ids gets fewer pictures instead of a module over its memory limit.
pub const MOST_ID_BYTES: usize = 5_000_000;

/// What the timeline keeps of one picture, in bytes.
pub const BYTES_PER_PICTURE: usize = std::mem::size_of::<Slim>();

/// The most distinct folders of a library told apart: pictures of more are put under "Other folders".
pub const MOST_FOLDERS: usize = 20_000;

/// The most one page of the timeline may hold.
pub const MOST_PER_PAGE: usize = 500;

/// The most groups the map answers at once.
pub const MOST_GROUPS: usize = 300;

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
    /// How much of the date is known.
    pub precision: Precision,
    /// The date is what the picture itself says.
    pub inside: bool,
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
    /// `year` or `month` when no more than that is known.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date_precision: Option<&'static str>,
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
            date_precision: self.precision.word(),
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
const MONTH_ONLY: u8 = 4;
const YEAR_ONLY: u8 = 8;

/// The month a picture is listed under, as 201907; a year alone is 201900, no date 0.
fn month_of(p: &Slim) -> i64 {
    let ym = if p.taken == 0 { 0 } else { year_month_of(p.taken) };
    if p.flags & YEAR_ONLY != 0 { ym / 100 * 100 } else { ym }
}

/// [`year_month`], for years before 1970 too.
fn year_month_of(t: i64) -> i64 {
    // 4800 months of 400 years keep the number above zero.
    year_month(t + 146_097 * 86_400) - 40_000
}

fn exactness(p: &Slim) -> u8 {
    match p.flags & (MONTH_ONLY | YEAR_ONLY) {
        YEAR_ONLY => 0,
        MONTH_ONLY => 1,
        _ => 2,
    }
}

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
        self.pics.push(Slim {
            id,
            len,
            taken: e.taken,
            folder,
            lat,
            lon,
            flags: placed
                | if e.video { VIDEO } else { 0 }
                | match e.precision {
                    Precision::Year => YEAR_ONLY,
                    Precision::Month => MONTH_ONLY,
                    Precision::Day => 0,
                },
        });
    }

    /// The library, newest first. A picture with no date comes last.
    pub fn finish(mut self) -> Catalogue {
        self.pics.shrink_to_fit();
        self.ids.shrink_to_fit();
        self.folders.shrink_to_fit();
        // Taken at the same moment: the later id first (a longer number is a later one).
        let ids = &self.ids;
        let key = |p: &Slim| (p.taken != 0, p.taken, exactness(p), p.len, id_in(ids, p));
        self.pics.sort_unstable_by(|a, b| key(b).cmp(&key(a)));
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
                && f.month.is_none_or(|m| month_of(p) == m)
                && f.bbox.is_none_or(|b| p.flags & PLACED != 0 && b.holds(deg(p.lat), deg(p.lon)))
        })
    }

    /// The months with pictures, newest first, and how many each has. Pictures with no date are month 0.
    pub fn months(&self, f: &Filter) -> Vec<(i64, usize)> {
        let mut out: Vec<(i64, usize)> = vec![];
        for p in self.pick(f) {
            let m = month_of(p);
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
            if p.taken != 0 {
                g.from = if g.from != 0 { g.from.min(p.taken) } else { p.taken };
                g.to = if g.to != 0 { g.to.max(p.taken) } else { p.taken };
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
