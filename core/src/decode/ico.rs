//! Ikony a kurzory Windows.

use image::ImageFormat;

use super::{Bytes, Decoded, Result, embedded};

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut data = data.to_vec();
    // Kurzor má stejný obsah jako ikona, liší se jen typem v hlavičce.
    if let Some(kind) = data.get_mut(2) {
        *kind = 1;
    }
    for mask in masks(&data).unwrap_or_default() {
        data[mask].fill(0);
    }
    embedded(&data, ImageFormat::Ico)
}

/// Masky obrázků, které mají vlastní průhlednost. Knihovna by podle nich smazala
/// i poloprůhledné stíny, Windows je v takovém případě nepoužívají.
fn masks(data: &[u8]) -> Result<Vec<std::ops::Range<usize>>> {
    let mut entries = Bytes::new(data);
    entries.take(4)?;
    let mut masks = Vec::new();
    for _ in 0..entries.u16_le()? {
        entries.take(12)?;
        let start = entries.u32_le()?;
        let mut r = entries.at(start.into())?;
        // Jiná hlavička než 40 bajtů dlouhá patří PNG nebo neobvyklým souborům.
        if r.u32_le()? != 40 {
            continue;
        }
        let (width, height) = (r.u32_le()? as usize, r.u32_le()? as usize / 2);
        r.take(2)?;
        if r.u16_le()? != 32 || width > 1024 || height > 1024 {
            continue;
        }
        let pixels = r.at(u64::from(start) + 40)?.take(width * height * 4)?;
        if pixels.iter().skip(3).step_by(4).any(|alpha| *alpha != 0) {
            let mask = start as usize + 40 + pixels.len();
            let end = mask + width.div_ceil(32) * 4 * height;
            masks.push(mask.min(data.len())..end.min(data.len()));
        }
    }
    Ok(masks)
}
