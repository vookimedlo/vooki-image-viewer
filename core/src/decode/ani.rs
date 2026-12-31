//! Animované kurzory Windows.

use std::time::Duration;

use super::{Bytes, Decoded, Frame, Result, ico};

struct Cursor<'a> {
    icons: Vec<&'a [u8]>,
    /// Pořadí ikon a doba zobrazení v šedesátinách sekundy.
    steps: Vec<(usize, u32)>,
}

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let cursor = parse(data)?;
    let (first, _) = cursor.steps.first().ok_or("cursor has no frames")?;
    Ok(Decoded {
        animated: cursor.steps.len() > 1,
        ..ico::decode(cursor.icons[*first])?
    })
}

pub fn play(data: &[u8], emit: &mut dyn FnMut(Frame) -> bool) -> Result<()> {
    let cursor = parse(data)?;
    for (index, jiffies) in cursor.steps {
        let delay = Duration::from_secs(jiffies.into()) / 60;
        if !emit((ico::decode(cursor.icons[index])?.pixels, delay)) {
            break;
        }
    }
    Ok(())
}

fn parse(data: &[u8]) -> Result<Cursor<'_>> {
    let mut r = Bytes::new(data);
    r.take(12)?;
    let (mut icons, mut rates, mut order) = (Vec::new(), Vec::new(), Vec::new());
    let mut default_rate = 0;
    let numbers = |chunk: &[u8]| -> Vec<u32> {
        let (words, _) = chunk.as_chunks::<4>();
        words.iter().copied().map(u32::from_le_bytes).collect()
    };
    while let Ok(id) = r.array::<4>() {
        if &id == b"LIST" {
            // Délka seznamu nebývá spolehlivá, jeho části se proto čtou rovnou.
            r.take(8)?;
            continue;
        }
        let len = r.u32_le()? as usize;
        let chunk = r.take(len)?;
        match &id {
            b"anih" => default_rate = numbers(chunk).get(7).copied().unwrap_or(0),
            b"rate" => rates = numbers(chunk),
            b"seq " => order = numbers(chunk),
            b"icon" => icons.push(chunk),
            _ => {}
        }
        // Části jsou zarovnané na sudou délku, poslední nemusí.
        if len % 2 == 1 && !r.is_empty() {
            r.take(1)?;
        }
    }
    if order.is_empty() {
        order = (0..icons.len() as u32).collect();
    }
    let steps = order.into_iter().enumerate().filter_map(|(step, index)| {
        let rate = rates.get(step).copied().unwrap_or(default_rate);
        ((index as usize) < icons.len()).then_some((index as usize, rate))
    });
    Ok(Cursor {
        steps: steps.collect(),
        icons,
    })
}
