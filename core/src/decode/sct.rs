//! Scitex Continuous Tone.

use image::metadata::Orientation;

use super::{Bytes, Decoded, Result, canvas, truncated};

/// Hlavička s parametry začíná za řídicím blokem.
const PARAMS: u64 = 1024;
const PIXELS: u64 = 2048;

struct Header {
    channels: u8,
    width: u32,
    height: u32,
    orientation: Orientation,
}

pub fn is_supported(head: &[u8]) -> bool {
    header(&Bytes::new(head)).is_some()
}

fn header(r: &Bytes) -> Option<Header> {
    let mut r = r.at(PARAMS).ok()?;
    r.u8().ok()?;
    let channels = r.u8().ok()?;
    let mask = r.u16_be().ok()?;
    if !matches!((channels, mask), (4, 15) | (3, 7) | (1, 8)) {
        return None;
    }
    r.take(28).ok()?;
    let mut number = || {
        let text = std::str::from_utf8(r.take(12).ok()?).ok()?;
        let text = text.trim_matches(|c: char| c == '\0' || c.is_whitespace());
        text.trim_start_matches('+').parse().ok()
    };
    let (height, width) = (number()?, number()?);
    Some(Header {
        channels,
        width,
        height,
        orientation: match r.u8().ok()? {
            1 => Orientation::FlipVertical,
            2 => Orientation::FlipHorizontal,
            3 => Orientation::Rotate180,
            4 => Orientation::Rotate90FlipH,
            5 => Orientation::Rotate270,
            6 => Orientation::Rotate90,
            7 => Orientation::Rotate270FlipH,
            _ => Orientation::NoTransforms,
        },
    })
}

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let r = Bytes::new(data);
    let header = header(&r).ok_or("invalid SCT header")?;
    let mut image = canvas(header.width, header.height)?;
    let width = header.width as usize;
    let pixels = r.at(PIXELS)?.rest();
    // Každý řádek má barvy za sebou, ne prokládané.
    let rows = pixels.chunks_exact(width * usize::from(header.channels));
    if rows.len() < header.height as usize {
        return Err(truncated());
    }
    for (out, row) in image.chunks_exact_mut(width * 4).zip(rows) {
        for (x, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let sample = |c: usize| row[c * width + x];
            let [r, g, b] = match header.channels {
                // CMYK je uložené obráceně, 255 znamená papír bez barvy.
                4 => [0, 1, 2]
                    .map(|c| ((u32::from(sample(c)) * u32::from(sample(3)) + 127) / 255) as u8),
                3 => [0, 1, 2].map(sample),
                _ => [sample(0); 3],
            };
            *out = [r, g, b, 255];
        }
    }
    Ok(Decoded {
        orientation: header.orientation,
        ..Decoded::new(image, true)
    })
}
