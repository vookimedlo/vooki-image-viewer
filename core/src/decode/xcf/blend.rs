//! Režimy prolnutí vrstev. Čísla a vzorce odpovídají režimům GIMPu.

use super::convert;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Space {
    Linear,
    Perceptual,
}

/// Co zbude tam, kde se vrstva s podkladem nepřekrývá.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Composite {
    Union,
    ClipToBackdrop,
    ClipToLayer,
    Intersection,
    /// Chování GIMPu do verze 2.8.
    Legacy,
}

#[derive(Debug, Clone, Copy)]
pub struct Mix {
    mode: u32,
    composite: Composite,
    composite_space: Space,
    blend_space: Space,
}

impl Mix {
    pub fn default_for(mode: u32) -> Self {
        let legacy = mode <= 22 && mode != 1;
        Self {
            mode,
            composite: match mode {
                0 | 1 | 2 | 28 | 29 => Composite::Union,
                _ if legacy => Composite::Legacy,
                _ => Composite::ClipToBackdrop,
            },
            composite_space: if legacy {
                Space::Perceptual
            } else {
                Space::Linear
            },
            blend_space: match mode {
                23 | 30..=36 | 41 | 56 => Space::Linear,
                _ => Space::Perceptual,
            },
        }
    }

    /// Volby uložené u vrstvy, nula znamená, že chybí. Staré režimy je nemají.
    pub fn with(mut self, composite: u32, composite_space: u32, blend_space: u32) -> Self {
        if self.mode <= 22 && self.mode != 1 {
            return self;
        }
        self.composite = match composite {
            1 => Composite::Union,
            2 => Composite::ClipToBackdrop,
            3 => Composite::ClipToLayer,
            4 => Composite::Intersection,
            _ => self.composite,
        };
        let space = |value, default| match value {
            1 => Space::Linear,
            2 => Space::Perceptual,
            _ => default,
        };
        self.composite_space = space(composite_space, self.composite_space);
        self.blend_space = space(blend_space, self.blend_space);
        self
    }

    pub fn clips_backdrop(self) -> bool {
        matches!(
            self.composite,
            Composite::ClipToLayer | Composite::Intersection
        )
    }

    /// Položí bod vrstvy na podklad, obojí v sRGB.
    pub fn apply(
        self,
        under: [f32; 4],
        over: [f32; 4],
        strength: f32,
        place: (usize, usize),
    ) -> [f32; 4] {
        let [r, g, b, under_alpha] = under;
        let backdrop = [r, g, b];
        let [r, g, b, over_alpha] = over;
        let layer = [r, g, b];
        let mut alpha = over_alpha * strength;
        match self.mode {
            1 => alpha = if noise(place) < alpha { 1.0 } else { 0.0 },
            2 | 29 => {
                // Vrstva pod podkladem je totéž co podklad nad vrstvou.
                let below = [layer[0], layer[1], layer[2], alpha];
                return Self::default_for(0).apply(below, under, 1.0, place);
            }
            22 | 57 => return erase_color(under, layer, alpha),
            58 => return with_alpha(backdrop, under_alpha * (1.0 - alpha)),
            59 => {
                let sum = (under_alpha + alpha).min(1.0);
                let ratio = if sum > 0.0 { alpha / sum } else { 0.0 };
                return with_alpha(lerp(backdrop, layer, ratio.min(1.0)), sum);
            }
            60 => return with_alpha(backdrop, (under_alpha - alpha).max(0.0)),
            _ => {}
        }
        // Obvyklé případy bez převodů.
        if alpha <= 0.0 && !self.clips_backdrop() {
            return under;
        }
        let normal = matches!(self.mode, 0 | 1 | 28);
        if normal && alpha >= 1.0 && self.composite == Composite::Union {
            return with_alpha(layer, 1.0);
        }

        let space = self.composite_space;
        let to_space = |color| convert(color, Space::Perceptual, space);
        let backdrop_color = to_space(backdrop);
        let layer_color = to_space(layer);
        let mixed = if normal || under_alpha <= 0.0 {
            layer_color
        } else {
            let to_blend = |color| convert(color, Space::Perceptual, self.blend_space);
            let mixed = blend(self.mode, to_blend(backdrop), to_blend(layer));
            convert(mixed, self.blend_space, space)
        };
        let (color, alpha) = match self.composite {
            Composite::Union => {
                let sum = alpha + (1.0 - alpha) * under_alpha;
                let top = lerp(layer_color, mixed, under_alpha);
                (lerp(backdrop_color, top, alpha / sum), sum)
            }
            Composite::ClipToBackdrop => (lerp(backdrop_color, mixed, alpha), under_alpha),
            Composite::ClipToLayer => (lerp(layer_color, mixed, under_alpha), alpha),
            Composite::Intersection => (mixed, under_alpha * alpha),
            Composite::Legacy => {
                let alpha = over_alpha.min(under_alpha) * strength;
                let sum = under_alpha + (1.0 - under_alpha) * alpha;
                let ratio = if sum > 0.0 { alpha / sum } else { 0.0 };
                (lerp(backdrop_color, mixed, ratio), under_alpha)
            }
        };
        with_alpha(convert(color, space, Space::Perceptual), alpha)
    }
}

fn with_alpha([r, g, b]: [f32; 3], alpha: f32) -> [f32; 4] {
    [r, g, b, alpha]
}

fn lerp(from: [f32; 3], to: [f32; 3], ratio: f32) -> [f32; 3] {
    [0, 1, 2].map(|c| from[c] + (to[c] - from[c]) * ratio)
}

/// Stálý šum od nuly do jedné, aby rozpuštěná vrstva vypadala pokaždé stejně.
fn noise((x, y): (usize, usize)) -> f32 {
    let mut v = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    v = (v ^ v >> 15).wrapping_mul(0x2c1b_3c6d);
    v = (v ^ v >> 12).wrapping_mul(0x297a_2d39);
    (v ^ v >> 15) as f32 / u32::MAX as f32
}

/// Odebere z podkladu barvu vrstvy a nahradí ji průhledností.
fn erase_color(under: [f32; 4], color: [f32; 3], strength: f32) -> [f32; 4] {
    let distance = [0, 1, 2].map(|c| {
        let (v, erased) = (under[c], color[c]);
        if v > erased {
            (v - erased) / (1.0 - erased)
        } else if v < erased {
            (erased - v) / erased
        } else {
            0.0
        }
    });
    let kept = distance.into_iter().fold(0.0, f32::max);
    let alpha = 1.0 - strength + strength * kept;
    let backdrop = [under[0], under[1], under[2]];
    let mut result = backdrop;
    if kept > 0.0 && alpha > 0.0 {
        let pure = [0, 1, 2].map(|c| (backdrop[c] - color[c]) / kept + color[c]);
        result = lerp(backdrop, pure, strength * kept / alpha);
    }
    with_alpha(result, under[3] * alpha)
}

const TINY: f32 = 1e-6;

fn divide(a: f32, b: f32) -> f32 {
    if b.abs() > TINY {
        (a / b).clamp(-1e4, 1e4)
    } else {
        // Dělení nulou dá bílou, jen nula dělená nulou zůstane černá.
        if a > TINY { 1e4 } else { 0.0 }
    }
}

/// `d` je podklad, `s` vrstva.
fn blend(mode: u32, d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let each = |f: fn(f32, f32) -> f32| [0, 1, 2].map(|c| f(d[c], s[c]));
    let result = match mode {
        3 | 30 => each(|d, s| d * s),
        4 | 31 => each(|d, s| 1.0 - (1.0 - d) * (1.0 - s)),
        // Starý překryv počítal omylem totéž co měkké světlo.
        5 | 19 | 45 => each(|d, s| {
            let screen = 1.0 - (1.0 - d) * (1.0 - s);
            (1.0 - d) * d * s + d * screen
        }),
        23 => each(|d, s| {
            if d < 0.5 {
                2.0 * d * s
            } else {
                1.0 - 2.0 * (1.0 - s) * (1.0 - d)
            }
        }),
        6 | 32 => each(|d, s| (d - s).abs()),
        7 | 33 => each(|d, s| d + s),
        8 | 34 => each(|d, s| d - s),
        9 | 35 => each(f32::min),
        10 | 36 => each(f32::max),
        // Režimy LCH se počítají přibližně, jejich nejbližší příbuzní vypadají podobně.
        11 | 37 | 24 => hue(d, s),
        12 | 38 | 25 => saturation(d, s),
        13 | 39 | 26 => color(d, s),
        14 | 40 => value(d, s),
        15 | 41 => each(divide),
        16 | 42 => each(|d, s| divide(d, 1.0 - s)),
        17 | 43 => each(|d, s| 1.0 - divide(1.0 - d, s)),
        18 | 44 => each(|d, s| {
            if s > 0.5 {
                1.0 - (1.0 - d) * (2.0 - 2.0 * s)
            } else {
                2.0 * d * s
            }
        }),
        20 | 46 => each(|d, s| d - s + 0.5),
        21 | 47 => each(|d, s| d + s - 0.5),
        48 => each(|d, s| {
            if s <= 0.5 {
                (1.0 - divide(1.0 - d, 2.0 * s)).max(0.0)
            } else {
                divide(d, 2.0 * (1.0 - s)).min(1.0)
            }
        }),
        49 => each(|d, s| {
            if s > 0.5 {
                d.max(2.0 * s - 1.0)
            } else {
                d.min(2.0 * s)
            }
        }),
        50 => each(|d, s| d + 2.0 * s - 1.0),
        51 => each(|d, s| if d + s < 1.0 { 0.0 } else { 1.0 }),
        52 => each(|d, s| 0.5 - 2.0 * (d - 0.5) * (s - 0.5)),
        53 => each(|d, s| d + s - 1.0),
        54 => {
            if luminance(d) <= luminance(s) {
                d
            } else {
                s
            }
        }
        55 => {
            if luminance(d) >= luminance(s) {
                d
            } else {
                s
            }
        }
        56 | 27 => {
            let ratio = divide(luminance(s), luminance(d));
            d.map(|v| v * ratio)
        }
        _ => s,
    };
    result.map(|v| v.clamp(0.0, 1.0))
}

fn luminance([r, g, b]: [f32; 3]) -> f32 {
    r * 0.222_488 + g * 0.716_904 + b * 0.060_608
}

/// Nejmenší a největší složka.
fn range(color: [f32; 3]) -> (f32, f32) {
    let min = color.into_iter().fold(f32::INFINITY, f32::min);
    (min, color.into_iter().fold(f32::NEG_INFINITY, f32::max))
}

/// Odstín vrstvy, sytost a jas podkladu.
fn hue(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let ((d_min, d_max), (s_min, s_max)) = (range(d), range(s));
    if s_max - s_min <= TINY {
        return d;
    }
    let ratio = (d_max - d_min) / (s_max - s_min);
    s.map(|v| v * ratio + d_max - s_max * ratio)
}

/// Sytost vrstvy, odstín a jas podkladu.
fn saturation(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let ((d_min, d_max), (s_min, s_max)) = (range(d), range(s));
    if d_max - d_min <= TINY || s_max <= TINY {
        return [d_max; 3];
    }
    let ratio = (s_max - s_min) / s_max * d_max / (d_max - d_min);
    d.map(|v| v * ratio + (1.0 - ratio) * d_max)
}

/// Jas vrstvy, odstín a sytost podkladu.
fn value(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let ((_, d_max), (_, s_max)) = (range(d), range(s));
    if d_max <= TINY {
        return [s_max; 3];
    }
    d.map(|v| v * s_max / d_max)
}

/// Odstín a sytost vrstvy, světlost podkladu.
fn color(d: [f32; 3], s: [f32; 3]) -> [f32; 3] {
    let ((d_min, d_max), (s_min, s_max)) = (range(d), range(s));
    let (d_light, s_light) = ((d_min + d_max) / 2.0, (s_min + s_max) / 2.0);
    if s_light <= TINY || 1.0 - s_light <= TINY {
        return [d_light; 3];
    }
    let (d_half, s_half) = (d_light.min(1.0 - d_light), s_light.min(1.0 - s_light));
    let ratio = d_half / s_half;
    let mut offset = 0.0;
    if d_light > 0.5 {
        offset += 1.0 - 2.0 * d_half;
    }
    if s_light > 0.5 {
        offset += 2.0 * d_half - ratio;
    }
    s.map(|v| v * ratio + offset)
}
