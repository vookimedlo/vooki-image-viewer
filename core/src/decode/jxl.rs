//! JPEG XL.

use std::time::Duration;

use image::RgbaImage;
use jxl_oxide::{AuxBoxData, EnumColourEncoding, JxlImage, Render, RenderingIntent};

use super::{Decoded, Frame, Result, canvas, check_size};

pub fn decode(data: &[u8]) -> Result<Decoded> {
    let image = open(data)?;
    let (pixels, opaque) = pixels(&image.render_frame(0).map_err(|e| e.to_string())?)?;
    let exif = match image.aux_boxes().first_exif() {
        Ok(AuxBoxData::Data(exif)) => Some(exif.payload().to_vec()),
        _ => None,
    };
    Ok(Decoded {
        exif,
        animated: image.num_loaded_keyframes() > 1,
        ..Decoded::new(pixels, opaque)
    })
}

pub fn play(data: &[u8], emit: &mut dyn FnMut(Frame) -> bool) -> Result<()> {
    let image = open(data)?;
    let tick = image
        .image_header()
        .metadata
        .animation
        .as_ref()
        .map_or(0.0, |a| {
            f64::from(a.tps_denominator) / f64::from(a.tps_numerator.max(1))
        });
    for i in 0..image.num_loaded_keyframes() {
        let frame = image.render_frame(i).map_err(|e| e.to_string())?;
        let delay = Duration::try_from_secs_f64(tick * f64::from(frame.duration()));
        if !emit((pixels(&frame)?.0, delay.unwrap_or_default())) {
            break;
        }
    }
    Ok(())
}

fn open(data: &[u8]) -> Result<JxlImage> {
    let mut image = JxlImage::builder().read(data).map_err(|e| e.to_string())?;
    check_size(image.width(), image.height(), 16)?;
    image.request_color_encoding(EnumColourEncoding::srgb(RenderingIntent::Relative));
    Ok(image)
}

/// Vrátí i to, jestli je obrázek neprůhledný. Otočení už je provedené.
fn pixels(frame: &Render) -> Result<(RgbaImage, bool)> {
    let mut stream = frame.stream();
    let (width, height) = (stream.width(), stream.height());
    let channels = stream.channels() as usize;
    let mut image = canvas(width, height)?;
    let mut samples = vec![0u8; width as usize * height as usize * channels];
    stream.write_to_buffer(&mut samples);
    let source = samples.chunks_exact(channels);
    for (out, pixel) in image.as_chunks_mut::<4>().0.iter_mut().zip(source) {
        *out = match *pixel {
            [v] => [v, v, v, 255],
            [v, a] => [v, v, v, a],
            [r, g, b] => [r, g, b, 255],
            [r, g, b, a, ..] => [r, g, b, a],
            [] => [0; 4],
        };
    }
    Ok((image, matches!(channels, 1 | 3)))
}
