//! Obrázek v paměti: otáčení, překlápění a vykreslení výřezu.

use fast_image_resize as fr;
use image::{RgbaImage, imageops};

use crate::view::Placement;

#[derive(Debug, Clone)]
pub struct Picture {
    pixels: RgbaImage,
    opaque: bool,
    /// Součet úprav: případné zrcadlení kolem svislé osy a po něm čtvrtobraty
    /// doprava. Dostane je i každý další snímek animace.
    mirrored: bool,
    turns: u8,
}

impl Picture {
    pub fn new(pixels: RgbaImage, opaque: bool) -> Self {
        Self {
            pixels,
            opaque,
            mirrored: false,
            turns: 0,
        }
    }

    #[cfg(test)]
    pub fn image(&self) -> &RgbaImage {
        &self.pixels
    }

    pub fn size(&self) -> (u32, u32) {
        self.pixels.dimensions()
    }

    /// Vymění pixely za další snímek animace a zachová otočení i překlopení.
    pub fn set_frame(&mut self, mut pixels: RgbaImage) {
        if self.mirrored {
            imageops::flip_horizontal_in_place(&mut pixels);
        }
        self.pixels = match self.turns {
            1 => imageops::rotate90(&pixels),
            2 => imageops::rotate180(&pixels),
            3 => imageops::rotate270(&pixels),
            _ => pixels,
        };
    }

    pub fn rotate_right(&mut self) {
        self.pixels = imageops::rotate90(&self.pixels);
        self.turns = (self.turns + 1) % 4;
    }

    pub fn rotate_left(&mut self) {
        self.pixels = imageops::rotate270(&self.pixels);
        self.turns = (self.turns + 3) % 4;
    }

    /// Překlopí kolem vodorovné osy, stejně jako „Flip horizontally“ v C++ verzi.
    pub fn flip_horizontally(&mut self) {
        imageops::flip_vertical_in_place(&mut self.pixels);
        self.turns = (6 - self.turns) % 4;
        self.mirrored = !self.mirrored;
    }

    /// Překlopí kolem svislé osy.
    pub fn flip_vertically(&mut self) {
        imageops::flip_horizontal_in_place(&mut self.pixels);
        self.turns = (4 - self.turns) % 4;
        self.mirrored = !self.mirrored;
    }

    /// Vyřízne a přeškáluje viditelnou část přesně na pixely obrazovky.
    pub fn render(&self, placement: &Placement) -> RgbaImage {
        let (_, _, width, height) = placement.dest;
        let (left, top, w, h) = placement.source;
        let mut out = RgbaImage::new(width, height);
        if (w, h) == (width as f64, height as f64) && left.fract() == 0.0 && top.fract() == 0.0 {
            let view = imageops::crop_imm(&self.pixels, left as u32, top as u32, width, height);
            imageops::replace(&mut out, &*view, 0, 0);
            return out;
        }
        let (iw, ih) = self.pixels.dimensions();
        let source = fr::images::ImageRef::new(iw, ih, self.pixels.as_raw(), fr::PixelType::U8x4)
            .expect("rozměry odpovídají bufferu");
        let mut target =
            fr::images::Image::from_slice_u8(width, height, &mut out, fr::PixelType::U8x4)
                .expect("rozměry odpovídají bufferu");
        let options = fr::ResizeOptions::new()
            .crop(left, top, w, h)
            .use_alpha(!self.opaque)
            .resize_alg(fr::ResizeAlg::Convolution(fr::FilterType::CatmullRom));
        fr::Resizer::new()
            .resize(&source, &mut target, &options)
            .expect("výřez leží uvnitř obrázku");
        drop(target);
        out
    }
}

#[cfg(test)]
mod tests {
    use image::Rgba;

    use super::*;
    use crate::view::View;

    const RED: Rgba<u8> = Rgba([255, 0, 0, 255]);

    /// Obrázek 4×2 s červeným levým horním rohem.
    fn sample() -> Picture {
        let mut p = RgbaImage::from_pixel(4, 2, Rgba([0, 0, 255, 255]));
        p.put_pixel(0, 0, RED);
        Picture::new(p, true)
    }

    fn red_at(p: &Picture) -> (u32, u32) {
        let (x, y, _) = p
            .pixels
            .enumerate_pixels()
            .find(|(.., c)| **c == RED)
            .unwrap();
        (x, y)
    }

    #[test]
    fn rotations_and_flips_move_the_corner() {
        let mut p = sample();
        p.rotate_right();
        assert_eq!((p.size(), red_at(&p)), ((2, 4), (1, 0)));
        p.rotate_left();
        assert_eq!((p.size(), red_at(&p)), ((4, 2), (0, 0)));
        p.flip_horizontally();
        assert_eq!(red_at(&p), (0, 1));
        p.flip_vertically();
        assert_eq!(red_at(&p), (3, 1));
    }

    #[test]
    fn next_frame_keeps_every_transformation() {
        let edits: [fn(&mut Picture); 4] = [
            Picture::rotate_right,
            Picture::rotate_left,
            Picture::flip_horizontally,
            Picture::flip_vertically,
        ];
        // Všechny trojice úprav: snímek dosazený potom musí vypadat stejně.
        for i in 0..64 {
            let mut p = sample();
            for step in [i % 4, i / 4 % 4, i / 16] {
                edits[step](&mut p);
            }
            let expected = p.pixels.clone();
            p.set_frame(sample().pixels);
            assert_eq!(p.pixels, expected, "kombinace {i}");
        }
    }

    #[test]
    fn one_to_one_render_is_exact() {
        let p = sample();
        let mut v = View::default();
        v.set_viewport(10.0, 10.0);
        v.set_image(4, 2);
        assert_eq!(p.render(&v.placement().unwrap()), p.pixels);
    }

    #[test]
    fn downscale_averages_instead_of_dropping_pixels() {
        let checker = RgbaImage::from_fn(400, 400, |x, y| {
            let c = if (x + y) % 2 == 0 { 255 } else { 0 };
            Rgba([c, c, c, 255])
        });
        let mut v = View::default();
        v.set_viewport(100.0, 100.0);
        v.set_image(400, 400);
        v.set_fit(true);
        let out = Picture::new(checker, true).render(&v.placement().unwrap());
        assert_eq!(out.dimensions(), (100, 100));
        let c = out.get_pixel(50, 50)[0];
        assert!(
            (118..=138).contains(&c),
            "šachovnice má zešednout, vyšlo {c}"
        );
    }
}
