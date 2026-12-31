//! GIMP. Viditelné vrstvy se složí stejně, jako je skládá GIMP.

mod blend;

use std::io::Read;

use half::f16;
use rayon::prelude::*;

use self::blend::{Mix, Space};
use super::{
    Bytes, Decoded, Result, canvas, check_size, decode_srgb, encode_srgb, to_byte, unsupported,
};

const TILE: usize = 64;
const PASS_THROUGH: u32 = 61;

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let mut r = Bytes::new(data);
    let file = File::read(&mut r)?;
    let mut offsets = Vec::new();
    loop {
        match file.pointer(&mut r)? {
            0 => break,
            offset => offsets.push(offset),
        }
    }
    let layers = offsets
        .into_iter()
        .map(|offset| Layer::read(&file, r.at(offset)?))
        .collect::<Result<Vec<_>>>()?;

    let mut picture = Canvas::new(file.width, file.height);
    picture.draw(&tree(layers), &file)?;

    let mut image = canvas(file.width, file.height)?;
    let pixels = image.as_chunks_mut::<4>().0.par_iter_mut();
    pixels
        .zip(&picture.pixels)
        .for_each(|(out, pixel)| *out = pixel.map(to_byte));
    let opaque = image.pixels().all(|p| p[3] == 255);
    Ok(Decoded::new(image, opaque))
}

#[derive(Clone, Copy)]
enum Sample {
    U8,
    U16,
    U32,
    Half,
    Float,
    Double,
}

impl Sample {
    fn len(self) -> usize {
        match self {
            Self::U8 => 1,
            Self::U16 | Self::Half => 2,
            Self::U32 | Self::Float => 4,
            Self::Double => 8,
        }
    }
}

struct File {
    version: u32,
    width: u32,
    height: u32,
    sample: Sample,
    linear: bool,
    compression: u8,
    palette: Vec<[u8; 3]>,
}

impl File {
    fn read(r: &mut Bytes) -> Result<Self> {
        r.take(9)?;
        let version = match r.array::<5>()? {
            [b'f', b'i', b'l', b'e', _] => 0,
            [b'v', digits @ .., _] => std::str::from_utf8(&digits)
                .ok()
                .and_then(|text| text.parse().ok())
                .ok_or("invalid XCF version")?,
            _ => return Err("invalid XCF header".into()),
        };
        let (width, height) = (r.u32_be()?, r.u32_be()?);
        check_size(width, height, 16)?;
        r.take(4)?;
        let precision = match (version, version >= 4) {
            (_, false) => 150,
            // Tyto verze číslovaly přesnost jinak.
            (..7, _) => match r.u32_be()? {
                0 => 150,
                1 => 250,
                2 => 300,
                3 => 500,
                4 => 600,
                other => other,
            },
            _ => r.u32_be()?,
        };
        let sample = match precision / 100 {
            1 => Sample::U8,
            2 => Sample::U16,
            3 => Sample::U32,
            5 => Sample::Half,
            6 => Sample::Float,
            7 => Sample::Double,
            _ => return Err(unsupported("XCF precision")),
        };
        let mut file = Self {
            version,
            width,
            height,
            sample,
            linear: precision % 100 == 0,
            compression: 0,
            palette: Vec::new(),
        };
        loop {
            let (id, len) = (r.u32_be()?, r.u32_be()?);
            match id {
                0 => return Ok(file),
                // Staré verze uvádějí délku palety chybně, platí počet barev.
                1 => {
                    let count = r.u32_be()? as usize;
                    let colors = r.take(count.saturating_mul(3))?;
                    file.palette = colors.as_chunks().0.to_vec();
                }
                17 => {
                    file.compression = r.u8()?;
                    r.take((len as usize).saturating_sub(1))?;
                }
                _ => {
                    r.take(len as usize)?;
                }
            }
        }
    }

    fn pointer(&self, r: &mut Bytes) -> Result<u64> {
        if self.version >= 11 {
            r.u64_be()
        } else {
            r.u32_be().map(u64::from)
        }
    }

    /// Jedna hodnota od nuly do jedné, tak jak je v souboru uložená.
    fn sample(&self, bytes: &[u8]) -> f32 {
        // Do verze 11 se ukládalo v pořadí bajtů počítače, prakticky vždy little endian.
        let little = self.version < 12;
        macro_rules! number {
            ($type:ty) => {{
                let bytes = bytes.try_into().expect("délka vzorku");
                if little {
                    <$type>::from_le_bytes(bytes)
                } else {
                    <$type>::from_be_bytes(bytes)
                }
            }};
        }
        match self.sample {
            Sample::U8 => f32::from(bytes[0]) / 255.0,
            Sample::U16 => f32::from(number!(u16)) / 65535.0,
            Sample::U32 => (f64::from(number!(u32)) / f64::from(u32::MAX)) as f32,
            Sample::Half => number!(f16).to_f32(),
            Sample::Float => number!(f32),
            Sample::Double => number!(f64) as f32,
        }
    }
}

struct Layer {
    /// Barvy podle GIMPu, liché typy mají průhlednost.
    kind: u32,
    x: i32,
    y: i32,
    visible: bool,
    group: bool,
    /// Zanoření ve skupinách, nejvyšší úroveň je jedna.
    depth: usize,
    mode: u32,
    mix: Mix,
    opacity: f32,
    tiles: Option<Tiles>,
    mask: Option<Tiles>,
}

impl Layer {
    fn read(file: &File, mut r: Bytes) -> Result<Self> {
        r.take(8)?;
        let kind = r.u32_be()?;
        skip_name(&mut r)?;
        let mut layer = Self {
            kind,
            x: 0,
            y: 0,
            visible: true,
            group: false,
            depth: 1,
            mode: 0,
            mix: Mix::default_for(0),
            opacity: 1.0,
            tiles: None,
            mask: None,
        };
        let mut apply_mask = true;
        let (mut composite, mut composite_space, mut blend_space) = (0, 0, 0);
        loop {
            let (id, len) = (r.u32_be()?, r.u32_be()?);
            let mut value = Bytes::new(r.take(len as usize)?);
            // Záporné číslo znamená výchozí volbu, kterou GIMP zapsal i s výsledkem.
            let mut choice = || value.u32_be().map(|v| (v as i32).unsigned_abs());
            match id {
                0 => break,
                6 => layer.opacity = choice()?.min(255) as f32 / 255.0,
                7 => layer.mode = choice()?,
                8 => layer.visible = choice()? != 0,
                11 => apply_mask = choice()? != 0,
                15 => {
                    layer.x = value.u32_be()? as i32;
                    layer.y = value.u32_be()? as i32;
                }
                29 => layer.group = true,
                30 => layer.depth = (len as usize / 4).max(1),
                33 => layer.opacity = f32::from_be_bytes(value.array()?).clamp(0.0, 1.0),
                35 => composite = choice()?,
                36 => composite_space = choice()?,
                37 => blend_space = choice()?,
                _ => {}
            }
        }
        layer.mix = Mix::default_for(layer.mode).with(composite, composite_space, blend_space);
        if !layer.visible {
            return Ok(layer);
        }
        let (pixels, mask) = (file.pointer(&mut r)?, file.pointer(&mut r)?);
        if !layer.group {
            layer.tiles = Some(Tiles::read(file, r.at(pixels)?)?);
        }
        if mask != 0 && apply_mask {
            let mut r = r.at(mask)?;
            r.take(8)?;
            skip_name(&mut r)?;
            while r.u32_be()? != 0 {
                let len = r.u32_be()?;
                r.take(len as usize)?;
            }
            r.take(4)?;
            let pixels = file.pointer(&mut r)?;
            layer.mask = Some(Tiles::read(file, r.at(pixels)?)?);
        }
        Ok(layer)
    }
}

fn skip_name(r: &mut Bytes) -> Result<()> {
    let len = r.u32_be()?;
    r.take(len as usize)?;
    Ok(())
}

/// Vrstva se svými podvrstvami, obojí shora dolů.
struct Node {
    layer: Layer,
    children: Vec<Node>,
}

fn tree(layers: Vec<Layer>) -> Vec<Node> {
    fn level(
        layers: &mut std::iter::Peekable<std::vec::IntoIter<Layer>>,
        depth: usize,
    ) -> Vec<Node> {
        let mut nodes = Vec::new();
        while let Some(layer) = layers.next_if(|layer| layer.depth >= depth) {
            // Podvrstvy jsou v souboru hned za svou skupinou.
            let children = if layer.group {
                level(layers, depth + 1)
            } else {
                Vec::new()
            };
            nodes.push(Node { layer, children });
        }
        nodes
    }
    level(&mut layers.into_iter().peekable(), 1)
}

/// Rozbalené dlaždice, řádek po řádku.
struct Tiles {
    width: usize,
    height: usize,
    /// Bajtů na bod.
    len: usize,
    tiles: Vec<Vec<u8>>,
}

impl Tiles {
    fn read(file: &File, mut r: Bytes) -> Result<Self> {
        let (width, height, len) = (r.u32_be()?, r.u32_be()?, r.u32_be()? as usize);
        check_size(width, height, len.max(1) as u64)?;
        if len == 0 || len > 4 * file.sample.len() || len % file.sample.len() != 0 {
            return Err(unsupported("XCF pixel size"));
        }
        let level = file.pointer(&mut r)?;
        let mut r = r.at(level)?;
        r.take(8)?;
        let (width, height) = (width as usize, height as usize);
        let mut starts = Vec::new();
        for y in (0..height).step_by(TILE) {
            for x in (0..width).step_by(TILE) {
                let area = (width - x).min(TILE) * (height - y).min(TILE);
                let start = file.pointer(&mut r)?;
                starts.push((r.at(start)?, area));
            }
        }
        let tiles = starts
            .into_par_iter()
            .map(|(r, area)| unpack(file.compression, r.rest(), area, len))
            .collect::<Result<_>>()?;
        Ok(Self {
            width,
            height,
            len,
            tiles,
        })
    }

    fn get(&self, x: usize, y: usize) -> Option<&[u8]> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let tile = &self.tiles[y / TILE * self.width.div_ceil(TILE) + x / TILE];
        let row = (self.width - x / TILE * TILE).min(TILE);
        let at = (y % TILE * row + x % TILE) * self.len;
        Some(&tile[at..at + self.len])
    }
}

fn unpack(compression: u8, data: &[u8], area: usize, len: usize) -> Result<Vec<u8>> {
    let mut tile = vec![0; area * len];
    match compression {
        0 => tile.copy_from_slice(Bytes::new(data).take(area * len)?),
        1 => {
            let mut r = Bytes::new(data);
            for plane in 0..len {
                unpack_plane(&mut r, &mut tile[plane..], area, len)?;
            }
        }
        2 => flate2::read::ZlibDecoder::new(data)
            .read_exact(&mut tile)
            .map_err(|e| e.to_string())?,
        _ => return Err(unsupported("XCF compression")),
    }
    Ok(tile)
}

/// Každý bajt bodu je zabalený zvlášť.
fn unpack_plane(r: &mut Bytes, out: &mut [u8], area: usize, step: usize) -> Result<()> {
    let mut done = 0;
    while done < area {
        let code = usize::from(r.u8()?);
        let repeat = code < 128;
        let count = match if repeat { code + 1 } else { 256 - code } {
            128 => r.u16_be()?.into(),
            count => count,
        };
        if count > area - done {
            return Err("XCF run exceeds the tile".into());
        }
        let target = out[done * step..].iter_mut().step_by(step).take(count);
        if repeat {
            let value = r.u8()?;
            target.for_each(|out| *out = value);
        } else {
            for (out, value) in target.zip(r.take(count)?) {
                *out = *value;
            }
        }
        done += count;
    }
    Ok(())
}

/// Barvy jsou v sRGB od nuly do jedné, průhlednost do nich není vynásobená.
#[derive(Clone)]
struct Canvas {
    width: usize,
    pixels: Vec<[f32; 4]>,
}

impl Canvas {
    fn new(width: u32, height: u32) -> Self {
        Self {
            width: width as usize,
            pixels: vec![[0.0; 4]; width as usize * height as usize],
        }
    }

    fn draw(&mut self, nodes: &[Node], file: &File) -> Result<()> {
        for Node { layer, children } in nodes.iter().rev() {
            if !layer.visible {
                continue;
            }
            if !layer.group {
                if let Some(tiles) = &layer.tiles {
                    self.blend(layer, file, |x, y| {
                        let x = usize::try_from(x as i64 - i64::from(layer.x)).ok()?;
                        let y = usize::try_from(y as i64 - i64::from(layer.y)).ok()?;
                        Some(color(file, layer.kind, tiles.get(x, y)?))
                    });
                }
            } else if layer.mode == PASS_THROUGH {
                let before = self.clone();
                self.draw(children, file)?;
                self.fade(&before, layer, file);
            } else {
                let mut group = Self::new(file.width, file.height);
                group.draw(children, file)?;
                self.blend(layer, file, |x, y| Some(group.pixels[y * group.width + x]));
            }
        }
        Ok(())
    }

    fn blend(
        &mut self,
        layer: &Layer,
        file: &File,
        source: impl Fn(usize, usize) -> Option<[f32; 4]> + Sync,
    ) {
        let rows = self.pixels.par_chunks_exact_mut(self.width).enumerate();
        rows.for_each(|(y, row)| {
            for (x, under) in row.iter_mut().enumerate() {
                let over = source(x, y);
                // Mimo vrstvu podklad zůstává, jen ořez na vrstvu ho smaže.
                let Some(over) = over else {
                    if layer.mix.clips_backdrop() {
                        under[3] = 0.0;
                    }
                    continue;
                };
                let strength = layer.opacity * mask(layer, file, x, y);
                *under = layer.mix.apply(*under, over, strength, (x, y));
            }
        });
    }

    /// Průhlednost skupiny, která propouští podklad.
    fn fade(&mut self, before: &Self, layer: &Layer, file: &File) {
        if layer.opacity >= 1.0 && layer.mask.is_none() {
            return;
        }
        let width = self.width;
        let pixels = self.pixels.par_iter_mut().zip(&before.pixels).enumerate();
        pixels.for_each(|(i, (after, before))| {
            let strength = layer.opacity * mask(layer, file, i % width, i / width);
            let alpha = before[3] + (after[3] - before[3]) * strength;
            for c in 0..3 {
                let (old, new) = (before[c] * before[3], after[c] * after[3]);
                if alpha > 0.0 {
                    after[c] = (old + (new - old) * strength) / alpha;
                }
            }
            after[3] = alpha;
        });
    }
}

fn mask(layer: &Layer, file: &File, x: usize, y: usize) -> f32 {
    let Some(mask) = &layer.mask else {
        return 1.0;
    };
    let x = usize::try_from(x as i64 - i64::from(layer.x));
    let y = usize::try_from(y as i64 - i64::from(layer.y));
    let (Ok(x), Ok(y)) = (x, y) else {
        return 0.0;
    };
    let value = mask
        .get(x, y)
        .map(|bytes| file.sample(&bytes[..file.sample.len()]));
    value.unwrap_or(0.0)
}

/// Bod vrstvy převedený do sRGB.
fn color(file: &File, kind: u32, bytes: &[u8]) -> [f32; 4] {
    let len = file.sample.len();
    let part = |i: usize| bytes.get(i * len..(i + 1) * len).map(|b| file.sample(b));
    let light = |i: usize| {
        let v = part(i).unwrap_or(0.0);
        if file.linear { encode_srgb(v) } else { v }
    };
    let has_alpha = kind % 2 == 1;
    let alpha = |i| if has_alpha { part(i) } else { None }.unwrap_or(1.0);
    match kind {
        0 | 1 => [light(0), light(1), light(2), alpha(3)],
        2 | 3 => {
            let v = light(0);
            [v, v, v, alpha(1)]
        }
        _ => {
            let color = file.palette.get(usize::from(bytes[0])).copied();
            let [r, g, b] = color.unwrap_or_default().map(|v| f32::from(v) / 255.0);
            [r, g, b, alpha(1)]
        }
    }
}

fn convert(color: [f32; 3], from: Space, to: Space) -> [f32; 3] {
    match (from, to) {
        (Space::Perceptual, Space::Linear) => color.map(decode_srgb),
        (Space::Linear, Space::Perceptual) => color.map(encode_srgb),
        _ => color,
    }
}
