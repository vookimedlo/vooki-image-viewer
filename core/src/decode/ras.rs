//! Sun Raster.

use super::{Bytes, Decoded, Result, check_size, from_rows, gray, unsupported};

const BYTE_ENCODED: u32 = 2;
const RGB_ORDER: u32 = 3;

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data);
    r.take(4)?;
    let mut field = || r.u32_be();
    let (width, height, depth) = (field()?, field()?, field()?);
    let (_length, kind, map_kind, map_len) = (field()?, field()?, field()?, field()?);
    if !matches!(kind, 1..=3) {
        return Err(unsupported("Sun Raster type"));
    }
    if !matches!(depth, 1 | 8 | 24 | 32) {
        return Err(unsupported("Sun Raster depth"));
    }
    check_size(width, height, 4)?;
    let map = r.take(map_len as usize)?;
    let palette = |i: u8| {
        let count = map.len() / 3;
        let part = |n: usize| {
            map.get(n * count + usize::from(i))
                .copied()
                .unwrap_or(u8::MAX)
        };
        if usize::from(i) < count {
            [part(0), part(1), part(2), 255]
        } else {
            [255; 4]
        }
    };
    let indexed = map_kind == 1 && map.len() >= 3;

    // Řádky jsou zarovnané na 16 bitů.
    let stride = (width as usize * depth as usize).div_ceil(16) * 2;
    let unpacked;
    let mut rows = r.rest();
    if kind == BYTE_ENCODED {
        unpacked = unpack(rows, stride.saturating_mul(height as usize));
        rows = &unpacked;
    }
    let order = if kind == RGB_ORDER {
        [0, 1, 2]
    } else {
        [2, 1, 0]
    };
    let image = from_rows(width, height, rows, stride, |row, x| match depth {
        1 => {
            let bit = row[x / 8] >> (7 - x % 8) & 1;
            if indexed {
                palette(bit)
            } else {
                gray(if bit == 0 { 255 } else { 0 })
            }
        }
        8 if indexed => palette(row[x]),
        8 => gray(row[x]),
        24 => {
            let [r, g, b] = order.map(|c| row[x * 3 + c]);
            [r, g, b, 255]
        }
        _ => {
            let [r, g, b] = order.map(|c| row[x * 4 + 1 + c]);
            [r, g, b, 255]
        }
    });
    Ok(Decoded::new(image?, true))
}

/// `80 00` je samotné `80`, `80 n v` je `v` opakované n+1krát, zbytek jsou data.
fn unpack(data: &[u8], len: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(len.min(data.len().saturating_mul(86)));
    let mut rest = data;
    while out.len() < len {
        rest = match rest {
            [0x80, 0, tail @ ..] => {
                out.push(0x80);
                tail
            }
            [0x80, count, value, tail @ ..] => {
                out.resize(out.len() + usize::from(*count) + 1, *value);
                tail
            }
            [] | [0x80, ..] => break,
            [value, tail @ ..] => {
                out.push(*value);
                tail
            }
        };
    }
    out
}
