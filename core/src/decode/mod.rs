//! Formáty, které neumí knihovna `image`.
//!
//! Zvláštnosti formátů ANI, PFM, PIC, PSD, PXR, RAS, SCT, TIM a XCF jsou převzaté
//! z projektu KImageFormats (LGPL-2.0-or-later, <https://invent.kde.org/frameworks/kimageformats>).

mod ani;
mod heif;
mod ico;
mod jxl;
mod pcx;
mod pfm;
mod pic;
mod psd;
mod pxr;
mod ras;
mod raw;
mod sct;
mod sgi;
mod svg;
mod tim;
mod xcf;

use std::{io::Cursor, path::Path, time::Duration};

use image::{ImageDecoder, ImageFormat, RgbaImage, metadata::Orientation};

/// Strop paměti pro jeden obrázek, chrání před poškozenou hlavičkou.
pub(crate) const MAX_MEMORY: u64 = 4 << 30;
/// Kolik bajtů ze začátku souboru stačí k rozpoznání.
pub(crate) const HEAD: u64 = 16 << 10;

pub(crate) type Result<T, E = String> = std::result::Result<T, E>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Ani,
    Heif,
    Ico,
    Jxl,
    Pcx,
    Pfm,
    Pic,
    Psd,
    Pxr,
    Ras,
    Raw,
    Sct,
    Sgi,
    Svg,
    Tim,
    Xcf,
}

pub(crate) struct Decoded {
    pub pixels: RgbaImage,
    pub opaque: bool,
    /// Blok EXIF ve tvaru TIFF.
    pub exif: Option<Vec<u8>>,
    /// Otočení, které dekodér ještě neprovedl.
    pub orientation: Orientation,
    pub animated: bool,
}

impl Decoded {
    fn new(pixels: RgbaImage, opaque: bool) -> Self {
        Self {
            pixels,
            opaque,
            exif: None,
            orientation: Orientation::NoTransforms,
            animated: false,
        }
    }
}

/// Snímek animace s délkou zobrazení.
pub(crate) type Frame = (RgbaImage, Duration);

impl Kind {
    pub fn detect(head: &[u8], path: &Path) -> Option<Self> {
        // RAW bývá uvnitř TIFF, takže ho odliší jen přípona.
        let extension = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if raw::EXTENSIONS
            .iter()
            .any(|e| e.eq_ignore_ascii_case(extension))
        {
            return Some(Self::Raw);
        }
        let at = |offset: usize, magic: &[u8]| {
            head.get(offset..)
                .is_some_and(|rest| rest.starts_with(magic))
        };
        Some(match head {
            _ if at(0, b"RIFF") && at(8, b"ACON") => Self::Ani,
            _ if at(0, b"\0\0\x01\0") => Self::Ico,
            _ if at(0, b"\xff\x0a") || at(0, b"\0\0\0\x0cJXL \r\n\x87\n") => Self::Jxl,
            _ if at(4, b"ftyp") && heif::is_supported(head) => Self::Heif,
            _ if pcx::is_supported(head) => Self::Pcx,
            [b'P', b'F' | b'f' | b'H' | b'h', b'\n', ..] => Self::Pfm,
            _ if at(0, b"\x53\x80\xf6\x34") && at(88, b"PICT") => Self::Pic,
            _ if at(0, b"8BPS") => Self::Psd,
            _ if at(0, b"\x80\xe8\0\0") => Self::Pxr,
            _ if at(0, b"\x59\xa6\x6a\x95") => Self::Ras,
            _ if at(80, b"CT") && sct::is_supported(head) => Self::Sct,
            _ if sgi::is_supported(head) => Self::Sgi,
            _ if at(0, b"\x10\0\0\0") => Self::Tim,
            _ if at(0, b"gimp xcf ") => Self::Xcf,
            _ if svg::is_supported(head) => Self::Svg,
            _ => return None,
        })
    }

    pub fn decode(self, data: Vec<u8>, path: &Path) -> Result<Decoded> {
        match self {
            Self::Ani => ani::decode(&data),
            Self::Heif => heif::decode(&data),
            Self::Ico => ico::decode(&data),
            Self::Jxl => jxl::decode(&data),
            Self::Pcx => pcx::decode(&data),
            Self::Pfm => pfm::decode(&data),
            Self::Pic => pic::decode(&data),
            Self::Psd => psd::decode(&data),
            Self::Pxr => pxr::decode(&data),
            Self::Ras => ras::decode(&data),
            Self::Raw => raw::decode(data),
            Self::Sct => sct::decode(&data),
            Self::Sgi => sgi::decode(&data),
            Self::Svg => svg::decode(&data, path),
            Self::Tim => tim::decode(&data),
            Self::Xcf => xcf::decode(&data),
        }
    }

    /// Předá snímky animace, dokud o ně `emit` stojí.
    pub fn play(self, data: &[u8], emit: &mut dyn FnMut(Frame) -> bool) -> Result<()> {
        match self {
            Self::Ani => ani::play(data, emit),
            Self::Heif => heif::play(data, emit),
            Self::Jxl => jxl::play(data, emit),
            _ => Ok(()),
        }
    }
}

/// Postupné čtení z paměti, konec dat je chyba.
#[derive(Clone)]
struct Bytes<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> Bytes<'a> {
    fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Čtení od místa `pos` stejných dat.
    fn at(&self, pos: u64) -> Result<Self> {
        let pos = usize::try_from(pos)
            .ok()
            .filter(|pos| *pos <= self.data.len());
        Ok(Self {
            data: self.data,
            pos: pos.ok_or_else(truncated)?,
        })
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8]> {
        let end = self.pos.checked_add(len).ok_or_else(truncated)?;
        let part = self.data.get(self.pos..end).ok_or_else(truncated)?;
        self.pos = end;
        Ok(part)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N]> {
        Ok(self.take(N)?.try_into().expect("délka souhlasí"))
    }

    fn rest(&self) -> &'a [u8] {
        &self.data[self.pos..]
    }

    fn is_empty(&self) -> bool {
        self.rest().is_empty()
    }

    fn u8(&mut self) -> Result<u8> {
        Ok(self.array::<1>()?[0])
    }

    fn u16_be(&mut self) -> Result<u16> {
        self.array().map(u16::from_be_bytes)
    }

    fn u32_be(&mut self) -> Result<u32> {
        self.array().map(u32::from_be_bytes)
    }

    fn u64_be(&mut self) -> Result<u64> {
        self.array().map(u64::from_be_bytes)
    }

    fn u16_le(&mut self) -> Result<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn u32_le(&mut self) -> Result<u32> {
        self.array().map(u32::from_le_bytes)
    }
}

fn truncated() -> String {
    "unexpected end of file".into()
}

fn unsupported(what: &str) -> String {
    format!("unsupported {what}")
}

/// Ověří rozměry z hlavičky, `bytes` je potřeba paměti na jeden bod.
fn check_size(width: u32, height: u32, bytes: u64) -> Result<()> {
    if width == 0 || height == 0 {
        return Err("empty image".into());
    }
    if u64::from(width) * u64::from(height) > MAX_MEMORY / bytes {
        return Err(format!("image is too large ({width} × {height})"));
    }
    Ok(())
}

fn canvas(width: u32, height: u32) -> Result<RgbaImage> {
    check_size(width, height, 4)?;
    Ok(RgbaImage::new(width, height))
}

/// Obrázek z řádků po `stride` bajtech, `pixel` dostane řádek a sloupec.
fn from_rows(
    width: u32,
    height: u32,
    data: &[u8],
    stride: usize,
    pixel: impl Fn(&[u8], usize) -> [u8; 4],
) -> Result<RgbaImage> {
    let mut image = canvas(width, height)?;
    let needed = stride.checked_mul(height as usize);
    let data = needed
        .and_then(|len| data.get(..len))
        .ok_or_else(truncated)?;
    let rows = image.chunks_exact_mut(width as usize * 4);
    for (out, row) in rows.zip(data.chunks_exact(stride)) {
        for (x, out) in out.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            *out = pixel(row, x);
        }
    }
    Ok(image)
}

fn gray(v: u8) -> [u8; 4] {
    [v, v, v, 255]
}

fn to_byte(v: f32) -> u8 {
    (v * 255.0).round() as u8
}

/// Z lineárního světla do sRGB.
fn encode_srgb(v: f32) -> f32 {
    if v <= 0.003_130_8 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// Ze sRGB do lineárního světla.
fn decode_srgb(v: f32) -> f32 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// Vnořený obrázek v běžném formátu.
fn embedded(data: &[u8], format: ImageFormat) -> Result<Decoded> {
    let mut reader = image::ImageReader::with_format(Cursor::new(data), format);
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(MAX_MEMORY);
    reader.limits(limits);
    let mut decoder = reader.into_decoder().map_err(|e| e.to_string())?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let exif = decoder.exif_metadata().ok().flatten();
    let image = image::DynamicImage::from_decoder(decoder).map_err(|e| e.to_string())?;
    let opaque = !image.color().has_alpha();
    Ok(Decoded {
        exif,
        orientation,
        ..Decoded::new(image.into_rgba8(), opaque)
    })
}

#[cfg(test)]
mod tests;
