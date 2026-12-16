// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! The tests of the Go package, with the same inputs and the same expectations.

use crate::pictures::*;
use crate::tiff::tag;
use crate::*;
use std::path::Path;
use std::time::{Duration, Instant};

fn write(dir: &Path, name: &str, b: &[u8]) -> std::path::PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, b).unwrap();
    p
}

#[test]
fn parse_exif() {
    let info = parse(&sample_tiff()).unwrap();
    assert!(info.make == "TestCam" && info.model == "Model X" && info.lens == "50mm f/1.8", "camera: {info:?}");
    assert!(info.orientation == 6 && info.width == 6000 && info.height == 4000, "shape: {info:?}");
    assert!(info.exposure == "1/250" && info.f_number == 1.8 && info.iso == 400 && info.focal_mm == 50.0, "exposure: {info:?}");
    // 2023-04-12 15:30:45 in +02:00 is 13:30:45 in UTC.
    let taken = info.taken.expect("taken");
    assert!(info.has_offset && taken.unix() == 1_681_306_245, "taken {taken:?}");
    assert_eq!(taken.offset, Some(7200));
    assert!(info.has_gps && (info.lat + 33.85).abs() < 1e-6 && (info.lon - 151.21).abs() < 1e-6 && info.alt == 58.0, "gps: {info:?}");
}

#[test]
fn containers() {
    let tiff = sample_tiff();
    let exif = [&b"Exif\x00\x00"[..], &tiff].concat();
    // JPEG: APP1 right after SOI.
    let mut j = vec![0xFF, 0xD8, 0xFF, 0xE1];
    j.extend(((exif.len() + 2) as u16).to_be_bytes());
    j.extend(&exif);
    j.extend([0xFF, 0xD9]);
    // PNG: an eXIf chunk before the picture data.
    let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
    p.extend((tiff.len() as u32).to_be_bytes());
    p.extend(b"eXIf");
    p.extend(&tiff);
    p.extend([0; 4]);
    // WebP: an EXIF chunk.
    let mut w = b"RIFF\x00\x00\x00\x00WEBPEXIF".to_vec();
    w.extend((tiff.len() as u32).to_le_bytes());
    w.extend(&tiff);
    // HEIC: a box file with the marker somewhere inside.
    let mut h = vec![0, 0, 0, 24];
    h.extend(b"ftypheic");
    h.extend([0; 12]);
    h.extend([0; 40]);
    h.extend(&exif);
    for (name, b) in [("jpeg", j), ("png", p), ("webp", w), ("heic", h)] {
        match parse(&b) {
            Ok(info) => assert!(info.make == "TestCam" && info.has_gps, "{name}: {info:?}"),
            Err(e) => panic!("{name}: {e}"),
        }
    }
}

/// Files that lie: no panic, and no result worth believing.
#[test]
fn malformed() {
    let cases: Vec<Vec<u8>> = vec![
        vec![],
        vec![0xFF],
        vec![0xFF, 0xD8, 0xFF, 0xE1, 0xFF, 0xFF],
        b"II*\x00\xff\xff\xff\xff".to_vec(),
        b"MM\x00*\x00\x00\x00\x08\xff\xff".to_vec(),
        [&b"II*\x00\x08\x00\x00\x00\xff\xff"[..], &[0; 40]].concat(),
    ];
    for c in &cases {
        let _ = parse(c);
        let _ = preview_range(c);
    }
    // A value that claims to be gigantic stays out of reach.
    let mut b = sample_tiff();
    b[8 + 2 + 4..8 + 2 + 8].copy_from_slice(&0xFFFF_FFFFu32.to_le_bytes()); // Make's count
    if let Ok(info) = parse(&b) {
        assert!(info.make.is_empty(), "oversized value was read: {:?}", info.make);
    }
}

#[test]
fn raw_preview() {
    let (small, big) = (small_jpeg(16, 16), small_jpeg(160, 120));
    let dir = tempfile::tempdir().unwrap();
    // A TIFF "RAW": a thumbnail in the first directory, a larger preview in a sub-directory.
    let mut tb = TiffBuilder::with_header();
    let first_at = tb.0.len();
    tb.dir(&[
        rt(tag::THUMB_OFFSET, 4, 1, u32le(0)),
        rt(tag::THUMB_SIZE, 4, 1, u32le(small.len() as u32)),
        rt(tag::SUB_IFDS, 4, 1, u32le(0)),
    ]);
    let sub_at = tb.0.len() as u32;
    tb.dir(&[
        rt(tag::COMPRESSION, 3, 1, u16le(6)),
        rt(tag::STRIP_OFFSETS, 4, 1, u32le(0)),
        rt(tag::STRIP_SIZES, 4, 1, u32le(big.len() as u32)),
    ]);
    let small_at = tb.0.len() as u32;
    tb.0.extend(&small);
    let big_at = tb.0.len() as u32;
    tb.0.extend(&big);
    tb.put32(first_at + 2 + 8, small_at);
    tb.put32(first_at + 2 + 2 * 12 + 8, sub_at);
    tb.put32(sub_at as usize + 2 + 12 + 8, big_at);
    let p = write(dir.path(), "a.nef", &tb.0);
    let got = raw_preview_file(&p).unwrap();
    assert!(got == big, "got {} bytes, want the {} byte preview", got.len(), big.len());
    // RAF: offset and length in the header.
    let mut raf = vec![0u8; 148];
    raf[..20].copy_from_slice(b"FUJIFILMCCD-RAW 0201");
    raf[84..88].copy_from_slice(&148u32.to_be_bytes());
    raf[88..92].copy_from_slice(&(big.len() as u32).to_be_bytes());
    raf.extend(&big);
    let p2 = write(dir.path(), "a.raf", &raf);
    assert!(raw_preview_file(&p2).is_ok_and(|g| g == big), "raf");
    // A box format: found by scanning.
    let mut boxed = vec![0, 0, 0, 24];
    boxed.extend(b"ftypcrx ");
    boxed.extend([0; 64]);
    boxed.extend(&small);
    boxed.extend(&big);
    let p3 = write(dir.path(), "a.cr3", &boxed);
    assert!(raw_preview_file(&p3).is_ok_and(|g| g == big), "cr3");
    // No preview at all.
    let p4 = write(dir.path(), "b.nef", b"II*\x00\x08\x00\x00\x00\x00\x00\x00\x00\x00\x00");
    assert!(raw_preview_file(&p4).is_err(), "expected no preview");
}

#[test]
fn dimensions() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(dimensions_file(&write(dir.path(), "a.jpg", &small_jpeg(40, 30))), (40, 30), "jpeg");
    let mut webp = vec![0u8; 32];
    webp[..16].copy_from_slice(b"RIFF\x00\x00\x00\x00WEBPVP8X");
    // The canvas size is stored minus one.
    (webp[24], webp[27]) = (99, 49);
    assert_eq!(dimensions_file(&write(dir.path(), "a.webp", &webp)), (100, 50), "webp");
    let mut bmp = vec![0u8; 54];
    bmp[..2].copy_from_slice(b"BM");
    bmp[14..18].copy_from_slice(&40u32.to_le_bytes());
    bmp[18..22].copy_from_slice(&64u32.to_le_bytes());
    // -32: stored top-down.
    bmp[22..26].copy_from_slice(&0xFFFF_FFE0u32.to_le_bytes());
    assert_eq!(dimensions_file(&write(dir.path(), "a.bmp", &bmp)), (64, 32), "bmp");
    assert_eq!(dimensions_file(&write(dir.path(), "a.txt", b"not a picture")).0, 0, "text has a width");
}

/// A fixed sequence of numbers, so a failure can be repeated.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

fn raf_with_offset(off: u32) -> Vec<u8> {
    let mut b = vec![0u8; 100];
    b[..15].copy_from_slice(b"FUJIFILMCCD-RAW");
    b[84..88].copy_from_slice(&off.to_be_bytes());
    b
}

/// The seeds of the Go fuzz test, and many files made from them by changing, cutting and joining.
#[test]
fn fuzz_parse() {
    let seeds: Vec<Vec<u8>> = vec![
        sample_tiff(),
        vec![0xFF, 0xD8, 0xFF, 0xE1, 0x00, 0x10, b'E', b'x', b'i', b'f', 0, 0],
        raf_with_offset(0),
        [raf_with_offset(100), raf_with_offset(100)].concat(),
        small_jpeg(40, 30),
        small_png(7, 3),
    ];
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let check = |b: &[u8]| {
        let _ = parse(b);
        let _ = preview_range(b);
        let _ = crate::dimensions(b);
    };
    for s in &seeds {
        check(s);
    }
    for i in 0..4000 {
        let mut b = seeds[i % seeds.len()].clone();
        for _ in 0..=(rng.next() % 6) {
            let at = (rng.next() as usize) % b.len();
            match rng.next() % 4 {
                0 => b[at] = rng.next() as u8,
                1 => b[at] ^= 1 << (rng.next() % 8),
                2 => b.truncate(at),
                _ => b.extend(&seeds[(rng.next() as usize) % seeds.len()]),
            }
            if b.is_empty() {
                break;
            }
        }
        check(&b);
    }
}

/// A directory of tags that each claim a value the size of the whole file. Reading a number
/// decoded the whole list every time, which held a thumbnail slot for many minutes.
#[test]
fn tags_claiming_huge_values_cost_little() {
    let huge = |size: usize, ids: &[u16]| {
        let mut b = vec![0u8; size];
        b[..4].copy_from_slice(b"II*\x00");
        b[4..8].copy_from_slice(&8u32.to_le_bytes());
        b[8..10].copy_from_slice(&1024u16.to_le_bytes());
        for i in 0..1024 {
            let e = 10 + i * 12;
            let id = ids[i % ids.len()];
            let (mut typ, mut count) = (4u16, ((size - 16) / 4) as u32);
            if id == 0x010F {
                // Make, a string.
                (typ, count) = (2, (size - 16) as u32);
            }
            if id == 0x829A {
                // An exposure time, a list of fractions.
                (typ, count) = (5, ((size - 16) / 8) as u32);
            }
            b[e..e + 2].copy_from_slice(&id.to_le_bytes());
            b[e + 2..e + 4].copy_from_slice(&typ.to_le_bytes());
            b[e + 4..e + 8].copy_from_slice(&count.to_le_bytes());
            b[e + 8..e + 12].copy_from_slice(&16u32.to_le_bytes());
        }
        b
    };
    let start = Instant::now();
    let _ = parse(&huge(1 << 20, &[0x0112, 0x010F]));
    let _ = preview_range(&huge(1 << 20, &[0x0201, tag::SUB_IFDS]));
    assert!(start.elapsed() < Duration::from_millis(500), "reading the tags took {:?}", start.elapsed());
}

/// A RAF header says where its JPEG is. One pointing at itself recursed until the stack ran out,
/// which nothing catches: a 100-byte file ended the whole server, at every scan after.
#[test]
fn raf_pointing_at_itself() {
    assert!(matches!(parse(&raf_with_offset(0)), Err(Error::NoExif)));
    // Headers inside headers are not what a RAF holds, however many there are.
    let nested = raf_with_offset(100).repeat(200_000);
    assert!(matches!(parse(&nested), Err(Error::NoExif)), "nested");
    // A real one still reads.
    let tiff = sample_tiff();
    let mut jpeg = vec![0xFF, 0xD8, 0xFF, 0xE1, 0, 0];
    jpeg[4..6].copy_from_slice(&((tiff.len() + 8) as u16).to_be_bytes());
    jpeg.extend(b"Exif\x00\x00");
    jpeg.extend(&tiff);
    let raf = [raf_with_offset(100), jpeg].concat();
    assert!(parse(&raf).is_ok(), "a real RAF");
}

/// What the calls the server's scan used to make say about a file and what they refuse with.
#[test]
fn calls() {
    let dir = tempfile::tempdir().unwrap();
    let p = write(dir.path(), "a.png", &small_png(7, 3));
    assert_eq!(dimensions_file(&p), (7, 3));
    let err = read_file(&p).unwrap_err();
    assert_eq!(err.code(), "no-exif", "a PNG with no EXIF: {err}");
    let err = raw_preview_file(&p).unwrap_err();
    assert_eq!(err.code(), "no-preview", "no preview: {err}");
    let err = read_file(Path::new("")).unwrap_err();
    assert_eq!(err.code(), "bad-call", "no path: {err}");
    let err = read_file(&dir.path().join("none.jpg")).unwrap_err();
    assert_eq!(err.code(), "", "missing file: {err}");
    let denied = Error::Io(std::io::Error::from(std::io::ErrorKind::PermissionDenied));
    assert_eq!(denied.code(), "denied");
}

/// The file endings the manifest lists must be exactly the ones the crate knows.
#[test]
fn raw_extensions_are_the_25_of_the_manifest() {
    assert_eq!(RAW_EXTENSIONS.len(), 25);
    for e in RAW_EXTENSIONS {
        assert!(is_raw(&format!("IMG_0001{e}")) && is_raw(&format!("a/b/IMG{}", e.to_uppercase())), "{e}");
    }
    assert!(!is_raw("a.jpg") && !is_raw("nef") && !is_raw("a.nef/b"));
    assert!(is_raw(".nef"));
}

/// A PNG whose header chunk was changed is not believed.
#[test]
fn header_checks_hold() {
    let mut png = small_png(7, 3);
    assert_eq!(crate::dimensions(&png), (7, 3));
    png[18] ^= 1;
    assert_eq!(crate::dimensions(&png), (0, 0));
    let mut gif = b"GIF89a\x05\x00\x04\x00\x00\x00\x00".to_vec();
    assert_eq!(crate::dimensions(&gif), (5, 4));
    // A global colour table that is cut short.
    gif[10] = 0x80;
    assert_eq!(crate::dimensions(&gif), (0, 0));
}
