//! Načtení obrázku z disku včetně otočení podle EXIF.

use std::{fmt, fs::File, io::Read, path::Path};

use image::{DynamicImage, ImageDecoder, ImageReader, Limits};

use crate::{
    animation::{Animation, Source},
    decode::{Decoded, HEAD, Kind, MAX_MEMORY},
    metadata::{self, Property},
    picture::Picture,
};

#[derive(Debug)]
pub struct Loaded {
    pub picture: Picture,
    pub file_size: u64,
    pub metadata: Vec<Property>,
    pub animation: Option<Animation>,
}

#[derive(Debug)]
pub struct LoadError(String);

impl fmt::Display for LoadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for LoadError {}

/// Formát se pozná podle obsahu, přípona rozhoduje jen u RAW a tam, kde obsah nestačí.
pub fn load(path: &Path) -> Result<Loaded, LoadError> {
    let err = |e: &dyn fmt::Display| LoadError(e.to_string());
    let mut file = File::open(path).map_err(|e| err(&e))?;
    let file_size = file.metadata().map_err(|e| err(&e))?.len();
    let mut head = Vec::new();
    let read = file.by_ref().take(HEAD).read_to_end(&mut head);
    read.map_err(|e| err(&e))?;
    if let Some(kind) = Kind::detect(&head, path) {
        file.read_to_end(&mut head).map_err(|e| err(&e))?;
        let decoded = kind.decode(head, path).map_err(|e| err(&e))?;
        return Ok(finish(decoded, kind, path, file_size));
    }

    // Další formáty se do knihovny přidají jen poprvé.
    image_extras::register();
    let mut reader = ImageReader::open(path)
        .and_then(|r| r.with_guessed_format())
        .map_err(|e| err(&e))?;
    let mut limits = Limits::default();
    limits.max_alloc = Some(MAX_MEMORY);
    reader.limits(limits);
    let format = reader.format();
    let mut decoder = reader.into_decoder().map_err(|e| err(&e))?;
    let orientation = decoder.orientation().map_err(|e| err(&e))?;
    // Bez metadat se obrázek obejde.
    let exif = decoder.exif_metadata().ok().flatten();
    let mut image = DynamicImage::from_decoder(decoder).map_err(|e| err(&e))?;
    image.apply_orientation(orientation);
    let opaque = !image.color().has_alpha();
    Ok(Loaded {
        picture: Picture::new(image.into_rgba8(), opaque),
        file_size,
        metadata: exif.map(metadata::parse).unwrap_or_default(),
        animation: format.and_then(|f| Animation::open(path, Source::Image(f), orientation)),
    })
}

fn finish(decoded: Decoded, kind: Kind, path: &Path, file_size: u64) -> Loaded {
    let mut image = DynamicImage::ImageRgba8(decoded.pixels);
    image.apply_orientation(decoded.orientation);
    let animation = decoded
        .animated
        .then(|| Animation::open(path, Source::Other(kind), decoded.orientation));
    Loaded {
        picture: Picture::new(image.into_rgba8(), decoded.opaque),
        file_size,
        metadata: decoded.exif.map(metadata::parse).unwrap_or_default(),
        animation: animation.flatten(),
    }
}

/// Velikost souboru pro člověka s desetinným oddělovačem `decimal`, např. `3,4 MB`.
pub fn format_size(bytes: u64, decimal: &str) -> String {
    const UNITS: [&str; 4] = ["B", "kB", "MB", "GB"];
    let mut value = bytes as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit < UNITS.len() - 1 {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{bytes} B")
    } else {
        format!("{value:.1} {}", UNITS[unit]).replace('.', decimal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_wins_over_extension() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("lez.jpg");
        image::RgbaImage::new(3, 2)
            .save_with_format(&p, image::ImageFormat::Png)
            .unwrap();
        let loaded = load(&p).unwrap();
        assert_eq!(loaded.picture.size(), (3, 2));
        assert!(loaded.file_size > 0);
    }

    #[test]
    fn broken_file_is_an_error() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("x.png");
        std::fs::write(&p, b"nic").unwrap();
        assert!(load(&p).is_err());
        assert!(load(&d.path().join("chybi.png")).is_err());
    }

    #[test]
    fn sizes() {
        assert_eq!(format_size(12, ","), "12 B");
        assert_eq!(format_size(3 * 1024 * 1024 + 420_000, ","), "3,4 MB");
    }
}
