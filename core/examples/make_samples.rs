//! Vyrobí zkušební obrázky: `cargo run -p vooki-core --example make_samples -- <složka>`.

use std::{fs, io::Cursor, path::PathBuf};

use image::{DynamicImage, ImageFormat, Rgb, RgbImage, Rgba, RgbaImage};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = PathBuf::from(std::env::args().nth(1).ok_or("chybí cílová složka")?);
    let nested = dir.join("Dovolená").join("Den 1");
    fs::create_dir_all(&nested)?;
    fs::create_dir_all(dir.join("Prázdná"))?;

    // Tenké soustředné kruhy odhalí špatné zmenšování jako moaré.
    let photo = RgbImage::from_fn(6000, 4000, |x, y| {
        let (dx, dy) = (x as f32 - 3000.0, y as f32 - 2000.0);
        let ring = ((dx * dx + dy * dy).sqrt() / 9.0).sin() * 60.0;
        let r = 60.0 + x as f32 / 6000.0 * 130.0 + ring;
        let g = 60.0 + y as f32 / 4000.0 * 130.0 + ring;
        Rgb([r as u8, g as u8, (130.0 + ring) as u8])
    });
    photo.save(dir.join("foto10 velká 24 MP.jpg"))?;

    // Čtverec 1:1 s mřížkou po pixelu ukáže, jestli je obraz ostrý.
    let grid = RgbaImage::from_fn(400, 300, |x, y| match (x / 100 + y / 100) % 2 {
        0 if (x + y) % 2 == 0 => Rgba([255, 255, 255, 255]),
        0 => Rgba([0, 0, 0, 255]),
        _ => Rgba([(x / 2) as u8, 120, (y / 2) as u8, 255]),
    });
    grid.save(dir.join("foto2 mřížka.png"))?;

    let alpha = RgbaImage::from_fn(500, 500, |x, _| Rgba([255, 120, 0, (x / 2) as u8]));
    alpha.save(dir.join("foto3 průhledná.png"))?;
    for (name, format) in [
        ("a.gif", ImageFormat::Gif),
        ("b.webp", ImageFormat::WebP),
        ("c.bmp", ImageFormat::Bmp),
        ("d.tiff", ImageFormat::Tiff),
        ("e.qoi", ImageFormat::Qoi),
        ("f.tga", ImageFormat::Tga),
    ] {
        DynamicImage::from(grid.clone()).save_with_format(nested.join(name), format)?;
    }

    // Na šířku uložená fotka s EXIF orientací 6 se má zobrazit na výšku,
    // zelený pruh nahoře.
    let side = RgbImage::from_fn(900, 600, |x, _| match x {
        0..100 => Rgb([0, 200, 80]),
        _ => Rgb([70, 90, 160]),
    });
    let mut jpeg = Vec::new();
    side.write_to(&mut Cursor::new(&mut jpeg), ImageFormat::Jpeg)?;
    let exif: &[u8] =
        b"\xFF\xE1\x00\x22Exif\0\0II*\0\x08\0\0\0\x01\0\x12\x01\x03\0\x01\0\0\0\x06\0\0\0\0\0\0\0";
    jpeg.splice(2..2, exif.iter().copied());
    fs::write(dir.join("foto1 EXIF na výšku.jpg"), jpeg)?;

    fs::write(dir.join("rozbitý.png"), b"tohle neni obrazek")?;
    fs::write(dir.join("poznámky.txt"), b"nema byt videt")?;
    Ok(())
}
