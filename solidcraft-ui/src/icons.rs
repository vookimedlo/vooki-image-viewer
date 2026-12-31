//! Vlastní ikony prohlížeče.
//!
//! Ikony SolidCraftu smí používat jen jeho autoři (`LICENSE-BRAND`), proto má
//! prototyp svoje. Kreslí je sada, takže platí její pravidla: plátno 64 × 64,
//! jen absolutní `M L C Q A Z` a barvy rolí, které sada přebarví podle motivu.
//!
//! Panel nástrojů kreslí ikony jednou barvou. Plochy v jeho ikonách jsou proto
//! poloprůhledné, jinak by splynuly s obrysem.

use solidcraft_ui_kit::icons::{self, IconData, IconSet};
use vooki_core::action::Action;

macro_rules! svg {
    ($body:literal) => {
        concat!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">"#,
            $body,
            "</svg>"
        )
    };
}

/// Role s barvou pro světlý a tmavý motiv. Klíčem v SVG je světlá barva. Seznam
/// musí obsahovat i role, které prohlížeč nepoužívá, protože je přebarvují
/// soubory motivů a sada by motiv s neznámou rolí odmítla.
macro_rules! roles {
    ($($name:literal $light:literal $dark:literal,)*) => {
        const ROLES: &[&str] = &[$($name),*];
        const SOURCE: &[&str] = &[$($light),*];
        const LIGHT: &[[u8; 3]] = &[$(rgb($light)),*];
        const DARK: &[[u8; 3]] = &[$(rgb($dark)),*];
    };
}

roles! {
    "ink" "#34465b" "#1f2021",
    "line" "#34465b" "#dbe4ee",
    "passive-1" "#e2e8ef" "#4a586b",
    "passive-2" "#b8c3cf" "#5d6d84",
    "passive-3" "#8e9faf" "#74869e",
    "gap" "#ffffff" "#1e2530",
    "guide" "#6f879c" "#8093a4",
    "active-1" "#b9ddf8" "#2c5f8a",
    "active-2" "#328bd3" "#4ea1dc",
    "active-3" "#236ead" "#6db6ea",
    "component-orange-1" "#f1d2af" "#6b4c26",
    "component-orange-2" "#c06f00" "#e59a3a",
    "component-orange-3" "#a45000" "#95682d",
    "component-yellow-1" "#e5d99b" "#a9985f",
    "component-yellow-2" "#a28200" "#9a8100",
    "component-yellow-3" "#826700" "#857100",
}

/// Řady, které mohou motivy přebarvit. Prohlížeč je k ničemu nepoužívá.
const ACCENTS: &[&str] = &[
    "surface",
    "form",
    "mesh",
    "sketch",
    "constraint",
    "construction",
];

const fn rgb(hex: &str) -> [u8; 3] {
    const fn digit(c: u8) -> u8 {
        if c <= b'9' { c - b'0' } else { c - b'a' + 10 }
    }
    let h = hex.as_bytes();
    [
        digit(h[1]) * 16 + digit(h[2]),
        digit(h[3]) * 16 + digit(h[4]),
        digit(h[5]) * 16 + digit(h[6]),
    ]
}

const MASTERS: &[(&str, &str, &str)] = &[
    (
        "placeholder",
        "ui",
        svg!(
            r##"<path d="M12 12 L52 12 L52 52 L12 52 Z" stroke="currentColor" stroke-width="4" stroke-dasharray="6 6"/>"##
        ),
    ),
    (
        "folder",
        "ui",
        svg!(
            r##"<path d="M7 15 A4 4 0 0 1 11 11 L25 11 L31 18 L53 18 A4 4 0 0 1 57 22 L57 49 A4 4 0 0 1 53 53 L11 53 A4 4 0 0 1 7 49 Z" fill="#b9ddf8" stroke="#236ead" stroke-width="4"/>"##
        ),
    ),
    (
        "folder_open",
        "ui",
        svg!(
            r##"<path d="M7 49 L7 15 A4 4 0 0 1 11 11 L25 11 L31 18 L49 18 A4 4 0 0 1 53 22 L53 28" stroke="#236ead" stroke-width="4"/><path d="M8 53 L17 28 L61 28 L52 53 Z" fill="#b9ddf8" stroke="#236ead" stroke-width="4"/>"##
        ),
    ),
    (
        "image",
        "ui",
        svg!(
            r##"<path d="M8 12 L56 12 L56 52 L8 52 Z" fill="#e2e8ef" stroke="currentColor" stroke-width="4"/><circle cx="21" cy="25" r="5" fill="#328bd3"/><path d="M11 49 L26 33 L35 42 L42 35 L53 49 Z" fill="#b9ddf8" stroke="#236ead" stroke-width="3"/>"##
        ),
    ),
    (
        "document",
        "ui",
        svg!(
            r##"<path d="M14 7 L39 7 L51 19 L51 57 L14 57 Z" fill="#328bd3" opacity="0.35"/><path d="M14 7 L39 7 L51 19 L51 57 L14 57 Z M38 8 L38 20 L50 20 M23 32 L42 32 M23 43 L42 43" stroke="currentColor" stroke-width="4.5"/>"##
        ),
    ),
    (
        "home",
        "ui",
        svg!(
            r##"<path d="M14 30 L14 55 L50 55 L50 30 L32 13 Z" fill="#328bd3" opacity="0.35"/><path d="M6 33 L32 10 L58 33 M14 28 L14 55 L50 55 L50 28 M26 55 L26 40 L38 40 L38 55" stroke="currentColor" stroke-width="4.5"/>"##
        ),
    ),
    (
        "up",
        "ui",
        svg!(
            r##"<path d="M32 54 L32 12 M13 31 L32 12 L51 31" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "previous",
        "ui",
        svg!(r##"<path d="M40 12 L20 32 L40 52" stroke="currentColor" stroke-width="6"/>"##),
    ),
    (
        "next",
        "ui",
        svg!(r##"<path d="M24 12 L44 32 L24 52" stroke="currentColor" stroke-width="6"/>"##),
    ),
    (
        "rotate_left",
        "ui",
        svg!(
            r##"<path d="M26 28 L42 28 L42 42 L26 42 Z" fill="#328bd3" opacity="0.35"/><path d="M15.2 40.8 A20 20 0 1 0 18.7 21.1 L10 29 M10 12 L10 29 L27 29" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "rotate_right",
        "ui",
        svg!(
            r##"<path d="M22 28 L38 28 L38 42 L22 42 Z" fill="#328bd3" opacity="0.35"/><path d="M48.8 40.8 A20 20 0 1 1 45.3 21.1 L54 29 M54 12 L54 29 L37 29" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "flip_horizontally",
        "ui",
        svg!(
            r##"<path d="M10 39 L54 39 L54 57 Z" fill="#328bd3" opacity="0.35"/><path d="M10 25 L54 25 L54 7 Z M10 39 L54 39 L54 57 Z" stroke="currentColor" stroke-width="4.5"/><path d="M4 32 L60 32" stroke="currentColor" stroke-width="3" stroke-dasharray="4 6"/>"##
        ),
    ),
    (
        "flip_vertically",
        "ui",
        svg!(
            r##"<path d="M39 10 L39 54 L57 54 Z" fill="#328bd3" opacity="0.35"/><path d="M25 10 L25 54 L7 54 Z M39 10 L39 54 L57 54 Z" stroke="currentColor" stroke-width="4.5"/><path d="M32 4 L32 60" stroke="currentColor" stroke-width="3" stroke-dasharray="4 6"/>"##
        ),
    ),
    (
        "zoom",
        "ui",
        svg!(
            r##"<circle cx="27" cy="27" r="18" stroke="currentColor" stroke-width="5"/><path d="M41 41 L56 56" stroke="currentColor" stroke-width="7"/>"##
        ),
    ),
    (
        "zoom_in",
        "ui",
        svg!(
            r##"<circle cx="27" cy="27" r="19" stroke="currentColor" stroke-width="5"/><path d="M41 41 L56 56" stroke="currentColor" stroke-width="7"/><path d="M18 27 L36 27 M27 18 L27 36" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "zoom_out",
        "ui",
        svg!(
            r##"<circle cx="27" cy="27" r="19" stroke="currentColor" stroke-width="5"/><path d="M41 41 L56 56" stroke="currentColor" stroke-width="7"/><path d="M18 27 L36 27" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "zoom_reset",
        "ui",
        svg!(
            r##"<path d="M9 23 L18 15 L18 49 M42 23 L51 15 L51 49" stroke="currentColor" stroke-width="6"/><circle cx="32" cy="26" r="4" fill="#236ead"/><circle cx="32" cy="42" r="4" fill="#236ead"/>"##
        ),
    ),
    (
        "fit",
        "ui",
        svg!(
            r##"<path d="M19 21 L45 21 L45 43 L19 43 Z" fill="#328bd3" opacity="0.35"/><path d="M7 20 L7 9 L20 9 M44 9 L57 9 L57 20 M57 44 L57 55 L44 55 M20 55 L7 55 L7 44 M19 21 L45 21 L45 43 L19 43 Z" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "fullscreen",
        "ui",
        svg!(
            r##"<path d="M38 8 L56 8 L56 26 M56 8 L38 26 M26 56 L8 56 L8 38 M8 56 L26 38" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "navigation",
        "ui",
        svg!(
            r##"<path d="M8 12 L24 12 L24 52 L8 52 Z" fill="#328bd3" opacity="0.35"/><path d="M8 12 L56 12 L56 52 L8 52 Z M24 12 L24 52" stroke="currentColor" stroke-width="4"/>"##
        ),
    ),
    (
        "information",
        "ui",
        svg!(
            r##"<path d="M40 12 L56 12 L56 52 L40 52 Z" fill="#328bd3" opacity="0.35"/><path d="M8 12 L56 12 L56 52 L8 52 Z M40 12 L40 52" stroke="currentColor" stroke-width="4"/>"##
        ),
    ),
    (
        "settings",
        "ui",
        svg!(
            r##"<path d="M8 18 L56 18 M8 46 L56 46" stroke="currentColor" stroke-width="5"/><circle cx="41" cy="18" r="8" fill="#b9ddf8" stroke="#236ead" stroke-width="4"/><circle cx="23" cy="46" r="8" fill="#b9ddf8" stroke="#236ead" stroke-width="4"/>"##
        ),
    ),
    (
        "keyboard",
        "ui",
        svg!(
            r##"<path d="M5 16 L59 16 L59 48 L5 48 Z" stroke="currentColor" stroke-width="4"/><path d="M14 26 L18 26 M25 26 L29 26 M36 26 L40 26 M47 26 L51 26 M20 38 L44 38" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "history",
        "ui",
        svg!(
            r##"<circle cx="32" cy="32" r="23" fill="#b9ddf8" stroke="#236ead" stroke-width="4"/><path d="M32 17 L32 32 L43 39" stroke="#236ead" stroke-width="5"/>"##
        ),
    ),
    (
        "plus",
        "ui",
        svg!(r##"<path d="M32 12 L32 52 M12 32 L52 32" stroke="currentColor" stroke-width="6"/>"##),
    ),
    (
        "tool_bar",
        "ui",
        svg!(
            r##"<path d="M8 12 L56 12 L56 52 L8 52 Z" stroke="currentColor" stroke-width="4"/><path d="M19 38 L45 38 L45 46 L19 46 Z" fill="#328bd3" stroke="currentColor" stroke-width="3"/>"##
        ),
    ),
    (
        "status_bar",
        "ui",
        svg!(
            r##"<path d="M8 41 L56 41 L56 52 L8 52 Z" fill="#328bd3" opacity="0.35"/><path d="M8 12 L56 12 L56 52 L8 52 Z M8 41 L56 41" stroke="currentColor" stroke-width="4"/>"##
        ),
    ),
    (
        "theme",
        "ui",
        svg!(
            r##"<path d="M32 9 A23 23 0 0 1 32 55 Z" fill="#328bd3"/><circle cx="32" cy="32" r="23" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "quit",
        "ui",
        svg!(
            r##"<path d="M27 9 L10 9 L10 55 L27 55" stroke="currentColor" stroke-width="5"/><path d="M25 32 L56 32 M43 19 L56 32 L43 45" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "info",
        "ui",
        svg!(
            r##"<circle cx="32" cy="32" r="24" fill="#b9ddf8" stroke="#236ead" stroke-width="4"/><path d="M32 30 L32 46" stroke="#236ead" stroke-width="6"/><circle cx="32" cy="19" r="4" fill="#236ead"/>"##
        ),
    ),
    (
        "warning",
        "ui",
        svg!(
            r##"<path d="M32 8 L59 55 L5 55 Z" fill="#f1d2af" stroke="#c06f00" stroke-width="5"/><path d="M32 25 L32 38" stroke="#c06f00" stroke-width="6"/><circle cx="32" cy="47" r="3.5" fill="#c06f00"/>"##
        ),
    ),
    (
        "close",
        "ui",
        svg!(r##"<path d="M15 15 L49 49 M49 15 L15 49" stroke="currentColor" stroke-width="5"/>"##),
    ),
    (
        "chevron",
        "ui",
        svg!(r##"<path d="M14 24 L32 42 L50 24" stroke="currentColor" stroke-width="6"/>"##),
    ),
    (
        "chevron_right",
        "ui",
        svg!(r##"<path d="M24 14 L42 32 L24 50" stroke="currentColor" stroke-width="6"/>"##),
    ),
    (
        "check",
        "ui",
        svg!(r##"<path d="M11 34 L26 49 L53 17" stroke="currentColor" stroke-width="6"/>"##),
    ),
    (
        "more",
        "ui",
        svg!(
            r##"<circle cx="13" cy="32" r="5" fill="currentColor"/><circle cx="32" cy="32" r="5" fill="currentColor"/><circle cx="51" cy="32" r="5" fill="currentColor"/>"##
        ),
    ),
    (
        "undo",
        "ui",
        svg!(
            r##"<path d="M22 12 L9 25 L22 38 M9 25 L40 25 A14 14 0 0 1 40 53 L24 53" stroke="currentColor" stroke-width="5"/>"##
        ),
    ),
    (
        "eye",
        "ui",
        svg!(
            r##"<path d="M5 32 Q32 4 59 32 Q32 60 5 32 Z" fill="#e2e8ef" stroke="currentColor" stroke-width="4"/><circle cx="32" cy="32" r="8" fill="#236ead"/>"##
        ),
    ),
    (
        "open_file",
        "ui",
        svg!(
            r##"<path d="M8 12 L56 12 L56 52 L8 52 Z" stroke="currentColor" stroke-width="5"/><path d="M10 47 L25 32 L35 42 L42 35 L54 47 L54 50 L10 50 Z" fill="#328bd3" opacity="0.35"/><path d="M10 47 L25 32 L35 42 L42 35 L54 47" stroke="currentColor" stroke-width="4.5"/><circle cx="42" cy="23" r="4" fill="currentColor"/>"##
        ),
    ),
    (
        "open_folder",
        "ui",
        svg!(
            r##"<path d="M8 53 L17 28 L61 28 L52 53 Z" fill="#328bd3" opacity="0.35"/><path d="M7 49 L7 15 A4 4 0 0 1 11 11 L25 11 L31 18 L49 18 A4 4 0 0 1 53 22 L53 28 M8 53 L17 28 L61 28 L52 53 Z" stroke="currentColor" stroke-width="4.5"/>"##
        ),
    ),
];

static SET: IconSet = IconSet::new(IconData {
    role_names: ROLES,
    role_source_hex: SOURCE,
    palette: [LIGHT, DARK],
    accent_names: ACCENTS,
    accents: &[&[], &[], &[], &[], &[], &[]],
    accent_variants: &[],
    masters: MASTERS,
    aliases: &[("search", "zoom", ""), ("error", "warning", "")],
    icon_accents: &[],
    danger_accent: "constraint",
});

pub fn install() {
    icons::install(&SET);
}

/// Jméno ikony příkazu; prázdné, když žádnou nemá.
pub fn of(action: Action) -> &'static str {
    match action {
        Action::OpenFile => "open_file",
        Action::OpenFolder => "open_folder",
        Action::Quit => "quit",
        Action::Fullscreen => "fullscreen",
        Action::RotateLeft => "rotate_left",
        Action::RotateRight => "rotate_right",
        Action::FlipHorizontally => "flip_horizontally",
        Action::FlipVertically => "flip_vertically",
        Action::ZoomIn => "zoom_in",
        Action::ZoomOut => "zoom_out",
        Action::ZoomReset => "zoom_reset",
        Action::FitToWindow => "fit",
        Action::Previous => "previous",
        Action::Next => "next",
        Action::ToggleStatusBar => "status_bar",
        Action::ToggleNavigation => "navigation",
        Action::ToggleToolBar => "tool_bar",
        Action::About => "info",
        Action::ToggleInformation => "information",
        Action::Settings => "settings",
        Action::SupportedFormats => "image",
        Action::ReleaseNotes => "document",
        Action::ClearHistory
        | Action::AboutComponents
        | Action::ScrollUp
        | Action::ScrollDown
        | Action::ScrollLeft
        | Action::ScrollRight => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_icon_parses() {
        for (id, _, _) in MASTERS {
            assert!(SET.has_master(id), "{id}");
        }
    }
}
