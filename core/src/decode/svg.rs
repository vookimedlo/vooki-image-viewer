//! SVG, i komprimované.

use std::{path::Path, sync::LazyLock};

use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{FontdbResolver, Options, Resolvers, Tree},
};

use super::{Decoded, Result};

/// Větší předloha se při vykreslení zmenší.
const MAX_SIDE: f32 = 8192.0;

/// Písma systému stačí projít jednou, a to až pro první text.
static FONTS: LazyLock<FontdbResolver> = LazyLock::new(FontdbResolver::system);

pub fn is_supported(head: &[u8]) -> bool {
    if head.starts_with(b"\x1f\x8b") {
        return true;
    }
    let text = String::from_utf8_lossy(head);
    let text = text.trim_start_matches(|c: char| c == '\u{feff}' || c.is_whitespace());
    text.starts_with('<') && text.contains("<svg")
}

pub fn decode(data: &[u8], path: &Path) -> Result<Decoded> {
    let options = Options {
        resources_dir: path.parent().map(Path::to_path_buf),
        ..Options::default()
    };
    let resolvers = Resolvers {
        font: &*FONTS,
        ..Resolvers::default()
    };
    let tree = Tree::from_data(data, &options, &resolvers).map_err(|e| e.to_string())?;
    let size = tree.size();
    let scale = (MAX_SIDE / size.width().max(size.height())).min(1.0);
    let side = |v: f32| (v * scale).ceil().max(1.0) as u32;
    let (width, height) = (side(size.width()), side(size.height()));
    let mut pixmap = Pixmap::new(width, height).ok_or("invalid SVG size")?;
    resvg::render(
        &tree,
        Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let pixels = pixmap.take_demultiplied();
    let opaque = pixels.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let image = image::RgbaImage::from_raw(width, height, pixels).ok_or("invalid SVG size")?;
    Ok(Decoded::new(image, opaque))
}
