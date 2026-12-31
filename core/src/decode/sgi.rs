//! Silicon Graphics Image.

use super::{Bytes, Decoded, Result, canvas, gray, truncated};

struct Header {
    packed: bool,
    /// Bajtů na hodnotu.
    depth: usize,
    width: usize,
    height: usize,
    channels: usize,
}

pub fn is_supported(head: &[u8]) -> bool {
    header(&mut Bytes::new(head)).is_ok()
}

fn header(r: &mut Bytes) -> Result<Header> {
    let ([1, 0xda, packed @ (0 | 1), depth @ (1 | 2)], dimensions) = (r.array()?, r.u16_be()?)
    else {
        return Err("invalid SGI header".into());
    };
    let mut size = || r.u16_be().map(usize::from);
    let (width, height, channels) = (size()?, size()?, size()?);
    let header = Header {
        packed: packed == 1,
        depth: depth.into(),
        width,
        height: if dimensions > 1 { height } else { 1 },
        channels: if dimensions > 2 { channels } else { 1 },
    };
    if width == 0 || header.height == 0 || header.channels == 0 || !(1..=3).contains(&dimensions) {
        return Err("invalid SGI size".into());
    }
    Ok(header)
}

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data);
    let header = header(&mut r)?;
    let mut r = r.at(512)?;
    let mut image = canvas(header.width as u32, header.height as u32)?;
    // Každá barva má v souboru všechny své řádky pohromadě, první je spodní.
    let rows = header.height * header.channels;
    let starts = if header.packed {
        let table = r.take(rows * 4)?.as_chunks().0;
        table
            .iter()
            .map(|v| u32::from_be_bytes(*v).into())
            .collect()
    } else {
        let len = header.width * header.depth;
        (0..rows)
            .map(|row| (512 + row * len) as u64)
            .collect::<Vec<_>>()
    };

    // Další kanály než průhlednost se nezobrazují.
    let used = header.channels.min(4);
    let mut line = vec![vec![0; header.width]; used];
    let samples: &mut [u8] = &mut image;
    let lines = samples.chunks_exact_mut(header.width * 4).rev().enumerate();
    for (y, out) in lines {
        for (channel, line) in line.iter_mut().enumerate() {
            let r = r.at(starts[channel * header.height + y])?;
            read_row(r, &header, line)?;
        }
        for (x, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let value = |channel: usize| line[channel][x];
            *out = match used {
                1 => gray(value(0)),
                2 => [value(0), value(0), value(0), value(1)],
                3 => [value(0), value(1), value(2), 255],
                _ => [value(0), value(1), value(2), value(3)],
            };
        }
    }
    let opaque = used % 2 == 1 || image.pixels().all(|p| p[3] == 255);
    Ok(Decoded::new(image, opaque))
}

/// Z šestnáctibitových hodnot stačí horní bajt.
fn read_row(mut r: Bytes, header: &Header, out: &mut [u8]) -> Result<()> {
    if !header.packed {
        let row = r.take(out.len() * header.depth)?;
        for (out, value) in out.iter_mut().zip(row.iter().step_by(header.depth)) {
            *out = *value;
        }
        return Ok(());
    }
    let mut rest = out;
    // Některé programy značku konce řádku vynechávají, rozhoduje proto jeho délka.
    while !rest.is_empty() {
        let code = r.take(header.depth)?[header.depth - 1];
        let count = usize::from(code & 0x7f);
        if count == 0 {
            return Err(truncated());
        }
        let (run, tail) = rest.split_at_mut(count.min(rest.len()));
        if code & 0x80 == 0 {
            run.fill(r.take(header.depth)?[0]);
        } else {
            for out in run {
                *out = r.take(header.depth)?[0];
            }
        }
        rest = tail;
    }
    Ok(())
}
