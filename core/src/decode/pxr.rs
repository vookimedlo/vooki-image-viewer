//! Pixar Image Computer.

use super::{Bytes, Decoded, Result, from_rows, gray, unsupported};

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data).at(416)?;
    let (height, width) = (r.u16_le()?, r.u16_le()?);
    r.take(4)?;
    let (channels, depth, offset) = (r.u16_le()?, r.u16_le()?, r.u16_le()?);
    let samples = match (channels, depth) {
        (14, 2) => 3,
        (8, 2) => 1,
        _ => return Err(unsupported("PXR pixel format")),
    };
    let rows = r.at(offset.into())?.rest();
    let stride = usize::from(width) * samples;
    let image = from_rows(width.into(), height.into(), rows, stride, |row, x| {
        if samples == 1 {
            gray(row[x])
        } else {
            [row[x * 3], row[x * 3 + 1], row[x * 3 + 2], 255]
        }
    })?;
    Ok(Decoded::new(image, true))
}
