//! Portable FloatMap, i s poloviční přesností (PHM).

use half::f16;

use super::{Bytes, Decoded, Result, canvas, encode_srgb, to_byte, truncated};

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data);
    let magic = r.array::<3>()?[1];
    let channels = if magic.is_ascii_uppercase() { 3 } else { 1 };
    let half = magic.eq_ignore_ascii_case(&b'h');

    let mut line = || loop {
        let rest = r.rest();
        let end = rest.iter().position(|b| *b == b'\n');
        let line = &r.take(end.ok_or_else(truncated)? + 1)?[..end.unwrap_or(0)];
        if !line.starts_with(b"#") {
            return Ok::<_, String>(String::from_utf8_lossy(line).trim().to_owned());
        }
    };
    let invalid = || "invalid PFM header".to_owned();
    let mut size = line()?;
    // Photoshop dává výšku na další řádek a obrázek ukládá shora.
    let top_down = !size.contains(' ');
    if top_down {
        size = format!("{size} {}", line()?);
    }
    let (width, height) = size.split_once(' ').ok_or_else(invalid)?;
    let number = |text: &str| text.trim().parse::<u32>().map_err(|_| invalid());
    let (width, height) = (number(width)?, number(height)?);
    let big_endian = line()?.parse::<f32>().map_err(|_| invalid())? > 0.0;

    let mut image = canvas(width, height)?;
    let sample_len = if half { 2 } else { 4 };
    let stride = width as usize * channels * sample_len;
    let pixels = r.take(stride.checked_mul(height as usize).ok_or_else(truncated)?)?;
    let sample = |bytes: &[u8]| {
        let value = match (bytes, big_endian) {
            (&[a, b], true) => f16::from_be_bytes([a, b]).to_f32(),
            (&[a, b], false) => f16::from_le_bytes([a, b]).to_f32(),
            (&[a, b, c, d], true) => f32::from_be_bytes([a, b, c, d]),
            (&[a, b, c, d], false) => f32::from_le_bytes([a, b, c, d]),
            _ => 0.0,
        };
        to_byte(encode_srgb(value))
    };
    let samples: &mut [u8] = &mut image;
    for (y, row) in pixels.chunks_exact(stride).enumerate() {
        let y = if top_down { y } else { height as usize - 1 - y };
        let start = y * width as usize * 4;
        let out = &mut samples[start..start + width as usize * 4];
        let source = row.chunks_exact(channels * sample_len);
        for (out, pixel) in out.as_chunks_mut::<4>().0.iter_mut().zip(source) {
            let mut samples = pixel.chunks_exact(sample_len).map(sample);
            let first = samples.next().unwrap_or(0);
            let second = samples.next().unwrap_or(first);
            *out = [first, second, samples.next().unwrap_or(first), 255];
        }
    }
    Ok(Decoded::new(image, true))
}
