//! Photoshop (PSD a PSB). Zobrazí se sloučený obrázek, který Photoshop ukládá
//! vedle vrstev.

use image::metadata::Orientation;
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use rayon::prelude::*;

use super::{Bytes, Decoded, Result, canvas, encode_srgb, to_byte, truncated, unsupported};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mode {
    Bitmap,
    Gray,
    Indexed,
    Rgb,
    Cmyk,
    /// Samostatné barvy, zobrazí se jako CMYK.
    Multichannel,
    Duotone,
    Lab,
}

struct Header {
    /// PSB má delší délky částí.
    big: bool,
    channels: usize,
    width: u32,
    height: u32,
    depth: u16,
    mode: Mode,
}

/// Části, které mají na vzhled vliv.
#[derive(Default)]
struct Resources<'a> {
    icc: Option<&'a [u8]>,
    exif: Option<&'a [u8]>,
    /// Průhledná barva palety.
    transparent: Option<u16>,
    /// Číslo prvního kanálu navíc, nula je průhlednost.
    first_alpha: Option<u32>,
    no_merged_image: bool,
}

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data);
    let header = header(&mut r)?;
    let palette = section(&mut r, false)?;
    let resources = resources(section(&mut r, false)?);
    if resources.no_merged_image {
        return Err("PSD was saved without the merged image".into());
    }
    let layers = section(&mut r, header.big)?;
    let alpha = resources
        .first_alpha
        .map_or_else(|| layers_have_alpha(layers, header.big), |id| id == 0);

    let color_channels = match header.mode {
        Mode::Bitmap | Mode::Gray | Mode::Indexed | Mode::Duotone => 1,
        Mode::Rgb | Mode::Lab => 3,
        Mode::Cmyk | Mode::Multichannel => 4,
    };
    let flat = matches!(header.mode, Mode::Bitmap | Mode::Indexed | Mode::Duotone);
    let alpha = alpha && !flat && header.channels > color_channels;
    let used = header.channels.min(color_channels + usize::from(alpha));
    if matches!(header.mode, Mode::Rgb | Mode::Lab) && used < 3 {
        return Err("PSD has too few channels".into());
    }

    let mut image = canvas(header.width, header.height)?;
    let planes = planes(&mut r, &header, used)?;
    let to_rgb = Converter::new(&header, palette, &resources);
    let row_len = header.width as usize * 4;
    image
        .par_chunks_exact_mut(row_len)
        .enumerate()
        .for_each(|(y, out)| {
            let rows: Vec<_> = planes.iter().map(|p| p.row(y)).collect();
            to_rgb.row(&rows, alpha, out.as_chunks_mut().0);
        });

    let exif = resources.exif.map(<[u8]>::to_vec);
    Ok(Decoded {
        orientation: exif
            .as_deref()
            .and_then(Orientation::from_exif_chunk)
            .unwrap_or(Orientation::NoTransforms),
        exif,
        ..Decoded::new(image, !alpha && resources.transparent.is_none())
    })
}

fn header(r: &mut Bytes) -> Result<Header> {
    r.take(4)?;
    let big = match r.u16_be()? {
        1 => false,
        2 => true,
        _ => return Err(unsupported("PSD version")),
    };
    r.take(6)?;
    let channels = r.u16_be()?.into();
    let (height, width) = (r.u32_be()?, r.u32_be()?);
    let depth = r.u16_be()?;
    let mode = match r.u16_be()? {
        0 => Mode::Bitmap,
        1 => Mode::Gray,
        2 => Mode::Indexed,
        3 => Mode::Rgb,
        4 => Mode::Cmyk,
        7 => Mode::Multichannel,
        8 => Mode::Duotone,
        9 => Mode::Lab,
        _ => return Err(unsupported("PSD color mode")),
    };
    let valid = match mode {
        Mode::Bitmap => depth == 1,
        Mode::Indexed => depth == 8,
        Mode::Gray | Mode::Rgb => matches!(depth, 8 | 16 | 32),
        _ => matches!(depth, 8 | 16),
    };
    if !valid || channels == 0 {
        return Err(unsupported("PSD pixel format"));
    }
    Ok(Header {
        big,
        channels,
        width,
        height,
        depth,
        mode,
    })
}

fn section<'a>(r: &mut Bytes<'a>, big: bool) -> Result<&'a [u8]> {
    let len = if big { r.u64_be()? } else { r.u32_be()?.into() };
    r.take(usize::try_from(len).map_err(|_| truncated())?)
}

/// Poškozený konec se vynechá, obrázek se bez něj obejde.
fn resources(data: &[u8]) -> Resources<'_> {
    let mut r = Bytes::new(data);
    let mut found = Resources::default();
    let mut next = || -> Result<(u16, &[u8])> {
        r.take(4)?;
        let id = r.u16_be()?;
        let name = usize::from(r.u8()?);
        // Jméno i data jsou zarovnané na sudou délku, u jména se počítá i jeho délka.
        r.take(name + (name + 1) % 2)?;
        let len = r.u32_be()? as usize;
        let data = r.take(len)?;
        if len % 2 == 1 && !r.is_empty() {
            r.take(1)?;
        }
        Ok((id, data))
    };
    while let Ok((id, data)) = next() {
        match id {
            1039 => found.icc = Some(data),
            1047 => found.transparent = Bytes::new(data).u16_be().ok(),
            1053 => found.first_alpha = Bytes::new(data).u32_be().ok(),
            1057 => found.no_merged_image = data.get(4) == Some(&0),
            1058 => found.exif = Some(data),
            _ => {}
        }
    }
    found
}

/// Průhlednost sloučeného obrázku prozradí záporný počet vrstev nebo zvláštní část.
fn layers_have_alpha(data: &[u8], big: bool) -> bool {
    let mut r = Bytes::new(data);
    let mut search = || -> Result<bool> {
        let layers = section(&mut r, big)?;
        if layers.first().is_some_and(|sign| sign & 0x80 != 0) {
            return Ok(true);
        }
        section(&mut r, false)?;
        loop {
            let long = &r.array::<4>()? == b"8B64";
            let id = r.array::<4>()?;
            if matches!(&id, b"Mt16" | b"Mt32" | b"Mtrn") {
                return Ok(true);
            }
            section(&mut r, long)?;
        }
    };
    search().unwrap_or(false)
}

/// Jeden kanál celého obrázku.
struct Plane<'a> {
    data: std::borrow::Cow<'a, [u8]>,
    stride: usize,
    depth: u16,
}

impl Plane<'_> {
    /// Hodnoty řádku od nuly do jedné, u indexů a bitů tak, jak jsou.
    fn row(&self, y: usize) -> Row<'_> {
        Row {
            data: &self.data[y * self.stride..][..self.stride],
            depth: self.depth,
        }
    }
}

struct Row<'a> {
    data: &'a [u8],
    depth: u16,
}

impl Row<'_> {
    fn get(&self, x: usize) -> f32 {
        match self.depth {
            8 => f32::from(self.data[x]) / 255.0,
            16 => f32::from(u16::from_be_bytes([self.data[x * 2], self.data[x * 2 + 1]])) / 65535.0,
            _ => {
                let bytes = self.data[x * 4..][..4].try_into().expect("čtyři bajty");
                f32::from_be_bytes(bytes)
            }
        }
    }
}

fn planes<'a>(r: &mut Bytes<'a>, header: &Header, used: usize) -> Result<Vec<Plane<'a>>> {
    let height = header.height as usize;
    let stride = (header.width as usize * usize::from(header.depth)).div_ceil(8);
    let size = stride * height;
    let depth = header.depth;
    match r.u16_be()? {
        0 => (0..used)
            .map(|_| {
                Ok(Plane {
                    data: r.take(size)?.into(),
                    stride,
                    depth,
                })
            })
            .collect(),
        1 => {
            // Nejdřív délky všech řádků všech kanálů, pak jejich data.
            let lengths = (0..header.channels * height)
                .map(|_| {
                    if header.big {
                        r.u32_be().map(|len| len as usize)
                    } else {
                        r.u16_be().map(usize::from)
                    }
                })
                .collect::<Result<Vec<_>>>()?;
            lengths
                .chunks(height)
                .take(used)
                .map(|lengths| {
                    let mut data = vec![0; size];
                    for (len, out) in lengths.iter().zip(data.chunks_exact_mut(stride)) {
                        unpack(r.take(*len)?, out);
                    }
                    Ok(Plane {
                        data: data.into(),
                        stride,
                        depth,
                    })
                })
                .collect()
        }
        _ => Err(unsupported("PSD compression")),
    }
}

/// `PackBits`. Krátká data nechají konec řádku nulový.
fn unpack(mut data: &[u8], mut out: &mut [u8]) {
    while let [head, rest @ ..] = data {
        let count = match head {
            0..=127 => usize::from(*head) + 1,
            128 => {
                data = rest;
                continue;
            }
            _ => 257 - usize::from(*head),
        };
        let count = count.min(out.len());
        let (run, tail) = std::mem::take(&mut out).split_at_mut(count);
        if *head < 128 {
            let count = count.min(rest.len());
            run[..count].copy_from_slice(&rest[..count]);
            data = &rest[count..];
        } else {
            let Some((value, rest)) = rest.split_first() else {
                return;
            };
            run.fill(*value);
            data = rest;
        }
        out = tail;
        if out.is_empty() {
            return;
        }
    }
}

type CmykTransform = dyn moxcms::TransformExecutor<u8> + Send + Sync;

struct Converter<'a> {
    mode: Mode,
    linear: bool,
    palette: &'a [u8],
    transparent: Option<u16>,
    cmyk: Option<std::sync::Arc<CmykTransform>>,
}

impl<'a> Converter<'a> {
    fn new(header: &Header, palette: &'a [u8], resources: &Resources) -> Self {
        let cmyk = (header.mode == Mode::Cmyk)
            .then(|| resources.icc.and_then(cmyk_transform))
            .flatten();
        Self {
            mode: header.mode,
            // S 32 bity na kanál se ukládá lineární světlo.
            linear: header.depth == 32,
            palette,
            transparent: resources.transparent,
            cmyk,
        }
    }

    fn row(&self, planes: &[Row], alpha: bool, out: &mut [[u8; 4]]) {
        match self.mode {
            Mode::Bitmap => {
                for (x, out) in out.iter_mut().enumerate() {
                    let black = planes[0].data[x / 8] >> (7 - x % 8) & 1 == 1;
                    *out = super::gray(if black { 0 } else { 255 });
                }
                return;
            }
            Mode::Indexed => {
                for (out, index) in out.iter_mut().zip(planes[0].data) {
                    let i = usize::from(*index);
                    let count = self.palette.len() / 3;
                    let part = |n| self.palette.get(n * count + i).copied().unwrap_or(0);
                    let hidden = self.transparent == Some((*index).into());
                    *out = [part(0), part(1), part(2), if hidden { 0 } else { 255 }];
                }
                return;
            }
            _ => {}
        }
        let (colors, alpha) = planes.split_at(planes.len() - usize::from(alpha));
        let mut inks = Vec::new();
        for (x, out) in out.iter_mut().enumerate() {
            let a = alpha.first().map_or(1.0, |row| row.get(x).clamp(0.0, 1.0));
            // Photoshop ukládá průhledná místa smíchaná s bílou.
            let color = |c: usize| {
                let white = if self.mode == Mode::Lab && c > 0 {
                    0.5
                } else {
                    1.0
                };
                let v = colors.get(c).map_or(1.0, |row| row.get(x));
                if a > 0.0 && a < 1.0 {
                    ((v - (1.0 - a) * white) / a).clamp(0.0, 1.0)
                } else {
                    v
                }
            };
            let rgb = match self.mode {
                Mode::Rgb => [color(0), color(1), color(2)],
                Mode::Lab => lab_to_rgb(color(0), color(1), color(2)),
                Mode::Cmyk | Mode::Multichannel if colors.len() > 1 => {
                    let light = [color(0), color(1), color(2), color(3)];
                    if self.cmyk.is_some() {
                        inks.extend(light.map(|v| 255 - to_byte(v)));
                    }
                    [0, 1, 2].map(|c| light[c] * light[3])
                }
                _ => [color(0); 3],
            };
            let rgb = rgb.map(|v| to_byte(if self.linear { encode_srgb(v) } else { v }));
            *out = [rgb[0], rgb[1], rgb[2], to_byte(a)];
        }
        if let Some(transform) = &self.cmyk {
            let mut rgb = vec![0; out.len() * 3];
            if transform.transform(&inks, &mut rgb).is_ok() {
                for (out, rgb) in out.iter_mut().zip(rgb.as_chunks::<3>().0) {
                    out[..3].copy_from_slice(rgb);
                }
            }
        }
    }
}

/// Bez použitelného profilu se barvy přepočtou jen přibližně.
fn cmyk_transform(icc: &[u8]) -> Option<std::sync::Arc<CmykTransform>> {
    let profile = ColorProfile::new_from_slice(icc).ok()?;
    if profile.color_space != DataColorSpace::Cmyk {
        return None;
    }
    profile
        .create_transform_8bit(
            Layout::Rgba,
            &ColorProfile::new_srgb(),
            Layout::Rgb,
            TransformOptions::default(),
        )
        .ok()
}

/// Složky Lab od nuly do jedné převede na sRGB.
fn lab_to_rgb(l: f32, a: f32, b: f32) -> [f32; 3] {
    let y = (l * 100.0 + 16.0) / 116.0;
    let x = (a * 255.0 - 128.0) / 500.0 + y;
    let z = y - (b * 255.0 - 128.0) / 200.0;
    let cube = |v: f32| {
        if v > 6.0 / 29.0 {
            v * v * v
        } else {
            (v - 16.0 / 116.0) / 7.787
        }
    };
    let (x, y, z) = (cube(x) * 0.9504, cube(y), cube(z) * 1.0888);
    [
        3.240_71 * x - 1.537_26 * y - 0.498_571 * z,
        -0.969_258 * x + 1.875_99 * y + 0.041_555_7 * z,
        0.055_635_2 * x - 0.203_996 * y + 1.057_07 * z,
    ]
    .map(|v| encode_srgb(v).clamp(0.0, 1.0))
}
