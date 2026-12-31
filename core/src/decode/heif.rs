//! HEIC, HEIF a AVIF.

use std::time::Duration;

use heifer::{FileTypeResult, Options};
use image::{RgbaImage, metadata::Orientation};

use super::{Decoded, Frame, MAX_MEMORY, Result};

pub fn is_supported(head: &[u8]) -> bool {
    // Obrazové sekvence knihovna podle značky odmítá, přehrát je ale umí.
    let sequence = matches!(head.get(8..12), Some(b"avis" | b"msf1" | b"hevc" | b"hevx"));
    sequence
        || matches!(
            heifer::check_file_type(head),
            FileTypeResult::Supported | FileTypeResult::MayBe
        )
}

fn options() -> Options {
    let mut options = Options::new().with_max_memory_bytes(MAX_MEMORY);
    // Nezvyklý barevný prostor je lepší ukázat nepřesně než vůbec.
    options.fallback_to_coded_color = true;
    options
}

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let frames = match heifer::read_sequence(data) {
        Ok(Some(sequence)) => sequence.frames.len(),
        _ => 0,
    };
    let (pixels, opaque) = match heifer::decode_srgb_rgba8(data, &options()) {
        Ok(image) => (
            RgbaImage::from_raw(image.width, image.height, image.data),
            !image.has_alpha,
        ),
        // Soubor jen se sekvencí nemá hlavní obrázek, stačí první snímek.
        Err(error) if frames > 0 => {
            let mut frames = heifer::decode_sequence_with_options(data, &options())
                .map_err(|e| e.to_string())?;
            let frame = frames.next().ok_or_else(|| error.to_string())?;
            let frame = frame.map_err(|e| e.to_string())?;
            (
                RgbaImage::from_raw(frame.width, frame.height, frame.to_rgba8()),
                !frame.has_alpha,
            )
        }
        Err(error) => return Err(error.to_string()),
    };
    Ok(Decoded {
        pixels: pixels.ok_or("invalid HEIF image")?,
        opaque,
        exif: heifer::read_metadata(data).ok().and_then(|m| m.exif),
        // Otočení ze souboru už dekodér provedl, to z EXIFu se podle normy nepoužije.
        orientation: Orientation::NoTransforms,
        animated: frames > 1,
    })
}

pub fn play(data: &[u8], emit: &mut dyn FnMut(Frame) -> bool) -> Result<()> {
    let Some(sequence) = heifer::read_sequence(data).map_err(|e| e.to_string())? else {
        return Ok(());
    };
    let frames =
        heifer::decode_sequence_with_options(data, &options()).map_err(|e| e.to_string())?;
    for (frame, info) in frames.zip(sequence.frames) {
        let frame = frame.map_err(|e| e.to_string())?;
        let pixels = RgbaImage::from_raw(frame.width, frame.height, frame.to_rgba8())
            .ok_or("invalid HEIF frame")?;
        let delay = Duration::try_from_secs_f64(info.duration).unwrap_or_default();
        if !emit((pixels, delay)) {
            break;
        }
    }
    Ok(())
}
