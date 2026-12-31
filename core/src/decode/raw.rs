//! Náhledy ze snímků RAW. Vlastní data snímače se nevyvolávají, stejně jako
//! v původním prohlížeči se ukáže JPEG, který do souboru uložil fotoaparát.

use image::{ImageFormat, metadata::Orientation};

use super::{Decoded, Result, embedded};

pub const EXTENSIONS: &[&str] = &[
    "arw", "cr2", "dng", "erf", "mos", "mrw", "nef", "orf", "pef", "raf", "rw2", "srw", "x3f",
];

pub fn decode(mut data: Vec<u8>) -> Result<Decoded> {
    let mut previews = previews(&data);
    // Největší náhled první, poškozený nahradí další v pořadí.
    previews.sort_by_key(|p| std::cmp::Reverse(p.pixels));
    let decoded = previews.iter().find_map(|preview| {
        let jpeg = &data[preview.start..];
        if jpeg[0] == 0xff {
            return embedded(jpeg, ImageFormat::Jpeg).ok();
        }
        // Minolta první bajt náhledu přepisuje.
        let mut jpeg = jpeg.to_vec();
        jpeg[0] = 0xff;
        embedded(&jpeg, ImageFormat::Jpeg).ok()
    });
    let mut decoded = decoded.ok_or("RAW file has no embedded preview")?;
    // Náhled často metadata nemá, jsou jen v obalu.
    if let Some(start) = tiff_start(&data) {
        data.drain(..start);
        // Olympus a Panasonic mají v hlavičce místo 42 vlastní značku.
        let mark: [u8; 2] = if data[0] == b'I' { [42, 0] } else { [0, 42] };
        data[2..4].copy_from_slice(&mark);
        if let Some(orientation) = Orientation::from_exif_chunk(&data) {
            decoded.orientation = orientation;
        }
        decoded.exif = Some(data);
    }
    Ok(decoded)
}

fn tiff_start(data: &[u8]) -> Option<usize> {
    let is_tiff =
        |at: usize| data.len() >= at + 8 && matches!(data.get(at..at + 2), Some(b"II" | b"MM"));
    if is_tiff(0) {
        return Some(0);
    }
    // Minolta má TIFF v jednom z bloků na začátku souboru.
    if data.starts_with(b"\0MRM") {
        let head = &data[..data.len().min(4096)];
        let block = head.windows(4).position(|w| w == b"\0TTW")?;
        return Some(block + 8).filter(|at| is_tiff(*at));
    }
    None
}

struct Preview {
    start: usize,
    pixels: u64,
}

fn previews(data: &[u8]) -> Vec<Preview> {
    let mut found = Vec::new();
    let mut from = 1;
    while let Some(at) = data[from.min(data.len())..].iter().position(|b| *b == 0xd8) {
        let at = from + at;
        from = at + 1;
        if let Some(pixels) = jpeg_pixels(&data[at + 1..]) {
            found.push(Preview {
                start: at - 1,
                pixels,
            });
        }
    }
    found
}

/// Počet bodů obrázku JPEG podle částí za úvodní značkou. Bezeztrátový JPEG
/// s daty snímače se nepočítá.
fn jpeg_pixels(mut data: &[u8]) -> Option<u64> {
    loop {
        let [0xff, marker, high, low, rest @ ..] = data else {
            return None;
        };
        let len = usize::from(u16::from_be_bytes([*high, *low])).checked_sub(2)?;
        match marker {
            0xc0..=0xc2 => {
                let [8, h1, h0, w1, w0, 1 | 3, ..] = rest else {
                    return None;
                };
                let height = u64::from(u16::from_be_bytes([*h1, *h0]));
                let width = u64::from(u16::from_be_bytes([*w1, *w0]));
                return Some(width * height).filter(|pixels| *pixels > 0);
            }
            0xc4 | 0xdb | 0xdd | 0xe0..=0xef | 0xfe => data = rest.get(len..)?,
            _ => return None,
        }
    }
}
