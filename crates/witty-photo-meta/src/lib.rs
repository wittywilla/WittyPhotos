// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! What a photo says about itself, without decoding it: EXIF (when, with what, where), the
//! picture's size from its header, and the JPEG preview a camera RAW file carries.
//!
//! Without features it has no dependencies. It reads only a bounded part of each file, and treats every file as
//! untrusted: a malformed file gives an error or empty fields, never a panic or a large
//! allocation.

#[cfg(feature = "library")]
pub mod clock;
#[cfg(feature = "library")]
pub mod describe;
mod dims;
mod exif;
#[cfg(feature = "store")]
pub mod kept;
pub mod names;
mod preview;
#[cfg(feature = "store")]
pub mod store;
pub mod strip;
mod tiff;
#[cfg(feature = "library")]
pub mod timeline;

/// Pictures made from bytes, for tests.
#[cfg(any(test, feature = "pictures"))]
#[cfg_attr(not(test), allow(dead_code))]
pub mod pictures;

pub use dims::{crc32, dimensions, dimensions_file};
pub use exif::{Info, Taken, parse, read_file};
pub use preview::{is_jpeg, plan_preview, preview_range, raw_preview_file};

use std::path::Path;

/// How much of a file is searched for EXIF. Cameras and phones put it at the start; 4 MB also
/// covers HEIC files with a large item table.
pub const HEAD_LIMIT: usize = 4 << 20;

/// How much of a RAW file is read to walk its structure.
pub const RAW_HEAD_LIMIT: usize = 8 << 20;

/// The largest preview that is believed. A JPEG preview is far smaller than this.
pub const MAX_PREVIEW: u64 = 64 << 20;

/// What can go wrong reading a photo.
#[derive(Debug)]
pub enum Error {
    /// The file has no EXIF block.
    NoExif,
    /// No embedded JPEG was found.
    NoPreview,
    /// A call came without a file.
    NoPath,
    /// The file couldn't be read.
    Io(std::io::Error),
}

impl Error {
    /// The code a caller acts on: `no-exif`, `no-preview`, `bad-call`, or `denied` (the caller's
    /// limits may be why, so it may try itself). Anything else has none.
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoPreview => "no-preview",
            Self::NoExif => "no-exif",
            Self::NoPath => "bad-call",
            Self::Io(e) if e.kind() == std::io::ErrorKind::PermissionDenied => "denied",
            Self::Io(_) => "",
        }
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoExif => f.write_str("no EXIF data"),
            Self::NoPreview => f.write_str("no embedded preview"),
            Self::NoPath => f.write_str("no path was given"),
            Self::Io(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// The camera RAW file endings this crate can look for a preview in.
pub const RAW_EXTENSIONS: &[&str] = &[
    ".3fr", ".arw", ".cr2", ".cr3", ".crw", ".dcr", ".dng", ".erf", ".fff", ".iiq", ".kdc", ".mef", ".mos", ".mrw", ".nef", ".nrw", ".orf",
    ".pef", ".raf", ".rw2", ".rwl", ".sr2", ".srf", ".srw", ".x3f",
];

/// Whether a file name is a camera RAW format.
pub fn is_raw(name: &str) -> bool {
    let sep = |c: char| c == '/' || (cfg!(windows) && c == '\\');
    let last = name.rsplit(sep).next().unwrap_or(name);
    // Like a file name's extension everywhere else: from the last dot, which may be the first.
    let Some(dot) = last.rfind('.') else { return false };
    let ext = last[dot..].to_lowercase();
    RAW_EXTENSIONS.contains(&ext.as_str())
}

/// Reads the first `limit` bytes of a file.
pub(crate) fn read_head(path: &Path, limit: usize) -> std::io::Result<Vec<u8>> {
    use std::io::Read;
    let mut out = Vec::new();
    std::fs::File::open(path)?.take(limit as u64).read_to_end(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests;
