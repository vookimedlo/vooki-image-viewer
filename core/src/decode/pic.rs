//! Softimage PIC.

use super::{Bytes, Decoded, Result, canvas, unsupported};

struct Channel {
    /// Které složky pixelu kanál nese.
    parts: Vec<usize>,
    packed: bool,
}

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data).at(92)?;
    let (width, height) = (r.u16_be()?, r.u16_be()?);
    r.take(8)?;
    let mut channels = Vec::new();
    loop {
        let [chained, size, encoding, code] = r.array()?;
        if size != 8 {
            return Err(unsupported("PIC channel size"));
        }
        channels.push(Channel {
            parts: (0..4).filter(|part| code & (0x80 >> part) != 0).collect(),
            packed: match encoding {
                0 => false,
                2 => true,
                _ => return Err(unsupported("PIC encoding")),
            },
        });
        if chained == 0 {
            break;
        }
    }
    let opaque = !channels.iter().any(|c| c.parts.contains(&3));

    let mut image = canvas(width.into(), height.into())?;
    for row in image.chunks_exact_mut(usize::from(width) * 4) {
        let row = row.as_chunks_mut::<4>().0;
        for pixel in row.iter_mut() {
            *pixel = [0, 0, 0, 255];
        }
        for channel in &channels {
            read_channel(&mut r, channel, row)?;
        }
    }
    Ok(Decoded::new(image, opaque))
}

fn read_channel(r: &mut Bytes, channel: &Channel, mut row: &mut [[u8; 4]]) -> Result<()> {
    let store = |pixel: &mut [u8; 4], values: &[u8]| {
        for (part, value) in channel.parts.iter().zip(values) {
            pixel[*part] = *value;
        }
    };
    let len = channel.parts.len();
    while !row.is_empty() {
        let (count, repeat) = if channel.packed {
            match r.u8()? {
                128 => (usize::from(r.u16_be()?), true),
                n @ 129.. => (usize::from(n) - 127, true),
                n => (usize::from(n) + 1, false),
            }
        } else {
            (row.len(), false)
        };
        let (run, rest) = row
            .split_at_mut_checked(count)
            .ok_or("PIC run exceeds the row")?;
        if repeat {
            let values = r.take(len)?;
            run.iter_mut().for_each(|pixel| store(pixel, values));
        } else {
            for pixel in run {
                store(pixel, r.take(len)?);
            }
        }
        row = rest;
    }
    Ok(())
}
