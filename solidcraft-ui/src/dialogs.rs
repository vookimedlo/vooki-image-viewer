//! Dialogy z nabídky Nápověda a hlášení chyb.

use egui::{Align2, Context, Label, RichText, Ui};
use solidcraft_ui_kit::{self as kit, Window};
use vooki_core::{action::Action, formats::FORMATS};

use crate::{
    app::NAME,
    look::{plain_label, tr},
};

const LICENSE: &str = include_str!("../../LICENSE");
const CHANGELOG: &str = include_str!("../../CHANGELOG.md");
const HOMEPAGE: &str = "https://vookiimageviewer.cz/";
const SOURCE: &str = "https://github.com/vookimedlo/vooki-image-viewer/";

/// Jméno, licence a domovská stránka.
const COMPONENTS: &[(&str, &str, &str)] = &[
    (
        "SolidCraft UI kit",
        "MIT / Apache-2.0",
        "https://github.com/tangency-labs/solidcraft",
    ),
    ("egui", "MIT / Apache-2.0", "https://github.com/emilk/egui"),
    (
        "winit",
        "Apache-2.0",
        "https://github.com/rust-windowing/winit",
    ),
    ("wgpu", "MIT / Apache-2.0", "https://github.com/gfx-rs/wgpu"),
    (
        "AccessKit",
        "MIT / Apache-2.0",
        "https://github.com/AccessKit/accesskit",
    ),
    (
        "image",
        "MIT / Apache-2.0",
        "https://github.com/image-rs/image",
    ),
    (
        "image-extras",
        "MIT / Apache-2.0",
        "https://github.com/image-rs/image-extras",
    ),
    (
        "resvg",
        "MIT / Apache-2.0",
        "https://github.com/linebender/resvg",
    ),
    (
        "jxl-oxide",
        "MIT / Apache-2.0",
        "https://github.com/tirr-c/jxl-oxide",
    ),
    (
        "heifer",
        "MIT / Apache-2.0",
        "https://github.com/HarpeLm/Heifer",
    ),
    (
        "moxcms",
        "BSD-3-Clause / Apache-2.0",
        "https://github.com/awxkee/moxcms",
    ),
    (
        "KImageFormats",
        "LGPL-2.0-or-later",
        "https://invent.kde.org/frameworks/kimageformats",
    ),
    (
        "fast_image_resize",
        "MIT / Apache-2.0",
        "https://github.com/cykooz/fast_image_resize",
    ),
    (
        "kamadak-exif",
        "BSD-2-Clause",
        "https://github.com/kamadak/exif-rs",
    ),
    ("rfd", "MIT", "https://github.com/PolyMeilex/rfd"),
    ("IBM Plex", "OFL-1.1", "https://github.com/IBM/plex"),
];

pub enum Dialog {
    About,
    Components,
    Formats,
    ReleaseNotes,
    Problem(String),
}

impl Dialog {
    /// Vrátí false, když ho uživatel zavřel.
    pub fn show(&self, ctx: &Context) -> bool {
        let (icon, title, cards) = match self {
            Self::About => ("info", NAME, 2.4),
            Self::Components => ("info", plain_label(Action::AboutComponents), 2.4),
            Self::Formats => ("image", plain_label(Action::SupportedFormats), 2.0),
            Self::ReleaseNotes => ("document", plain_label(Action::ReleaseNotes), 2.4),
            Self::Problem(_) => ("warning", NAME, 1.5),
        };
        let id = egui::Id::unique(("dialog", title, icon));
        let (closed, answer) = Window::new(id, icon, title)
            .cards(cards)
            .placed(Align2::CENTER_CENTER, ctx.content_rect().center())
            .actions("", tr("ui.close"), None)
            .show(ctx, true, |ui| match self {
                Self::About => about(ui),
                Self::Components => components(ui),
                Self::Formats => formats(ui),
                Self::ReleaseNotes => markdown(ui, CHANGELOG),
                Self::Problem(text) => paragraph(ui, text),
            });
        !closed && answer == kit::Action::None
    }
}

/// Sada texty zkracuje na řádek, v dialozích je potřeba zalomit.
fn paragraph(ui: &mut Ui, text: impl Into<egui::WidgetText>) {
    ui.add(Label::new(text).wrap());
}

fn about(ui: &mut Ui) {
    paragraph(ui, tr("app.about.text"));
    let version = [("version", env!("CARGO_PKG_VERSION"))];
    paragraph(
        ui,
        solidcraft_ui_text::format("app.about.version", &version),
    );
    ui.add_space(8.0);
    let labels = [
        tr("app.about.author"),
        tr("app.about.homepage"),
        tr("app.about.source"),
        tr("app.about.license"),
    ];
    kit::fitted_form(ui, &labels, |ui| {
        kit::value_row(ui, labels[0], "Michal Duda");
        kit::row(ui, labels[1], |ui| ui.hyperlink(HOMEPAGE));
        kit::row(ui, labels[2], |ui| ui.hyperlink(SOURCE));
        kit::value_row(ui, labels[3], "GPL-3.0");
    });
    ui.add_space(8.0);
    paragraph(ui, RichText::new(LICENSE).monospace().size(11.0));
}

fn components(ui: &mut Ui) {
    paragraph(ui, tr("app.components.note"));
    ui.add_space(8.0);
    let names: Vec<_> = COMPONENTS.iter().map(|(name, ..)| *name).collect();
    kit::fitted_form(ui, &names, |ui| {
        for (name, license, url) in COMPONENTS {
            kit::row(ui, name, |ui| ui.hyperlink_to(*license, *url));
        }
    });
}

fn formats(ui: &mut Ui) {
    paragraph(ui, tr("app.formats.note"));
    ui.add_space(8.0);
    let rows: Vec<_> = FORMATS
        .iter()
        .map(|f| (f.extensions.join(", ").to_uppercase(), f.name))
        .collect();
    let labels: Vec<_> = rows.iter().map(|(label, _)| label.as_str()).collect();
    kit::fitted_form(ui, &labels, |ui| {
        for (extensions, name) in &rows {
            kit::value_row(ui, extensions, name);
        }
    });
}

/// Umí jen to, co používají poznámky k vydání: nadpisy a odrážky.
fn markdown(ui: &mut Ui, text: &str) {
    for line in text.lines() {
        if let Some(title) = line.strip_prefix("## ") {
            ui.add_space(10.0);
            paragraph(ui, RichText::new(title).strong().size(15.0));
        } else if let Some(item) = line.strip_prefix("- ") {
            paragraph(ui, format!("•  {item}"));
        }
    }
}
