//! Co sada čeká od hostitele: texty, motivy, písma a drobné značky.

use std::{
    collections::BTreeMap,
    sync::{Arc, OnceLock},
};

use egui::{
    Color32, Context, FontData, FontDefinitions, FontFamily, Painter, Pos2, Rect, Stroke, Theme,
    Ui,
    epaint::{StrokeKind, text::VariationCoords},
    pos2, vec2,
};
use solidcraft_ui_kit::{
    icons::{
        self,
        glyphs::{self, Glyphs},
    },
    prefs_appearance::AppearanceSettings,
    prefs_appearance_themes::{active_id, apply_appearance},
    theme_files,
    type_face::{
        self, BOLD_FAMILY, MEDIUM_FAMILY, SEMIBOLD_FAMILY, SYMBOL_FALLBACK, sans_families,
    },
    window_chrome::Caption,
};
use solidcraft_ui_text::{Catalog, Messages, merge_shared};
use vooki_core::action::Action;

macro_rules! theme_files {
    ($($id:literal),* $(,)?) => {
        &[$((
            $id,
            include_str!(concat!("../vendor/solidcraft/look/themes/", $id, ".json")),
        )),*]
    };
}

/// Seřazené podle id. Motiv `solidcraft-95` chybí, nese jméno cizí značky.
static THEMES: &[(&str, &str)] = theme_files![
    "1-bit",
    "1-bit-dark",
    "akari",
    "amber-phosphor",
    "blueprint",
    "cadmium-dark",
    "cadmium-light",
    "catppuccin-mocha",
    "cga",
    "clay",
    "clay-dark",
    "cupertino",
    "graphite",
    "green-phosphor",
    "gruvbox-dark",
    "gruvbox-light",
    "high-contrast",
    "nord",
    "nosferatu",
    "okibi",
    "one-dark",
    "onyx",
    "platinum-9",
    "solarized-dark",
    "solarized-light",
    "tokyo-night",
];

const PLEX_SANS: &[u8] =
    include_bytes!("../vendor/solidcraft/look/fonts/ibm-plex-sans/IBMPlexSans-Variable.ttf");
const PLEX_MONO: &[u8] =
    include_bytes!("../vendor/solidcraft/look/fonts/ibm-plex-mono/IBMPlexMono-Regular.ttf");

/// Připraví vše před prvním snímkem.
pub fn install(ctx: &Context) {
    crate::icons::install();
    glyphs::install(&GLYPHS);
    theme_files::install_builtin(THEMES);
    static TEXTS: OnceLock<[&'static Catalog; 2]> = OnceLock::new();
    solidcraft_ui_text::install(TEXTS.get_or_init(|| {
        [
            catalog("en", "English", include_str!("texts/en.json")),
            catalog("cs", "Čeština", include_str!("texts/cs.json")),
        ]
    }));
    ctx.set_fonts(fonts());
    // Ctrl + a Ctrl - by jinak měnily velikost celého UI.
    ctx.options_mut(|o| o.zoom_with_keyboard = false);
    solidcraft_theme::apply(ctx);
}

/// Uplatní motiv, volá se v každém snímku.
pub fn apply(ctx: &Context, settings: &AppearanceSettings) {
    let system_dark = ctx.system_theme() != Some(Theme::Light);
    let applied = apply_appearance(ctx, settings, &[], None, system_dark, |_| BTreeMap::new());
    if applied.restyled {
        let theme = theme_files::find(active_id(settings, &[], system_dark), &[]);
        let palette = theme.and_then(|t| theme_files::resolve_icon_palette(t, &BTreeMap::new()));
        icons::set_theme_palette(palette.map(|p| (applied.dark, p)));
    }
}

/// Text v jazyce rozhraní.
pub fn tr(id: &'static str) -> &'static str {
    solidcraft_ui_text::tr_by_id(id)
}

pub fn label(action: Action) -> &'static str {
    tr(action.id())
}

/// Popisek bez výpustky, která v menu ohlašuje dialog.
pub fn plain_label(action: Action) -> &'static str {
    label(action).trim_end_matches('…')
}

/// Všechny motivy včetně dvou základních.
pub fn all_themes() -> impl Iterator<Item = (&'static str, &'static str)> {
    let basic = [
        ("light", tr("app.theme.light")),
        ("dark", tr("app.theme.dark")),
    ];
    basic.into_iter().chain(themes())
}

/// Motivy ze souborů jako dvojice id a jméno.
pub fn themes() -> impl Iterator<Item = (&'static str, &'static str)> {
    theme_files::builtin()
        .iter()
        .map(|t| (t.id.as_str(), t.name.as_str()))
}

/// Vlastní texty doplněné o ty, které si nese sada.
fn catalog(id: &'static str, name: &'static str, own: &str) -> &'static Catalog {
    let mut messages: Messages = serde_json::from_str(own).unwrap_or_default();
    merge_shared(id, &mut messages);
    let source = serde_json::to_string(&messages).unwrap_or_default();
    Box::leak(Box::new(Catalog::new(id, name, source.leak())))
}

/// IBM Plex ve čtyřech řezech, za ním výchozí písma egui kvůli symbolům.
fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let weights = [
        ("plex-sans", 400.0),
        (MEDIUM_FAMILY, 500.0),
        (SEMIBOLD_FAMILY, 600.0),
        (BOLD_FAMILY, 700.0),
    ];
    for ((name, weight), family) in weights.into_iter().zip(sans_families()) {
        let mut data = FontData::from_static(PLEX_SANS);
        data.tweak.coords = VariationCoords::new([(b"wght", weight)]);
        fonts.font_data.insert(name.to_owned(), Arc::new(data));
        let mut list = vec![name.to_owned()];
        list.extend(fallback.iter().filter(|f| *f != SYMBOL_FALLBACK).cloned());
        list.push(SYMBOL_FALLBACK.to_owned());
        fonts.families.insert(family, list);
    }
    fonts.font_data.insert(
        "plex-mono".to_owned(),
        Arc::new(FontData::from_static(PLEX_MONO)),
    );
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "plex-mono".to_owned());
    type_face::with_weight_families(fonts)
}

/// Prohlížeč používá jen tlačítka okna a křížek. Zbytek patří k CADu, takže se
/// nikdy nekreslí.
static GLYPHS: Glyphs = Glyphs {
    transport: |_, _, _, _| {},
    caption,
    badge: |_, _, _, _| {},
    pin: |_, _, _, _| {},
    cross,
    breadcrumb: |_, _, _| {},
    axis_tip: |_, _, _, _, _, _, _, _, _| {},
    axis_radius: 0.0,
    pointer: |_, _| {},
    brand_mark: |_: &Painter, _: Pos2, _: f32, _: Color32| {},
};

/// Značka na tlačítku okna, 10 × 10 bodů zarovnaných na pixely.
fn caption(ui: &Ui, which: Caption, maximized: bool, center: Pos2, stroke: Stroke) {
    let painter = ui.painter();
    let ppp = ui.pixels_per_point();
    let snap = |v: f32| ((v * ppp).floor() + 0.5) / ppp;
    let center = pos2(snap(center.x), snap(center.y));
    let mark = Rect::from_center_size(center, vec2(10.0, 10.0));
    match which {
        Caption::Minimize => {
            painter.hline(mark.x_range(), center.y, stroke);
        }
        Caption::Maximize if maximized => {
            let front = Rect::from_min_max(mark.min + vec2(0.0, 2.0), mark.max - vec2(2.0, 0.0));
            painter.rect_stroke(front, 1.0, stroke, StrokeKind::Middle);
            painter.line(
                vec![
                    pos2(mark.left() + 2.0, mark.top()),
                    mark.right_top(),
                    pos2(mark.right(), mark.bottom() - 2.0),
                ],
                stroke,
            );
        }
        Caption::Maximize => {
            painter.rect_stroke(mark, 1.0, stroke, StrokeKind::Middle);
        }
        Caption::Close => cross(painter, mark, stroke),
    }
}

fn cross(painter: &Painter, rect: Rect, stroke: Stroke) {
    painter.line_segment([rect.left_top(), rect.right_bottom()], stroke);
    painter.line_segment([rect.right_top(), rect.left_bottom()], stroke);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_themes_load() {
        crate::icons::install();
        theme_files::read_builtin(THEMES).unwrap();
        theme_files::install_builtin(THEMES);
        assert_eq!(themes().count(), THEMES.len());
    }
}
