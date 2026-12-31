//! Přehrávání animací. Snímky se dekódují průběžně ve vlastním vlákně, takže
//! dlouhá animace nezabere paměť celá.

use std::{
    fs::File,
    io::BufReader,
    path::Path,
    sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel},
    time::{Duration, Instant},
};

use image::{
    AnimationDecoder, DynamicImage, Frames, ImageFormat, ImageResult, RgbaImage,
    codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder},
    metadata::Orientation,
};

use crate::decode::Kind;

/// Kolik snímků čeká dopředu.
const AHEAD: usize = 2;
/// Kratší prodlevu soubory uvádějí omylem, prohlížeče ji berou jako desetinu sekundy.
const SHORTEST: Duration = Duration::from_millis(11);
const DEFAULT_DELAY: Duration = Duration::from_millis(100);
/// Jak brzy se zeptat znovu, když dekodér nestíhá.
const RETRY: Duration = Duration::from_millis(5);

/// Kdo soubor dekóduje.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    Image(ImageFormat),
    Other(Kind),
}

struct Frame {
    pixels: RgbaImage,
    delay: Duration,
}

/// Skončí-li, přestane i její vlákno.
#[derive(Debug)]
pub struct Animation {
    frames: Receiver<Frame>,
    /// Kdy vystřídat zobrazený snímek, dokud není znám první, chybí.
    due: Option<Instant>,
}

/// Co má UI udělat.
#[derive(Debug, Default)]
pub struct Step {
    pub pixels: Option<RgbaImage>,
    /// Za jak dlouho se zeptat znovu, nic znamená konec animace.
    pub wait: Option<Duration>,
}

impl Animation {
    /// Vrátí `None`, když soubor animaci obsahovat nemůže.
    pub(crate) fn open(path: &Path, source: Source, orientation: Orientation) -> Option<Self> {
        // GIF pozná počet snímků až při čtení, ostatní ho mají v hlavičce.
        if let Source::Image(format) = source
            && format != ImageFormat::Gif
            && !matches!(frames(path, format), Ok(Some(_)))
        {
            return None;
        }
        let (tx, rx) = sync_channel(AHEAD);
        let path = path.to_path_buf();
        std::thread::spawn(move || play(&path, source, orientation, &tx));
        Some(Self {
            frames: rx,
            due: None,
        })
    }

    /// Volá se při každém kreslení. První snímek nevrací, ten už je vidět.
    pub fn step(&mut self, now: Instant) -> Step {
        if let Some(due) = self.due
            && now < due
        {
            return Step {
                pixels: None,
                wait: Some(due - now),
            };
        }
        match self.frames.try_recv() {
            Ok(frame) => {
                let first = self.due.is_none();
                // Po zdržení se nedohání, jen se pokračuje dál.
                self.due =
                    Some(self.due.map_or(now, |due| due.max(now - frame.delay)) + frame.delay);
                Step {
                    pixels: (!first).then_some(frame.pixels),
                    wait: self.due.map(|due| due.saturating_duration_since(now)),
                }
            }
            Err(TryRecvError::Empty) => Step {
                pixels: None,
                wait: Some(RETRY),
            },
            Err(TryRecvError::Disconnected) => Step::default(),
        }
    }
}

/// Posílá snímky dokola, dokud o ně někdo stojí.
fn play(path: &Path, source: Source, orientation: Orientation, tx: &SyncSender<Frame>) {
    let emit = |pixels: RgbaImage, delay: Duration| {
        let mut image = DynamicImage::ImageRgba8(pixels);
        image.apply_orientation(orientation);
        let frame = Frame {
            pixels: image.into_rgba8(),
            delay: if delay < SHORTEST {
                DEFAULT_DELAY
            } else {
                delay
            },
        };
        tx.send(frame).is_ok()
    };
    // Poškozený konec souboru animaci jen zkrátí.
    match source {
        Source::Image(format) => loop {
            let Ok(Some(frames)) = frames(path, format) else {
                return;
            };
            let mut shown = 0;
            for frame in frames.map_while(Result::ok) {
                let delay = frame.delay().into();
                if !emit(frame.into_buffer(), delay) {
                    return;
                }
                shown += 1;
            }
            if shown < 2 {
                return;
            }
        },
        Source::Other(kind) => {
            let Ok(data) = std::fs::read(path) else {
                return;
            };
            loop {
                let mut shown = 0;
                let mut stopped = false;
                let _ = kind.play(&data, &mut |(pixels, delay)| {
                    shown += 1;
                    stopped = !emit(pixels, delay);
                    !stopped
                });
                if stopped || shown < 2 {
                    return;
                }
            }
        }
    }
}

fn frames(path: &Path, format: ImageFormat) -> ImageResult<Option<Frames<'static>>> {
    let file = BufReader::new(File::open(path)?);
    Ok(match format {
        ImageFormat::Gif => Some(GifDecoder::new(file)?.into_frames()),
        ImageFormat::WebP => {
            let decoder = WebPDecoder::new(file)?;
            decoder.has_animation().then(|| decoder.into_frames())
        }
        ImageFormat::Png => {
            let decoder = PngDecoder::new(file)?;
            if decoder.is_apng()? {
                Some(decoder.apng()?.into_frames())
            } else {
                None
            }
        }
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use image::{Delay, Rgba, codecs::gif::GifEncoder};

    use super::*;

    const GIF: Source = Source::Image(ImageFormat::Gif);

    fn gif(colors: &[u8], delay_ms: u32) -> tempfile::NamedTempFile {
        let file = tempfile::NamedTempFile::new().unwrap();
        let mut encoder = GifEncoder::new(file.reopen().unwrap());
        for c in colors {
            let pixels = RgbaImage::from_pixel(4, 2, Rgba([*c, 0, 0, 255]));
            let delay = Delay::from_numer_denom_ms(delay_ms, 1);
            let frame = image::Frame::from_parts(pixels, 0, 0, delay);
            encoder.encode_frame(frame).unwrap();
        }
        drop(encoder);
        file
    }

    /// Další krok, který není jen čekání na dekodér.
    fn settled(animation: &mut Animation, now: Instant) -> Step {
        loop {
            let step = animation.step(now);
            if step.wait != Some(RETRY) {
                return step;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    #[test]
    fn frames_follow_their_delays_and_repeat() {
        let file = gif(&[0, 255], 200);
        let mut a = Animation::open(file.path(), GIF, Orientation::Rotate90).unwrap();
        let start = Instant::now();
        let first = settled(&mut a, start);
        assert!(first.pixels.is_none());
        assert_eq!(first.wait, Some(Duration::from_millis(200)));

        let early = a.step(start + Duration::from_millis(150));
        assert_eq!(
            (early.pixels, early.wait),
            (None, Some(Duration::from_millis(50)))
        );

        for (at, red) in [(200, 255), (400, 0), (600, 255)] {
            let step = settled(&mut a, start + Duration::from_millis(at));
            let pixels = step.pixels.expect("další snímek");
            assert_eq!(pixels.dimensions(), (2, 4));
            assert_eq!(pixels.get_pixel(0, 0).0[0], red, "v čase {at}");
        }
    }

    #[test]
    fn single_frame_ends_and_zero_delay_is_replaced() {
        let still = gif(&[9], 0);
        let mut a = Animation::open(still.path(), GIF, Orientation::NoTransforms).unwrap();
        let now = Instant::now();
        assert_eq!(settled(&mut a, now).wait, Some(DEFAULT_DELAY));
        let end = settled(&mut a, now + DEFAULT_DELAY);
        assert!(end.pixels.is_none() && end.wait.is_none());

        let none = Animation::open(
            still.path(),
            Source::Image(ImageFormat::Bmp),
            Orientation::NoTransforms,
        );
        assert!(none.is_none());
    }
}
