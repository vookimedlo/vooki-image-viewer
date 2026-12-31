use std::path::PathBuf;

use image::{DynamicImage, ImageReader};

use super::*;

const RED: [u8; 4] = [255, 0, 0, 255];
const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [0; 4];

/// Rozpozná formát podle obsahu a dekóduje ho.
fn read(data: &[u8]) -> Decoded {
    let path = Path::new("soubor");
    let kind = Kind::detect(data, path).expect("neznámý formát");
    kind.decode(data.to_vec(), path).unwrap()
}

fn colors(image: &RgbaImage) -> Vec<[u8; 4]> {
    image.pixels().map(|p| p.0).collect()
}

/// Spojí části souboru.
fn file(parts: &[&[u8]]) -> Vec<u8> {
    parts.concat()
}

fn be32(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_be_bytes()).collect()
}

fn le32(values: &[u32]) -> Vec<u8> {
    values.iter().flat_map(|v| v.to_le_bytes()).collect()
}

/// Žádné useknutí souboru nesmí shodit program.
fn survives_truncation(data: &[u8]) {
    let path = Path::new("soubor");
    let kind = Kind::detect(data, path).unwrap();
    for len in 0..data.len() {
        let _ = kind.decode(data[..len].to_vec(), path);
    }
}

#[test]
fn ras_packed_and_indexed() {
    // Pořadí barev je BGR, 0x80 je značka opakování.
    let packed = [0x80, 1, 0, 255, 255, 0x80, 2, 0, 255, 0x80, 1, 0, 255, 0];
    let header = be32(&[0x59a6_6a95, 2, 2, 24, 0, 2, 0, 0]);
    let decoded = read(&file(&[&header, &packed]));
    assert_eq!(colors(&decoded.pixels), [RED, BLUE, GREEN, GREEN]);
    assert!(decoded.opaque);

    let header = be32(&[0x59a6_6a95, 3, 1, 8, 0, 1, 1, 6]);
    let decoded = read(&file(&[&header, &[255, 0, 0, 0, 0, 255], &[0, 1, 0, 0]]));
    assert_eq!(colors(&decoded.pixels), [RED, BLUE, RED]);
    survives_truncation(&file(&[&header, &[255, 0, 0, 0, 0, 255], &[0, 1, 0, 0]]));
}

#[test]
fn pxr_rgb() {
    let mut data = vec![0; 512];
    data[..2].copy_from_slice(&[0x80, 0xe8]);
    for (at, value) in [(416, 2), (418, 1), (424, 14), (426, 2), (429, 2)] {
        data[at] = value;
    }
    data.extend([255, 0, 0, 0, 0, 255]);
    let decoded = read(&data);
    assert_eq!(decoded.pixels.dimensions(), (1, 2));
    assert_eq!(colors(&decoded.pixels), [RED, BLUE]);
    survives_truncation(&data);
}

#[test]
fn tim_with_palette() {
    let palette = [31u16, 31 << 5, 31 << 10].map(u16::to_le_bytes).concat();
    let data = file(&[
        &le32(&[0x10, 8, 12 + 6]),
        &[0, 0, 0, 0, 3, 0, 1, 0],
        &palette,
        &[0; 8],
        // Šířka je v šestnáctibitových slovech, nižší polovina bajtu je vlevo.
        &[1, 0, 1, 0, 0x10, 0x02],
    ]);
    let decoded = read(&data);
    assert_eq!(colors(&decoded.pixels), [RED, GREEN, BLUE, RED]);
    survives_truncation(&data);
}

#[test]
fn sct_planar_rows_and_direction() {
    let mut data = vec![0; 2048];
    data[80..82].copy_from_slice(b"CT");
    data[1025..1028].copy_from_slice(&[4, 0, 15]);
    data[1056..1068].copy_from_slice(b"+00000000001");
    data[1068..1080].copy_from_slice(b"+00000000002");
    data[1080] = 2;
    // Obrácená azurová, purpurová, žlutá a černá pro červený a modrý bod.
    data.extend([255, 0, 0, 0, 0, 255, 255, 255]);
    let decoded = read(&data);
    assert_eq!(colors(&decoded.pixels), [RED, BLUE]);
    assert_eq!(decoded.orientation, Orientation::FlipHorizontal);
    survives_truncation(&data);
}

#[test]
fn sgi_rows_and_missing_end_marks() {
    let header = |packed, depth, channels: u8| {
        let mut data = vec![0; 512];
        data[..12].copy_from_slice(&[1, 0xda, packed, depth, 0, 3, 0, 2, 0, 2, 0, channels]);
        data
    };
    // První řádek v souboru je spodní.
    let mut data = header(0, 1, 3);
    data.extend([255, 255, 0, 0, 0, 0, 0, 255, 0, 0, 255, 0]);
    assert_eq!(colors(&read(&data).pixels), [BLUE, GREEN, RED, RED]);
    survives_truncation(&data);

    let mut data = header(1, 2, 2);
    data.extend(be32(&[544, 544, 552, 544, 0, 0, 0, 0]));
    data.extend([0, 2, 9, 0, 0, 0, 0, 0]);
    data.extend([0, 0x82, 0, 1, 255, 0]);
    let decoded = read(&data);
    let bottom = [[9, 9, 9, 0], [9, 9, 9, 255]];
    assert_eq!(
        colors(&decoded.pixels),
        [[9; 4], [9; 4], bottom[0], bottom[1]]
    );
    assert!(!decoded.opaque);
    survives_truncation(&data);
}

#[test]
fn pcx_with_alpha() {
    let mut data = vec![0; 128];
    data[..12].copy_from_slice(&[10, 5, 1, 8, 0, 0, 0, 0, 1, 0, 0, 0]);
    data[65..67].copy_from_slice(&[4, 2]);
    data.extend([0xc2, 255, 0xc4, 0, 0, 0xc1, 255]);
    let decoded = read(&data);
    assert_eq!(colors(&decoded.pixels), [[255, 0, 0, 0], RED]);
    assert!(!decoded.opaque);
    survives_truncation(&data);
}

#[test]
fn pfm_variants() {
    let floats =
        |values: &[f32]| -> Vec<u8> { values.iter().flat_map(|v| v.to_le_bytes()).collect() };
    // Běžný PFM začíná spodním řádkem a obsahuje lineární světlo.
    let data = file(&[b"Pf\n# pozn\n1 2\n-1.0\n", &floats(&[0.0, 0.214_041_14])]);
    assert_eq!(colors(&read(&data).pixels), [gray(128), gray(0)]);
    survives_truncation(&data);

    let data = file(&[b"PF\n1\n2\n-1\n", &floats(&[9.0, 0.0, 0.0, 0.0, 0.0, 1.0])]);
    assert_eq!(colors(&read(&data).pixels), [RED, BLUE]);

    let data = file(&[b"PH\n1 1\n1\n", &[0x3c, 0, 0, 0, 0, 0]]);
    assert_eq!(colors(&read(&data).pixels), [RED]);
}

#[test]
fn pic_channels() {
    let mut data = vec![0; 88];
    data[..4].copy_from_slice(b"\x53\x80\xf6\x34");
    data.extend(b"PICT\0\x03\0\x01\0\0\0\0\0\x03\0\0");
    data.extend([1, 8, 2, 0xe0, 0, 8, 0, 0x10]);
    // Dva stejné body, jeden samostatný, pak průhlednost bez komprese.
    data.extend([129, 255, 0, 0, 0, 0, 0, 255, 255, 255, 0]);
    let decoded = read(&data);
    assert_eq!(colors(&decoded.pixels), [RED, RED, [0, 0, 255, 0]]);
    assert!(!decoded.opaque);
    survives_truncation(&data);
}

#[test]
fn ani_follows_its_order() {
    let icon = |color| {
        let mut data = std::io::Cursor::new(Vec::new());
        RgbaImage::from_pixel(1, 1, image::Rgba(color))
            .write_to(&mut data, ImageFormat::Ico)
            .unwrap();
        let mut data = data.into_inner();
        // V kurzoru je typ 2.
        data[2] = 2;
        file(&[
            b"icon",
            &le32(&[data.len() as u32]),
            &data,
            &vec![0; data.len() % 2],
        ])
    };
    let (red, blue) = (icon(RED), icon(BLUE));
    let data = file(&[
        b"RIFF\0\0\0\0ACON",
        b"anih",
        &le32(&[36, 36, 2, 3, 0, 0, 0, 0, 6, 3]),
        b"LIST",
        &le32(&[4]),
        b"INFO",
        b"seq ",
        &le32(&[12, 1, 0, 1]),
        b"rate",
        &le32(&[8, 60, 30]),
        b"LIST",
        &le32(&[(red.len() + blue.len() + 4) as u32]),
        b"fram",
        &red,
        &blue,
    ]);
    let decoded = read(&data);
    assert_eq!(colors(&decoded.pixels), [BLUE]);
    assert!(decoded.animated);
    let mut frames = Vec::new();
    Kind::Ani
        .play(&data, &mut |(pixels, delay)| {
            frames.push((pixels.get_pixel(0, 0).0, delay.as_millis()));
            true
        })
        .unwrap();
    assert_eq!(frames, [(BLUE, 1000), (RED, 500), (BLUE, 100)]);
    survives_truncation(&data);
}

#[test]
fn ico_keeps_soft_shadows() {
    let icon = |alpha: [u8; 2]| {
        file(&[
            &[0, 0, 1, 0, 1, 0, 2, 1, 0, 0, 1, 0, 32, 0],
            &le32(&[52, 22, 40, 2, 2, 0x0020_0001, 0, 12, 0, 0, 0, 0]),
            &[0, 0, 0, alpha[0], 0, 0, 255, alpha[1]],
            // Maska skrývá první bod.
            &[0x80, 0, 0, 0],
        ])
    };
    let data = icon([3, 255]);
    assert_eq!(colors(&read(&data).pixels), [[0, 0, 0, 3], RED]);
    survives_truncation(&data);
}

#[test]
fn svg_size_and_transparency() {
    let text = br##"<?xml version="1.0"?><svg xmlns="http://www.w3.org/2000/svg" width="2" height="1"><path fill="#f00" d="M0 0h1v1h-1z"/></svg>"##;
    let decoded = read(text);
    assert_eq!(colors(&decoded.pixels), [RED, CLEAR]);
    assert!(!decoded.opaque);

    let huge = br#"<svg xmlns="http://www.w3.org/2000/svg" width="99999" height="10"/>"#;
    assert_eq!(read(huge).pixels.dimensions(), (8192, 1));
}

/// Hlavička a prázdné části PSD, `resources` jsou i s hlavičkami.
fn psd(
    channels: u8,
    size: [u32; 2],
    depth: u8,
    mode: u8,
    palette: &[u8],
    resources: &[u8],
) -> Vec<u8> {
    file(&[
        b"8BPS\0\x01\0\0\0\0\0\0\0",
        &[channels],
        &be32(&size),
        &[0, depth, 0, mode],
        &be32(&[palette.len() as u32]),
        palette,
        &be32(&[resources.len() as u32]),
        resources,
    ])
}

#[test]
fn psd_color_modes() {
    let none = [0; 4];
    // Šířka dva body, řádky zabalené pomocí PackBits.
    let mut data = psd(3, [1, 2], 8, 3, &[], &[]);
    data.extend(file(&[
        &none,
        &[0, 1, 0, 3, 0, 2, 0, 3],
        &[1, 255, 0],
        &[255, 0],
        &[1, 0, 255],
    ]));
    assert_eq!(colors(&read(&data).pixels), [RED, BLUE]);
    survives_truncation(&data);

    let mut data = psd(4, [1, 1], 16, 4, &[], &[]);
    data.extend(file(&[&none, &[0, 0], &[255, 255, 0, 0, 0, 0, 255, 255]]));
    assert_eq!(colors(&read(&data).pixels), [RED]);

    let mut palette = vec![0; 768];
    palette[1] = 255;
    let transparent = b"8BIM\x04\x17\0\0\0\0\0\x02\0\x02";
    let mut data = psd(1, [1, 3], 8, 2, &palette, transparent);
    data.extend(file(&[&none, &[0, 0], &[1, 0, 2]]));
    let decoded = read(&data);
    assert_eq!(colors(&decoded.pixels), [RED, [0, 0, 0, 255], CLEAR]);
    assert!(!decoded.opaque);

    let mut data = psd(1, [1, 9], 1, 0, &[], &[]);
    data.extend(file(&[&none, &[0, 0], &[0x80, 0x80]]));
    let mut expected = [gray(255); 9];
    (expected[0], expected[8]) = (gray(0), gray(0));
    assert_eq!(colors(&read(&data).pixels), expected);
}

#[test]
fn psd_alpha_is_not_mixed_with_white() {
    // Záporný počet vrstev znamená průhlednost, poloprůhledná červená je smíchaná s bílou.
    let layers = file(&[&be32(&[6, 2]), &[0xff, 0xff]]);
    let mut data = psd(4, [1, 1], 8, 3, &[], &[]);
    data.extend(file(&[&layers, &[0, 0], &[255, 127, 127, 128]]));
    let decoded = read(&data);
    assert_eq!(colors(&decoded.pixels), [[255, 0, 0, 128]]);
    assert!(!decoded.opaque);

    let mut data = psd(4, [1, 1], 8, 3, &[], &[]);
    data.extend(file(&[&[0; 4], &[0, 0], &[255, 127, 127, 128]]));
    assert!(read(&data).opaque, "čtvrtý kanál je jen uložený výběr");
}

struct XcfLayer {
    size: [u32; 2],
    /// Typ podle GIMPu a zabalené body jediné dlaždice.
    kind: u32,
    pixels: Vec<u8>,
    /// Vlastnosti jako číslo a hodnoty.
    properties: Vec<(u32, Vec<u32>)>,
    mask: Option<Vec<u8>>,
}

fn solid(color: [u8; 4], properties: &[(u32, &[u32])]) -> XcfLayer {
    XcfLayer {
        size: [2, 1],
        kind: 1,
        pixels: color.iter().flat_map(|v| [1, *v]).collect(),
        properties: properties.iter().map(|(id, v)| (*id, v.to_vec())).collect(),
        mask: None,
    }
}

/// Obrázek 2 × 1 bod, vrstvy shora dolů.
fn xcf(layers: &[XcfLayer]) -> Vec<u8> {
    fn pixels(out: &mut Vec<u8>, size: [u32; 2], len: u32, data: &[u8]) {
        let at = out.len() as u32;
        out.extend(be32(&[size[0], size[1], len, at + 20, 0]));
        out.extend(be32(&[size[0], size[1], at + 36, 0]));
        out.extend(data);
    }
    let mut out = file(&[
        b"gimp xcf v003\0",
        &be32(&[2, 1, 0]),
        &be32(&[17, 1]),
        &[1],
        &[0; 8],
    ]);
    let table = out.len();
    out.resize(table + 4 * (layers.len() + 2), 0);
    for (i, layer) in layers.iter().enumerate() {
        let start = out.len() as u32;
        out[table + i * 4..][..4].copy_from_slice(&start.to_be_bytes());
        out.extend(be32(&[layer.size[0], layer.size[1], layer.kind, 2]));
        out.extend(b"v\0");
        for (id, values) in &layer.properties {
            out.extend(be32(&[*id, values.len() as u32 * 4]));
            out.extend(be32(values));
        }
        out.extend([0; 8]);
        let pointers = out.len();
        out.extend([0; 8]);
        let at = out.len() as u32;
        out[pointers..][..4].copy_from_slice(&at.to_be_bytes());
        let len = [3, 4, 1, 2, 1, 2][layer.kind as usize];
        pixels(&mut out, layer.size, len, &layer.pixels);
        if let Some(mask) = &layer.mask {
            let at = out.len() as u32;
            out[pointers + 4..][..4].copy_from_slice(&at.to_be_bytes());
            out.extend(be32(&[layer.size[0], layer.size[1], 2]));
            out.extend(b"m\0");
            out.extend([0; 8]);
            out.extend((at + 26).to_be_bytes());
            pixels(&mut out, layer.size, 1, mask);
        }
    }
    out
}

const OPACITY: u32 = 6;
const MODE: u32 = 7;
const VISIBLE: u32 = 8;
const OFFSETS: u32 = 15;
const GROUP: u32 = 29;
const PATH: u32 = 30;

#[test]
fn xcf_layers_are_composed() {
    let moved = solid(RED, &[(OFFSETS, &[1, 0])]);
    let hidden = solid(GREEN, &[(VISIBLE, &[0])]);
    let data = xcf(&[hidden, moved, solid(BLUE, &[])]);
    let decoded = read(&data);
    assert_eq!(colors(&decoded.pixels), [BLUE, RED]);
    assert!(decoded.opaque);
    survives_truncation(&data);

    // Staré režimy počítají přímo s uloženými hodnotami.
    let multiply = solid([128, 255, 0, 255], &[(MODE, &[3])]);
    let data = xcf(&[multiply, solid([200, 100, 50, 255], &[])]);
    assert_eq!(colors(&read(&data).pixels), [[100, 100, 0, 255]; 2]);

    let half = solid(RED, &[(OPACITY, &[51])]);
    let data = xcf(&[half, solid([0, 0, 0, 255], &[])]);
    assert_eq!(colors(&read(&data).pixels), [[51, 0, 0, 255]; 2]);
}

#[test]
fn xcf_mask_group_and_empty_image() {
    let mut masked = solid(RED, &[]);
    masked.mask = Some(vec![254, 255, 0]);
    let data = xcf(&[masked, solid(BLUE, &[])]);
    assert_eq!(colors(&read(&data).pixels), [RED, BLUE]);

    // Průhlednost skupiny platí až pro její složený obsah.
    let group = |mode| solid(CLEAR, &[(GROUP, &[]), (MODE, &[mode]), (OPACITY, &[0])]);
    let child = || solid(RED, &[(PATH, &[0, 0])]);
    for mode in [0, 61] {
        let data = xcf(&[group(mode), child(), solid(BLUE, &[])]);
        assert_eq!(colors(&read(&data).pixels), [BLUE; 2], "režim {mode}");
    }

    let decoded = read(&xcf(&[solid(RED, &[(VISIBLE, &[0])])]));
    assert_eq!(colors(&decoded.pixels), [CLEAR; 2]);
}

#[test]
fn raw_shows_the_largest_preview() {
    let jpeg = |width, height| {
        let mut data = std::io::Cursor::new(Vec::new());
        image::RgbImage::new(width, height)
            .write_to(&mut data, ImageFormat::Jpeg)
            .unwrap();
        data.into_inner()
    };
    // TIFF s jedinou značkou, otočením o 90 stupňů. Značka hlavičky je od Olympusu.
    let header = file(&[
        b"IIRO",
        &le32(&[8]),
        &[1, 0, 0x12, 1, 3, 0],
        &le32(&[1, 6, 0]),
    ]);
    let mut minolta = jpeg(48, 32);
    minolta[0] = 0;
    let lossless = b"\xff\xd8\xff\xc3\0\x11\x08\x20\0\x20\0\x03";
    let data = file(&[&header, &jpeg(16, 8), lossless, &minolta, &jpeg(8, 8)]);
    let path = Path::new("foto.ORF");
    let kind = Kind::detect(&data, path).unwrap();
    assert_eq!(kind, Kind::Raw);
    let decoded = kind.decode(data, path).unwrap();
    assert_eq!(decoded.pixels.dimensions(), (48, 32));
    assert_eq!(decoded.orientation, Orientation::Rotate90);
    assert!(kind.decode(header, path).is_err());
}

/// Porovná všechny vzorky z testů projektu KImageFormats s jejich předlohami:
/// `VOOKI_KDE=<složka autotests> cargo test kde_samples -- --ignored --nocapture`.
#[test]
#[ignore = "potřebuje vzorky z KImageFormats"]
fn kde_samples() {
    image_extras::register();
    let root = PathBuf::from(std::env::var("VOOKI_KDE").expect("VOOKI_KDE"));
    let only = std::env::var("VOOKI_FORMATY").unwrap_or_default();
    let folders = [
        "ani",
        "pic",
        "read/pcx",
        "read/pfm",
        "read/psd",
        "read/pxr",
        "read/ras",
        "read/rgb",
        "read/sct",
        "read/tim",
        "read/xcf",
        "read/jxl",
        "read/heic",
        "read/heif",
        "read/avif",
        "read/hej2",
        "read/avci",
    ];
    for folder in folders {
        if !only.is_empty() && !only.split(',').any(|f| folder.ends_with(f)) {
            continue;
        }
        let mut paths: Vec<_> = std::fs::read_dir(root.join(folder))
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|p| {
                let extension = p.extension().and_then(|e| e.to_str()).unwrap_or("");
                !matches!(extension, "png" | "tif" | "json" | "jpg")
            })
            .collect();
        paths.sort();
        for path in paths {
            let name = format!("{folder}/{}", path.file_name().unwrap().to_str().unwrap());
            let start = std::time::Instant::now();
            let loaded = match crate::loader::load(&path) {
                Ok(loaded) => loaded,
                Err(error) => {
                    println!("CHYBA    {name}: {error}");
                    continue;
                }
            };
            let time = start.elapsed().as_millis();
            if let Ok(output) = std::env::var("VOOKI_VYSTUP") {
                let file = format!("{}.png", name.replace('/', "_"));
                let image = loaded.picture.image();
                image.save(PathBuf::from(output).join(file)).unwrap();
            }
            println!(
                "{} {time:4} ms {name}",
                compare(&path, loaded.picture.image())
            );
        }
    }
}

fn compare(path: &Path, image: &RgbaImage) -> String {
    let notes = std::fs::read_to_string(format!("{}.json", path.display())).unwrap_or_default();
    let named: Vec<_> = notes
        .split('"')
        .filter(|part| [".png", ".tif"].iter().any(|e| part.ends_with(e)))
        .map(|name| path.with_file_name(name))
        .collect();
    let stem = path.file_stem().unwrap().to_str().unwrap();
    let plain = ["png", "tif"].map(|e| path.with_extension(e));
    let first = [path.with_file_name(format!("{stem}_1.png"))];
    let references = named.iter().chain(&plain).chain(&first);
    let mut results = Vec::new();
    for reference in references.filter(|p| p.exists()) {
        // Lineární předlohy se poznají podle jména profilu.
        let bytes = std::fs::read(reference).unwrap();
        let profile = bytes.windows(4).position(|w| w == b"iCCP");
        let name = profile.map_or(&[][..], |at| &bytes[at + 4..at + 44]);
        let linear = name.windows(3).any(|w| w.eq_ignore_ascii_case(b"lin"));
        let Ok(decoded) = ImageReader::open(reference).unwrap().decode() else {
            continue;
        };
        let expected = DynamicImage::into_rgba8(decoded);
        if expected.dimensions() != image.dimensions() {
            results.push(format!("ROZMĚR {:?}", expected.dimensions()));
            continue;
        }
        let (mut worst, mut sum) = (0, 0u64);
        for (a, b) in image.pixels().zip(expected.pixels()) {
            // Barva průhledného místa nehraje roli.
            for c in 0..4 {
                let shown = |p: &image::Rgba<u8>, v: f32| {
                    if c == 3 {
                        v
                    } else {
                        v * f32::from(p.0[3]) / 255.0
                    }
                };
                let mut wanted = f32::from(b.0[c]) / 255.0;
                if linear && c < 3 {
                    wanted = encode_srgb(wanted);
                }
                let got = f32::from(a.0[c]) / 255.0;
                let difference = ((shown(a, got) - shown(b, wanted)).abs() * 255.0) as u32;
                worst = worst.max(difference);
                sum += u64::from(difference);
            }
        }
        let average = sum as f64 / f64::from(image.width() * image.height() * 4);
        results.push(format!("max {worst:3} průměr {average:6.2}"));
    }
    if results.is_empty() {
        "bez předlohy".into()
    } else {
        results.sort();
        results.dedup();
        results.join(" / ")
    }
}
