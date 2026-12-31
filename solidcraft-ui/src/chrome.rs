//! Titulek okna s menu a tlačítky okna.

use std::{ffi::OsStr, path::Path};

use egui::{FontId, Rect, Sense, Ui, WidgetInfo, pos2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{Item, Menu, paint_text, window_chrome::TitleBar};
use vooki_core::action::Action::{self, *};

use crate::{
    app::{App, NAME, Request},
    icons, keys,
    look::{self, label, tr},
};

/// Na macOS kreslí tlačítka okna systém, jinde aplikace.
pub const CUSTOM_TITLE_BAR: bool = !cfg!(target_os = "macos");

const PADDING: f32 = 9.0;
const THEME: &str = "theme:";
const RECENT: &str = "recent:";

pub enum Entry {
    Do(Action),
    Separator,
    /// Naposledy otevřené soubory i s jejich vymazáním.
    Recent,
    Themes,
}

use Entry::{Do, Recent, Separator, Themes};

/// Id názvu a položky.
pub const MENU: &[(&str, &[Entry])] = &[
    (
        "app.menu.file",
        &[
            Do(OpenFile),
            Do(OpenFolder),
            Recent,
            Separator,
            Do(Settings),
            Separator,
            Do(Quit),
        ],
    ),
    (
        "app.menu.image",
        &[
            Do(Previous),
            Do(Next),
            Separator,
            Do(RotateLeft),
            Do(RotateRight),
            Do(FlipHorizontally),
            Do(FlipVertically),
            Separator,
            Do(ZoomIn),
            Do(ZoomOut),
            Do(ZoomReset),
            Do(FitToWindow),
            Separator,
            Do(ScrollUp),
            Do(ScrollDown),
            Do(ScrollLeft),
            Do(ScrollRight),
        ],
    ),
    (
        "app.menu.view",
        &[
            Do(Fullscreen),
            Separator,
            Do(ToggleToolBar),
            Do(ToggleNavigation),
            Do(ToggleInformation),
            Do(ToggleStatusBar),
            Separator,
            Themes,
        ],
    ),
    (
        "app.menu.help",
        &[
            Do(SupportedFormats),
            Do(ReleaseNotes),
            Separator,
            Do(AboutComponents),
            Do(About),
        ],
    ),
];

/// Příkazy z jedné nabídky.
pub fn actions(entries: &[Entry]) -> impl Iterator<Item = Action> {
    entries.iter().filter_map(|entry| match entry {
        Do(action) => Some(*action),
        Recent => Some(ClearHistory),
        Separator | Themes => None,
    })
}

pub fn title_bar(app: &App, ui: &mut Ui, bar: Rect, requests: &mut Vec<Request>) {
    let t = Tokens::get();
    ui.painter().rect_filled(bar, 0.0, t.app_bar);
    let line = 1.0 / ui.pixels_per_point();
    ui.painter().hline(
        bar.x_range(),
        bar.bottom() - line / 2.0,
        (line, t.app_bar_separator),
    );
    let title = TitleBar {
        traffic_lights: !CUSTOM_TITLE_BAR,
        caption_buttons: CUSTOM_TITLE_BAR,
        hide_caption_buttons: false,
    };
    let window = title.show(ui, bar, |ui, area| {
        let end = menus(app, ui, area, requests);
        let name = app.file_name();
        let name = if name.is_empty() { NAME } else { &name };
        let font = FontId::proportional(t.font_body);
        let width = ui
            .painter()
            .layout_no_wrap(name.to_owned(), font.clone(), t.app_bar_text)
            .size()
            .x;
        // Na střed okna, dokud nepřekáží menu.
        let left = (bar.center().x - width / 2.0).max(end + 16.0);
        let right = (left + width + 1.0).min(area.right() - 8.0);
        if left < right {
            let rect = Rect::from_min_max(pos2(left, bar.top()), pos2(right, bar.bottom()));
            paint_text(ui, rect, name, font, t.app_bar_text, false);
        }
    });
    if let Some(action) = window {
        action.send(ui.ctx());
    }
}

/// Nakreslí názvy menu a vrátí, kde končí.
fn menus(app: &App, ui: &mut Ui, area: Rect, requests: &mut Vec<Request>) -> f32 {
    let t = Tokens::get();
    let font = FontId::proportional(t.font_button);
    let mut left = area.left() + 6.0;
    let mut buttons = Vec::new();
    for (id, entries) in MENU {
        let name = tr(id);
        let galley = ui
            .painter()
            .layout_no_wrap(name.to_owned(), font.clone(), t.app_bar_text);
        let width = galley.size().x + 2.0 * PADDING;
        let rect = Rect::from_min_max(
            pos2(left, area.top() + 4.0),
            pos2(left + width, area.bottom() - 4.0),
        );
        left = rect.right();
        let response = ui.interact(rect, ui.scope_id().with(("menu", *id)), Sense::click());
        response.widget_info(|| WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), name));
        if response.hovered() || response.has_focus() || Menu::response_is_open(&response) {
            ui.painter().rect_filled(rect, 5.0, t.app_bar_hover);
        }
        let at = pos2(
            rect.left() + PADDING,
            rect.center().y - galley.size().y / 2.0,
        );
        ui.painter().galley(at, galley, t.app_bar_text);
        buttons.push((response, *entries));
    }
    // S otevřeným menu stačí na sousední najet, jako v nativních aplikacích.
    let open = buttons.iter().position(|(r, _)| Menu::response_is_open(r));
    let hovered = buttons.iter().position(|(r, _)| r.hovered());
    let switch = match (open, hovered) {
        (Some(open), Some(to)) if open != to => {
            Menu::dismiss(ui.ctx(), buttons[open].0.id.with("shared_menu"));
            Some(to)
        }
        _ => None,
    };
    for (i, (response, entries)) in buttons.iter().enumerate() {
        let items: Vec<Item> = entries.iter().map(|e| item(app, e)).collect();
        let toggle = response.clicked() || switch == Some(i);
        let output = Menu::button_items_triggered(response, &items, toggle);
        if let Some(picked) = output.picked {
            requests.extend(request(app, &picked.id));
        }
    }
    left
}

fn item(app: &App, entry: &Entry) -> Item {
    match entry {
        Separator => Item::sep(),
        Do(action) => {
            let item = command(app, *action);
            match action {
                Fullscreen => item.checked(app.is_fullscreen()),
                ToggleToolBar => item.checked(app.panels.tool_bar),
                ToggleNavigation => item.checked(app.panels.navigation),
                ToggleInformation => item.checked(app.panels.information),
                ToggleStatusBar => item.checked(app.panels.status_bar),
                _ => item,
            }
        }
        Themes => {
            let choice = |id: &str, label: &str| {
                Item::action(&format!("{THEME}{id}"), label, "")
                    .checked(app.settings.preferences.theme == id)
            };
            let mut children = vec![choice("system", tr("app.theme.system"))];
            children.extend(look::all_themes().map(|(id, name)| choice(id, name)));
            children.insert(3, Item::sep());
            Item::submenu("theme", tr("app.menu.theme"), "theme", children)
        }
        Recent => {
            let files = &app.settings.recent;
            let mut children = vec![command(app, ClearHistory).on_if(!files.is_empty())];
            if !files.is_empty() {
                children.push(Item::sep());
            }
            children.extend(files.iter().enumerate().map(|(i, path)| {
                let part = |p: Option<&OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
                let folder = part(path.parent().and_then(Path::file_name));
                let name = format!("{} – {folder}", part(path.file_name()));
                Item::action(&format!("{RECENT}{i}"), &name, "image")
            }));
            Item::submenu("recent", tr("app.menu.recent"), "history", children)
        }
    }
}

fn command(app: &App, action: Action) -> Item {
    let item = Item::action(action.id(), label(action), icons::of(action))
        .on_if(app.picture.is_some() || !action.needs_image());
    match app.settings.preferences.shortcuts.get(action) {
        Some(shortcut) => item.key(&keys::label(shortcut)),
        None => item,
    }
}

/// Převede id vybrané položky zpátky na požadavek.
fn request(app: &App, id: &str) -> Option<Request> {
    if let Some(theme) = id.strip_prefix(THEME) {
        return Some(Request::Theme(theme.to_owned()));
    }
    if let Some(at) = id.strip_prefix(RECENT) {
        let path = app.settings.recent.get(at.parse::<usize>().ok()?)?;
        return Some(Request::Recent(path.clone()));
    }
    Action::from_id(id).map(Request::Run)
}
