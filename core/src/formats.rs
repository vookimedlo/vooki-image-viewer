//! Podporované formáty.

use std::path::Path;

pub struct Format {
    pub extensions: &'static [&'static str],
    pub name: &'static str,
}

macro_rules! formats {
    ($($name:literal: $($extension:literal)*,)*) => {
        &[$(Format { extensions: &[$($extension),*], name: $name }),*]
    };
}

/// Seřazené podle první přípony.
pub const FORMATS: &[Format] = formats! {
    "Windows Animated Cursor": "ani",
    "Sony Alpha RAW": "arw",
    "AV1 Image File Format": "avif" "avifs",
    "Windows Bitmap": "bmp" "dib",
    "Canon RAW 2": "cr2",
    "Digital Negative": "dng",
    "Epson RAW": "erf",
    "Farbfeld": "ff",
    "Graphics Interchange Format": "gif",
    "Radiance HDR": "hdr",
    "High Efficiency Image File Format": "heic" "heif" "heics" "hif",
    "Windows Icon": "ico",
    "Joint Photographic Experts Group": "jpg" "jpeg" "jpe" "jfif",
    "JPEG XL": "jxl",
    "Leaf RAW": "mos",
    "Konica Minolta RAW": "mrw",
    "Nikon RAW": "nef",
    "Olympus RAW": "orf",
    "Portable Arbitrary Map": "pam",
    "Portable Bitmap": "pbm",
    "Personal Computer Exchange": "pcx",
    "Pentax RAW": "pef",
    "Portable FloatMap": "pfm" "phm",
    "Portable Graymap": "pgm",
    "Softimage PIC": "pic",
    "Portable Network Graphics": "png" "apng",
    "Portable Anymap": "pnm",
    "Portable Pixmap": "ppm",
    "Adobe Photoshop": "psd" "psb",
    "Pixar Image Computer": "pxr",
    "Quite OK Image Format": "qoi",
    "Fujifilm RAW": "raf",
    "Sun Raster": "ras",
    "Panasonic RAW": "rw2",
    "Scitex Continuous Tone": "sct",
    "Silicon Graphics Image": "sgi" "rgb" "rgba" "bw",
    "Samsung RAW": "srw",
    "Scalable Vector Graphics": "svg" "svgz",
    "Targa": "tga",
    "Tagged Image File Format": "tif" "tiff",
    "PlayStation TIM": "tim",
    "Wireless Bitmap": "wbmp",
    "WebP": "webp",
    "Sigma RAW": "x3f",
    "X11 Bitmap": "xbm",
    "GIMP": "xcf",
    "X11 Pixmap": "xpm",
};

pub fn extensions() -> impl Iterator<Item = &'static str> {
    FORMATS.iter().flat_map(|f| f.extensions).copied()
}

pub fn is_supported(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| extensions().any(|x| x.eq_ignore_ascii_case(e)))
}

/// Filtr pro dialog Otevřít, např. `*.bmp;*.png`.
pub fn dialog_pattern() -> String {
    extensions()
        .map(|e| format!("*.{e}"))
        .collect::<Vec<_>>()
        .join(";")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extension_check_ignores_case() {
        assert!(is_supported(Path::new("a/B.JPG")));
        assert!(is_supported(Path::new("x.tiff")));
        assert!(!is_supported(Path::new("x.txt")));
        assert!(!is_supported(Path::new("jpg")));
    }

    #[test]
    fn list_is_sorted_without_duplicates() {
        assert!(FORMATS.is_sorted_by_key(|f| f.extensions[0]));
        let mut all: Vec<_> = extensions().collect();
        all.sort_unstable();
        assert!(all.windows(2).all(|pair| pair[0] != pair[1]));
    }

    #[test]
    fn packages_register_every_extension() {
        let windows = include_str!("../../packaging/windows/VookiImageViewer.wxs");
        let start = windows.split_once("Extensions = ").unwrap().1;
        let registered: Vec<_> = start.split_once("?>").unwrap().0.split(';').collect();
        assert!(extensions().eq(registered));

        let macos = include_str!("../../packaging/macos/Info.plist");
        for extension in extensions() {
            let line = format!("        <string>{extension}</string>\n");
            assert!(macos.contains(&line), "{extension}");
        }
    }
}
