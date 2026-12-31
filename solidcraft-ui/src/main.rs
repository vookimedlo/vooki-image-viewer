// Bez konzolového okna v ostrém buildu.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod canvas;
mod chrome;
mod dialogs;
mod icons;
mod keys;
mod look;
mod panels;
mod prefs;
#[cfg(test)]
mod tests;

use std::path::PathBuf;

use solidcraft_ui_kit::window_chrome;

/// Na macOS platí ikona z balíčku aplikace, prázdná jen zabrání logu egui.
fn icon() -> egui::IconData {
    if cfg!(target_os = "macos") {
        return egui::IconData::default();
    }
    let png = include_bytes!("../../packaging/icon/vookiimageviewericon.png");
    eframe::icon_data::from_png_bytes(png).unwrap_or_default()
}

fn main() -> eframe::Result {
    let start = std::env::args_os().nth(1).map(PathBuf::from);
    let options = eframe::NativeOptions {
        viewport: window_chrome::viewport(
            app::NAME,
            "cz.vookimedlo.VookiImageViewer",
            chrome::CUSTOM_TITLE_BAR,
        )
        .with_inner_size([1200.0, 800.0])
        .with_icon(icon()),
        ..Default::default()
    };
    let settings = dirs::config_dir().map(|dir| dir.join(app::NAME).join("settings.json"));
    eframe::run_native(
        app::NAME,
        options,
        Box::new(move |cc| Ok(Box::new(app::App::new(&cc.egui_ctx, start, settings)))),
    )
}
