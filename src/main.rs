// Bez konzolového okna v ostrém buildu.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod menu;
mod platform;
mod toolbar;
mod window;

use std::path::PathBuf;

use winio::prelude::*;

fn main() -> Result<()> {
    let start = std::env::args_os().nth(1).map(PathBuf::from);
    App::builder()
        .name("cz.vookimedlo.VookiImageViewer")
        .build()?
        .block_on(window::MainWindow::run_until_event(start))
}
