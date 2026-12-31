//! PCX s průhledností. Ostatní druhy PCX čte knihovna `image-extras`.

use super::{Bytes, Decoded, Result, canvas};

pub fn is_supported(head: &[u8]) -> bool {
    // Osm bitů na barvu a čtyři barvy.
    matches!(head, [10, _, 1, 8, ..]) && head.get(65) == Some(&4)
}

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data);
    r.take(4)?;
    let mut number = || r.u16_le().map(u32::from);
    let (left, top, right, bottom) = (number()?, number()?, number()?, number()?);
    let size = |from: u32, to: u32| to.checked_sub(from).map(|v| v + 1);
    let (width, height) = size(left, right)
        .zip(size(top, bottom))
        .ok_or("invalid PCX size")?;
    let mut image = canvas(width, height)?;
    let stride: usize = r.at(66)?.u16_le()?.into();
    if stride < width as usize {
        return Err("invalid PCX row length".into());
    }

    let mut r = r.at(128)?;
    let samples: &mut [u8] = &mut image;
    let mut line = vec![0; stride * 4];
    for out in samples.chunks_exact_mut(width as usize * 4) {
        let mut done = 0;
        while done < line.len() {
            let code = r.u8()?;
            let (count, value) = match code {
                0xc0.. => (usize::from(code & 0x3f), r.u8()?),
                _ => (1, code),
            };
            let end = (done + count).min(line.len());
            line[done..end].fill(value);
            done = end;
        }
        for (x, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *out = [0, 1, 2, 3].map(|channel| line[channel * stride + x]);
        }
    }
    let opaque = image.pixels().all(|p| p[3] == 255);
    Ok(Decoded::new(image, opaque))
}
