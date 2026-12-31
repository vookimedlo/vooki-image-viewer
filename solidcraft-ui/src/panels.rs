//! Strom složek, stavový řádek a plovoucí panel nástrojů.

use std::path::Path;

use egui::{CursorIcon, FontId, Rect, ScrollArea, Sense, Ui, UiBuilder, WidgetInfo, pos2, vec2};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{
    NAV_BORDER, NAV_EDGE, NAV_GAP, NAV_PADDING, NAV_SEPARATOR, NavigationButton, NavigationEdge,
    NavigationKind, NavigationMetrics, NavigationSize, Row,
    browser::{Browser, Event, Header, How, Node, Selectable, Style},
    fitted_form, icon_button_at, navigation_button, navigation_separator, navigation_surface,
    navigation_tooltip, paint_text, scope, section_heading, value_row,
};
use vooki_core::{action::Action, loader::format_size, metadata::Value};

use crate::{
    app::{App, Request},
    icons, keys,
    look::{label, tr},
};

pub const STATUS_HEIGHT: f32 = 26.0;
const LOCATION_HEIGHT: f32 = 38.0;
const MIN_SIDE: f32 = 180.0;
const MAX_SIDE: f32 = 640.0;

const TOOLS: &[&[Action]] = &[
    &[Action::OpenFile, Action::OpenFolder],
    &[Action::Previous, Action::Next],
    &[
        Action::RotateLeft,
        Action::RotateRight,
        Action::FlipHorizontally,
        Action::FlipVertically,
    ],
    &[
        Action::ZoomOut,
        Action::ZoomIn,
        Action::ZoomReset,
        Action::FitToWindow,
    ],
    &[Action::Fullscreen],
];

fn tool_bar_size(size: NavigationSize) -> egui::Vec2 {
    let button = NavigationMetrics::for_size(size).button;
    let buttons: usize = TOOLS.iter().map(|group| group.len()).sum();
    let separators = TOOLS.len() - 1;
    let items = buttons + separators;
    let edge = 2.0 * (NAV_PADDING + NAV_BORDER);
    vec2(
        edge + buttons as f32 * button
            + separators as f32 * NAV_SEPARATOR
            + (items - 1) as f32 * NAV_GAP,
        edge + button,
    )
}

/// Dole uprostřed plátna, v úzkém okně menší varianta.
pub fn tool_bar_rect(area: Rect) -> Rect {
    let regular = tool_bar_size(NavigationSize::Regular);
    let size = if regular.x + 2.0 * NAV_EDGE <= area.width() {
        regular
    } else {
        tool_bar_size(NavigationSize::Compact)
    };
    Rect::from_center_size(
        pos2(area.center().x, area.bottom() - NAV_EDGE - size.y / 2.0),
        size,
    )
}

impl App {
    pub fn tool_bar(&self, ui: &mut Ui, bar: Rect, requests: &mut Vec<Request>) {
        let size = if bar.height() < tool_bar_size(NavigationSize::Regular).y {
            NavigationSize::Compact
        } else {
            NavigationSize::Regular
        };
        let button = NavigationMetrics::for_size(size).button;
        // Mezery mezi tlačítky nesmí propustit klik na obrázek.
        ui.interact(bar, ui.scope_id().with("tool_bar"), Sense::click_and_drag());
        navigation_surface(ui, bar, size, false);
        let mut x = bar.left() + NAV_BORDER + NAV_PADDING;
        let mut place = |width: f32| {
            let rect = Rect::from_min_size(
                pos2(x, bar.top() + NAV_BORDER + NAV_PADDING),
                vec2(width, button),
            );
            x += width + NAV_GAP;
            rect
        };
        for (i, group) in TOOLS.iter().enumerate() {
            if i > 0 {
                navigation_separator(ui, place(NAV_SEPARATOR));
            }
            for action in *group {
                let rect = place(button);
                let enabled = self.picture.is_some() || !action.needs_image();
                let fit = *action == Action::FitToWindow;
                let spec = NavigationButton {
                    id: action.id(),
                    label: label(*action),
                    icon: icons::of(*action),
                    selected: fit && self.view.is_fit(),
                    kind: if fit {
                        NavigationKind::Toggle
                    } else {
                        NavigationKind::Action
                    },
                    labels: false,
                    menu: false,
                };
                let response = ui
                    .add_enabled_ui(enabled, |ui| navigation_button(ui, rect, spec))
                    .inner;
                let key = self.settings.preferences.shortcuts.get(*action);
                let key = key.map(keys::label);
                navigation_tooltip(
                    &response,
                    bar,
                    NavigationEdge::Bottom,
                    label(*action),
                    key.as_deref(),
                );
                if response.clicked() {
                    requests.push(Request::Run(*action));
                }
            }
        }
    }

    pub fn navigation(&mut self, ui: &mut Ui, side: Rect, requests: &mut Vec<Request>) {
        let t = Tokens::get();
        ui.painter().rect_filled(side, 0.0, t.panel);
        let line = 1.0 / ui.pixels_per_point();
        ui.painter()
            .vline(side.right() - line / 2.0, side.y_range(), (line, t.border));

        let (locations, list) = side.split_top_bottom_at_y(side.top() + LOCATION_HEIGHT);
        let parent = self.tree.root().and_then(Path::parent);
        let targets = [
            ("up", tr("app.place.up"), parent.map(Path::to_path_buf)),
            ("home", tr("app.place.home"), dirs::home_dir()),
            ("document", tr("app.place.documents"), dirs::document_dir()),
            ("open_file", tr("app.place.pictures"), dirs::picture_dir()),
        ];
        let mut x = locations.left() + 6.0;
        for (icon, label, target) in targets {
            let rect = Rect::from_min_size(pos2(x, locations.center().y - 13.0), vec2(26.0, 26.0));
            x += 30.0;
            let response = ui
                .add_enabled_ui(target.is_some(), |ui| icon_button_at(ui, rect, icon, label))
                .inner;
            if response.clicked()
                && let Some(target) = target
            {
                requests.push(Request::Root(target));
            }
        }

        let list = list.shrink2(vec2(4.0, 0.0));
        let root = self.tree.rows().first();
        let title = root.map_or("", |row| row.name.as_str());
        let count = if self.catalog.is_empty() {
            String::new()
        } else {
            self.catalog.len().to_string()
        };
        let (rows, ids, current) = (self.tree.rows(), &self.row_ids, self.current.as_deref());
        let mut child = ui.new_child(UiBuilder::new().id_salt("folders").max_rect(list));
        child.set_clip_rect(list.intersect(ui.clip_rect()));
        let style = Style {
            indent_guides: true,
            ..Default::default()
        };
        let output = Browser::new(&mut self.browser, style, 1)
            .header(Header {
                title,
                count: &count,
                collapsible: false,
                search: Some(tr("app.search")),
            })
            .keyboard(true)
            .shrink(false)
            .show(&mut child, |list| {
                for (row, id) in rows.iter().zip(ids) {
                    let folder = row.is_folder();
                    let select = if folder {
                        Selectable::No
                    } else {
                        Selectable::Yes(0)
                    };
                    if !list.next_visible() {
                        list.skip(*id, row.depth, select);
                        continue;
                    }
                    let icon = match (folder, row.is_expanded()) {
                        (true, true) => "folder_open",
                        (true, false) => "folder",
                        (false, _) => "image",
                    };
                    let selected = current == Some(row.path.as_path());
                    let shown = list.row(Node {
                        id: *id,
                        key: &row.name,
                        row: Row {
                            depth: row.depth,
                            fold: folder.then_some(row.is_expanded()),
                            icon,
                            label: &row.name,
                            name: true,
                            selected,
                            ..Default::default()
                        },
                        select,
                        click_folds: folder,
                        ..Default::default()
                    });
                    // Sada řádky pro čtečky obrazovky nepopisuje.
                    if let Some(response) = shown.response {
                        response.widget_info(|| {
                            WidgetInfo::selected(egui::Role::TreeItem, true, selected, &row.name)
                        });
                    }
                }
            });
        for event in output.events {
            let at = |id| ids.iter().position(|i| *i == id);
            match event {
                Event::Select { id, how: How::Only } | Event::Open(id) => {
                    if let Some(row) = at(id).map(|i| &rows[i])
                        && !row.is_folder()
                    {
                        requests.push(Request::Show(row.path.clone()));
                    }
                }
                Event::Fold { id, open } => {
                    requests.extend(at(id).map(|i| Request::Fold(i, open)));
                }
                _ => {}
            }
        }

        // Hranice panelu jde táhnout.
        if let Some(x) = grip(ui, "navigation_grip", side.right(), side) {
            self.settings.navigation_width = (x - side.left()).clamp(MIN_SIDE, MAX_SIDE);
        }
    }

    /// Údaje o souboru a snímku.
    pub fn information(&mut self, ui: &mut Ui, side: Rect) {
        let t = Tokens::get();
        ui.painter().rect_filled(side, 0.0, t.panel);
        let line = 1.0 / ui.pixels_per_point();
        ui.painter()
            .vline(side.left() + line / 2.0, side.y_range(), (line, t.border));

        let mut child = ui.new_child(
            UiBuilder::new()
                .id_salt("information")
                .max_rect(side.shrink2(vec2(12.0, 8.0))),
        );
        child.set_clip_rect(side.intersect(ui.clip_rect()));
        let sections = self.properties();
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(&mut child, |ui| {
                scope(ui, |ui| {
                    let labels: Vec<_> = sections.iter().flat_map(|(_, rows)| rows).collect();
                    let labels: Vec<_> = labels.iter().map(|(label, _)| label.as_str()).collect();
                    fitted_form(ui, &labels, |ui| {
                        for (i, (title, rows)) in sections.iter().enumerate() {
                            if i > 0 {
                                ui.add_space(12.0);
                            }
                            section_heading(ui, tr(title));
                            for (label, value) in rows {
                                value_row(ui, label, value);
                            }
                        }
                    });
                });
            });

        if let Some(x) = grip(ui, "information_grip", side.left(), side) {
            self.settings.information_width = (side.right() - x).clamp(MIN_SIDE, MAX_SIDE);
        }
    }

    /// Neprázdné oddíly panelu s informacemi.
    fn properties(&self) -> Vec<(&'static str, Vec<(String, String)>)> {
        let Some(picture) = &self.picture else {
            return Vec::new();
        };
        let text = |id: &str| solidcraft_ui_text::tr_by_id(&format!("app.info.{id}")).to_owned();
        let (width, height) = picture.size();
        let file = vec![
            (text("name"), self.file_name()),
            (text("size"), format_size(self.file_size, tr("app.decimal"))),
            (text("width"), format!("{width} px")),
            (text("height"), format!("{height} px")),
        ];
        let mut sections = vec![
            ("app.info.file", file),
            ("app.info.photo", Vec::new()),
            ("app.info.camera", Vec::new()),
            ("app.info.gps", Vec::new()),
        ];
        for property in &self.metadata {
            let section = match property.id {
                "latitude" | "longitude" | "altitude" => 3,
                id if id.starts_with("camera_") || id.starts_with("lens_") => 2,
                _ => 1,
            };
            let value = match &property.value {
                Value::Text(value) => value.clone(),
                Value::Message(id) => text(id),
            };
            sections[section].1.push((text(property.id), value));
        }
        sections.retain(|(_, rows)| !rows.is_empty());
        sections
    }

    pub fn status_bar(&self, ui: &mut Ui, bar: Rect) {
        let t = Tokens::get();
        ui.painter().rect_filled(bar, 0.0, t.panel);
        let line = 1.0 / ui.pixels_per_point();
        ui.painter()
            .hline(bar.x_range(), bar.top() + line / 2.0, (line, t.border));

        let mut fields = Vec::new();
        if self.picture.is_some() {
            fields.push(format!("{:.0} %", self.view.zoom() * 100.0));
            fields.push(format_size(self.file_size, tr("app.decimal")));
        }
        if let Some(picture) = &self.picture {
            let (w, h) = picture.size();
            fields.push(format!("{w} × {h} px"));
        }
        if !self.catalog.is_empty() {
            fields.push(format!(
                "{} / {}",
                self.catalog.position(),
                self.catalog.len()
            ));
        }
        let font = FontId::proportional(t.font_body);
        let mut right = bar.right() - 12.0;
        for (i, text) in fields.iter().enumerate() {
            let galley = ui
                .painter()
                .layout_no_wrap(text.clone(), font.clone(), t.text_dim);
            let size = galley.size();
            let rect =
                Rect::from_min_size(pos2(right - size.x, bar.center().y - size.y / 2.0), size);
            ui.painter().galley(rect.min, galley, t.text_dim);
            announce(ui, rect, i, text);
            right = rect.left() - 20.0;
        }
        let path = self.current.as_deref().unwrap_or(Path::new(""));
        let path = path.to_string_lossy();
        let rect = Rect::from_min_max(
            pos2(bar.left() + 12.0, bar.top()),
            pos2(right.max(bar.left() + 12.0), bar.bottom()),
        );
        paint_text(ui, rect, &path, font, t.text, false);
        announce(ui, rect, usize::MAX, &path);
    }
}

/// Táhlo na svislé hraně bočního panelu. Vrátí, kam ho uživatel táhne.
fn grip(ui: &Ui, id: &str, x: f32, side: Rect) -> Option<f32> {
    let rect = Rect::from_x_y_ranges(x - 3.0..=x + 3.0, side.y_range());
    let response = ui
        .interact(rect, ui.scope_id().with(id), Sense::drag())
        .on_hover_and_drag_cursor(CursorIcon::ResizeHorizontal);
    let at = response.interact_pointer_pos()?;
    response.dragged().then_some(at.x)
}

/// Zpřístupní nakreslený text čtečkám obrazovky.
fn announce(ui: &Ui, rect: Rect, id: usize, text: &str) {
    ui.interact(rect, ui.scope_id().with(("status", id)), Sense::hover())
        .widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, text));
}
