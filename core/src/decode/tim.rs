//! Obrázky z PlayStation.

use super::{Bytes, Decoded, Result, from_rows, gray, unsupported};

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data);
    r.take(4)?;
    let flags = r.u32_le()?;
    let mut palette = Vec::new();
    if flags & 8 != 0 {
        let start = r.pos as u64;
        let size = r.u32_le()?;
        r.take(4)?;
        // Dalších palet může být víc, stejně jako původní prohlížeč se bere první.
        let colors = r.u16_le()?;
        r.take(2)?;
        for _ in 0..colors {
            palette.push(rgb555(r.u16_le()?));
        }
        r = r.at(start + u64::from(size))?;
    }
    r.take(8)?;
    let (words, height) = (r.u16_le()?, r.u16_le()?);
    let stride = usize::from(words) * 2;
    let color = |i: u8| palette.get(usize::from(i)).copied();
    let depth = flags & 7;
    let width = match depth {
        0 => stride * 2,
        1 => stride,
        2 => stride / 2,
        3 => stride / 3,
        _ => return Err(unsupported("TIM pixel format")),
    };
    let image = from_rows(
        width as u32,
        height.into(),
        r.rest(),
        stride,
        |row, x| match depth {
            0 => {
                let i = row[x / 2] >> (x % 2 * 4) & 15;
                color(i).unwrap_or(gray(i * 17))
            }
            1 => color(row[x]).unwrap_or(gray(row[x])),
            2 => rgb555(u16::from_le_bytes([row[x * 2], row[x * 2 + 1]])),
            _ => [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255],
        },
    )?;
    Ok(Decoded::new(image, true))
}

fn rgb555(v: u16) -> [u8; 4] {
    let part = |shift: u16| ((v >> shift & 31) * 255 / 31) as u8;
    [part(0), part(5), part(10), 255]
}
