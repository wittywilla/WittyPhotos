// SPDX-License-Identifier: AGPL-3.0-or-later
// Copyright (C) 2026 WittyWilla and contributors

//! A picture without where it was taken. Nothing is drawn again: the blocks that can say a place (EXIF, XMP,
//! IPTC, comments, and anything stuck on after the picture, such as a second one or a short film) are left out,
//! and only the way up is written back. A kind of file this can't be done to for certain is refused.

use crate::preview::jpeg_end;
use img_parts::jpeg::{Jpeg, markers};
use img_parts::png::Png;
use img_parts::webp::WebP;
use img_parts::{Bytes, ImageEXIF};

const PNG_PICTURE: &[&[u8; 4]] = &[
    b"IHDR", b"PLTE", b"IDAT", b"IEND", b"tRNS", b"cHRM", b"gAMA", b"iCCP", b"sBIT", b"sRGB", b"cICP", b"bKGD", b"pHYs", b"sPLT", b"hIST",
    b"acTL", b"fcTL", b"fdAT",
];
const WEBP_PICTURE: &[&[u8; 4]] = &[b"VP8 ", b"VP8L", b"VP8X", b"ALPH", b"ANIM", b"ANMF", b"ICCP"];

/// The file without its location. None: it can't be taken out of this file.
pub fn without_location(bytes: Vec<u8>) -> Option<Vec<u8>> {
    if bytes.starts_with(&[0xFF, 0xD8]) {
        return jpeg(bytes);
    }
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        let mut png = Png::from_bytes(Bytes::from(bytes)).ok()?;
        // Only what draws the picture stays: any other block may say anything.
        png.chunks_mut().retain(|c| PNG_PICTURE.contains(&&c.kind()));
        return Some(png.encoder().bytes().to_vec());
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        let mut webp = WebP::from_bytes(Bytes::from(bytes)).ok()?;
        webp.chunks_mut().retain(|c| WEBP_PICTURE.contains(&&c.id()));
        return Some(webp.encoder().bytes().to_vec());
    }
    // A bitmap holds no metadata.
    bytes.starts_with(b"BM").then_some(bytes)
}

fn jpeg(mut bytes: Vec<u8>) -> Option<Vec<u8>> {
    let way = crate::exif::parse(&bytes).map_or(0, |i| i.orientation);
    let end = jpeg_end(&bytes);
    if end == 0 {
        return None;
    }
    bytes.truncate(end);
    let mut jpeg = Jpeg::from_bytes(Bytes::from(bytes)).ok()?;
    jpeg.segments_mut().retain(|s| match s.marker() {
        // The colour profile and how the colours are stored are part of the picture.
        markers::APP2 => s.contents().starts_with(b"ICC_PROFILE\0"),
        markers::APP0 => s.contents().starts_with(b"JFIF\0"),
        markers::APP14 => s.contents().starts_with(b"Adobe"),
        markers::APP1..=markers::APP15 | markers::COM => false,
        _ => true,
    });
    if (2..=8).contains(&way) {
        // A TIFF of one entry: the orientation.
        let mut exif = b"II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0".to_vec();
        exif.extend_from_slice(&[way, 0, 0, 0, 0, 0, 0, 0]);
        jpeg.set_exif(Some(Bytes::from(exif)));
    }
    Some(jpeg.encoder().bytes().to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg_with(extra: &[(u8, &[u8])], after: &[u8]) -> Vec<u8> {
        let mut b = vec![0xFF, 0xD8];
        for (marker, body) in extra {
            b.extend_from_slice(&[0xFF, *marker]);
            b.extend_from_slice(&(body.len() as u16 + 2).to_be_bytes());
            b.extend_from_slice(body);
        }
        b.extend_from_slice(&[0xFF, 0xDA, 0, 2, 1, 2, 3, 0xFF, 0xD9]);
        b.extend_from_slice(after);
        b
    }

    fn has(hay: &[u8], needle: &[u8]) -> bool {
        hay.windows(needle.len()).any(|w| w == needle)
    }

    #[test]
    fn what_can_say_a_place_is_left_out() {
        let dirty = jpeg_with(
            &[(0xE1, b"Exif\0\0PLACE"), (0xE1, b"http://ns.adobe.com/xap/1.0/\0PLACE"), (0xED, b"PLACE"), (0xFE, b"PLACE")],
            b"a film with PLACE",
        );
        let clean = without_location(dirty).unwrap();
        assert!(!has(&clean, b"PLACE") && clean.ends_with(&[1, 2, 3, 0xFF, 0xD9]));
    }

    #[test]
    fn a_png_keeps_only_what_draws_it() {
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        for (kind, body) in [
            (b"IHDR", &b"0123456789abc"[..]),
            (b"prVt", b"PLACE"),
            (b"iTXt", b"PLACE"),
            (b"eXIf", b"PLACE"),
            (b"IDAT", b"dots"),
            (b"IEND", b""),
        ] {
            png.extend_from_slice(&(body.len() as u32).to_be_bytes());
            png.extend_from_slice(kind);
            png.extend_from_slice(body);
            png.extend_from_slice(&[0; 4]);
        }
        png.extend_from_slice(b"PLACE");
        if let Some(clean) = without_location(png) {
            assert!(!has(&clean, b"PLACE") && has(&clean, b"dots"));
        }
    }

    #[test]
    fn a_webp_keeps_only_what_draws_it() {
        let mut body = b"WEBP".to_vec();
        for (id, data) in [(b"VP8L", &b"dots"[..]), (b"EXIF", b"PLACE!"), (b"XMP ", b"PLACE!"), (b"PRVT", b"PLACE!")] {
            body.extend_from_slice(id);
            body.extend_from_slice(&(data.len() as u32).to_le_bytes());
            body.extend_from_slice(data);
        }
        let mut webp = b"RIFF".to_vec();
        webp.extend_from_slice(&(body.len() as u32).to_le_bytes());
        webp.extend(body);
        let clean = without_location(webp).unwrap();
        assert!(!has(&clean, b"PLACE") && has(&clean, b"dots"));
    }

    #[test]
    fn what_cannot_be_cleaned_is_refused() {
        for bytes in [&b"II*\0rest"[..], b"GIF89a", b"\0\0\0\x18ftypheic", &[0xFF, 0xD8, 0xFF, 0xE1, 0, 9], b""] {
            assert!(without_location(bytes.to_vec()).is_none(), "{bytes:?}");
        }
    }
}
