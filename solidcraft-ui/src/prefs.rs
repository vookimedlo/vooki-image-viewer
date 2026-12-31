//! Okno předvoleb. Změny platí hned, Zrušit vrátí stav při otevření.

use egui::{Context, Ui};
use solidcraft_theme::Tokens;
use solidcraft_ui_kit::{
    self as kit, Icon, StatusTone,
    prefs_window::{self, Host, HostPage, Labels, Options, Page, State},
};
use vooki_core::{
    action::Action,
    settings::{Panels, Preferences, SYSTEM},
};

use crate::{
    app::App,
    chrome, keys,
    look::{self, label, tr},
};

const PREFIX: &str = "prefs";

fn pages() -> [Page<App>; 4] {
    let page = |icon, label, draw, defaults| {
        Page::Host(HostPage {
            icon: Icon::Kit(icon),
            label,
            group: None,
            handle: label,
            scroll: true,
            draw,
            defaults,
        })
    };
    [
        page("settings", "app.prefs.general", general, |app| {
            let default = Preferences::default();
            let now = app.preferences();
            now.start_fullscreen = default.start_fullscreen;
            now.language = default.language;
            now.theme = default.theme;
            now.remember_recent = default.remember_recent;
        }),
        page("open_file", "app.prefs.image", image, |app| {
            let default = Preferences::default();
            let now = app.preferences();
            now.fit_to_window = default.fit_to_window;
            now.border = default.border;
            now.border_color = default.border_color;
            now.background_color = default.background_color;
        }),
        page("navigation", "app.prefs.panels", panels, |app| {
            let default = Preferences::default();
            let now = app.preferences();
            now.window = default.window;
            now.fullscreen = default.fullscreen;
        }),
        page("keyboard", "app.prefs.shortcuts", shortcuts, |app| {
            app.preferences().shortcuts = Default::default();
            app.taken = None;
        }),
    ]
}

impl Host for App {
    type Snapshot = Preferences;

    fn window(&mut self) -> &mut State<Preferences> {
        &mut self.prefs
    }

    fn window_ref(&self) -> &State<Preferences> {
        &self.prefs
    }

    fn take_snapshot(&self) -> Preferences {
        self.settings.preferences.clone()
    }

    fn matches(&self, snapshot: &Preferences) -> bool {
        self.settings.preferences == *snapshot
    }

    fn restore(&mut self, snapshot: &Preferences) -> Result<(), String> {
        self.settings.preferences = snapshot.clone();
        Ok(())
    }

    fn keys_captured(&self) -> bool {
        self.recording.is_some()
    }

    fn page_left(&mut self) {
        self.stop_recording();
    }

    fn closed(&mut self) {
        self.stop_recording();
        if !self.settings.preferences.remember_recent {
            self.settings.recent.clear();
        }
    }
}

impl App {
    pub fn preferences(&mut self) -> &mut Preferences {
        &mut self.settings.preferences
    }

    fn stop_recording(&mut self) {
        self.recording = None;
        self.taken = None;
    }

    pub fn preferences_window(&mut self, ctx: &Context) {
        let fit = self.settings.preferences.fit_to_window;
        let options = Options {
            id: egui::Id::unique("preferences"),
            prefix: PREFIX,
            labels: Labels {
                title: tr("app.prefs.title"),
                icon: "settings",
                ok: tr("app.ok"),
                cancel: tr("app.cancel"),
                apply: tr("app.apply"),
                restore_defaults_hint: tr("app.prefs.defaults"),
            },
            sidebar_footer: None,
            above_page: None,
        };
        prefs_window::show(ctx, self, &pages(), &options, |_| {});
        let now = self.settings.preferences.fit_to_window;
        if now != fit {
            self.view.set_fit(now);
        }
    }

    /// Čeká-li nějaký příkaz na novou zkratku, vezme si stisknutou klávesu.
    pub fn record_shortcut(&mut self, ctx: &Context) {
        let Some(action) = self.recording else {
            return;
        };
        let events = ctx.input_mut(|i| {
            let (keys, rest) = std::mem::take(&mut i.events)
                .into_iter()
                .partition(is_keyboard);
            i.events = rest;
            keys
        });
        let events: Vec<egui::Event> = events;
        let escape = events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: egui::Key::Escape,
                    pressed: true,
                    ..
                }
            )
        });
        if escape {
            self.recording = None;
            return;
        }
        let pressed = keys::presses(&events);
        if let Some(shortcut) = pressed.first().and_then(|p| p.recorded()) {
            let owner = self.preferences().shortcuts.set(action, Some(shortcut));
            self.taken = owner.map(|owner| (shortcut, owner));
            self.recording = None;
        }
    }
}

fn is_keyboard(event: &egui::Event) -> bool {
    use egui::Event::*;
    matches!(event, Key { .. } | Text(_) | Copy | Cut | Paste(_))
}

fn general(ui: &mut Ui, app: &mut App) {
    kit::settings_page(ui, |ui| {
        kit::settings_heading(ui, tr("app.prefs.general"), tr("app.prefs.general_note"));
        let now = app.preferences();
        kit::settings_section(ui, "startup", tr("app.prefs.startup"), |ui| {
            kit::checkbox(
                ui,
                tr("app.prefs.start_fullscreen"),
                &mut now.start_fullscreen,
            );
            if cfg!(windows)
                && kit::button(ui, tr("app.prefs.default_app"), kit::Button::Normal).clicked()
            {
                choose_default_app();
            }
        });
        kit::settings_section(ui, "appearance", tr("app.prefs.appearance"), |ui| {
            let labels = [tr("app.prefs.language"), tr("app.menu.theme")];
            kit::fitted_form(ui, &labels, |ui| {
                let languages = solidcraft_ui_text::locales();
                let names = languages.iter().map(|l| (l.id, l.name));
                let system = (SYSTEM, tr("app.prefs.system_language"));
                choice(ui, labels[0], &mut now.language, system, names);
                let system = (SYSTEM, tr("app.theme.system"));
                choice(ui, labels[1], &mut now.theme, system, look::all_themes());
            });
        });
        kit::settings_section(ui, "history", tr("app.prefs.history"), |ui| {
            kit::checkbox(ui, tr("app.prefs.remember"), &mut now.remember_recent);
        });
    });
}

/// Rozbalovací seznam dvojic id a jméno.
fn choice<'a>(
    ui: &mut Ui,
    label: &str,
    value: &mut String,
    system: (&'a str, &'a str),
    options: impl Iterator<Item = (&'a str, &'a str)>,
) {
    let options: Vec<_> = std::iter::once(system).chain(options).collect();
    let names: Vec<_> = options.iter().map(|(_, name)| *name).collect();
    let before = options.iter().position(|(id, _)| id == value).unwrap_or(0);
    let mut selected = before;
    kit::choice_row(ui, label, label, &mut selected, &names);
    if selected != before {
        *value = options[selected].0.to_owned();
    }
}

/// Otevře výběr výchozích aplikací ve Windows.
fn choose_default_app() {
    let page = "ms-settings:defaultapps?registeredAppMachine=VookiImageViewer";
    let _ = std::process::Command::new("explorer").arg(page).spawn();
}

fn image(ui: &mut Ui, app: &mut App) {
    kit::settings_page(ui, |ui| {
        kit::settings_heading(ui, tr("app.prefs.image"), tr("app.prefs.image_note"));
        let now = app.preferences();
        kit::settings_section(ui, "display", tr("app.prefs.display"), |ui| {
            kit::checkbox(ui, tr("app.prefs.fit"), &mut now.fit_to_window);
            color(ui, tr("app.prefs.background"), &mut now.background_color);
        });
        kit::settings_section(ui, "border", tr("app.prefs.border_section"), |ui| {
            kit::checkbox(ui, tr("app.prefs.border"), &mut now.border);
            color(ui, tr("app.prefs.border_color"), &mut now.border_color);
        });
    });
}

fn color(ui: &mut Ui, label: &str, value: &mut [u8; 3]) {
    kit::fitted_form(ui, &[label], |ui| {
        kit::row(ui, label, |ui| kit::color_field(ui, value));
    });
}

fn panels(ui: &mut Ui, app: &mut App) {
    kit::settings_page(ui, |ui| {
        kit::settings_heading(ui, tr("app.prefs.panels"), tr("app.prefs.panels_note"));
        let now = app.preferences();
        for (key, title, panels) in [
            ("window", "app.prefs.window", &mut now.window),
            ("fullscreen", "app.prefs.fullscreen", &mut now.fullscreen),
        ] {
            kit::settings_section(ui, key, tr(title), |ui| {
                ui.push_id(key, |ui| panel_checks(ui, panels));
            });
        }
    });
}

fn panel_checks(ui: &mut Ui, panels: &mut Panels) {
    for (action, value) in [
        (Action::ToggleToolBar, &mut panels.tool_bar),
        (Action::ToggleNavigation, &mut panels.navigation),
        (Action::ToggleInformation, &mut panels.information),
        (Action::ToggleStatusBar, &mut panels.status_bar),
    ] {
        kit::checkbox(ui, label(action), value);
    }
}

fn shortcuts(ui: &mut Ui, app: &mut App) {
    kit::settings_page(ui, |ui| {
        kit::settings_heading(
            ui,
            tr("app.prefs.shortcuts"),
            tr("app.prefs.shortcuts_note"),
        );
        if let Some((shortcut, owner)) = app.taken {
            let args = [
                ("key", keys::label(shortcut)),
                ("action", look::plain_label(owner).to_owned()),
            ];
            let args = args.each_ref().map(|(k, v)| (*k, v.as_str()));
            let text = solidcraft_ui_text::format("app.prefs.taken", &args);
            kit::status_line(ui, &text, StatusTone::Warning);
        }
        let labels: Vec<_> = Action::ALL.iter().map(|a| look::plain_label(*a)).collect();
        for (menu, entries) in chrome::MENU {
            kit::settings_section(ui, menu, tr(menu), |ui| {
                kit::fitted_form(ui, &labels, |ui| {
                    for action in chrome::actions(entries) {
                        shortcut_row(ui, app, action);
                    }
                });
            });
        }
    });
}

fn shortcut_row(ui: &mut Ui, app: &mut App, action: Action) {
    let name = look::plain_label(action);
    let current = app.preferences().shortcuts.get(action);
    let recording = app.recording == Some(action);
    kit::row(ui, name, |ui| {
        ui.horizontal(|ui| {
            let (chord, empty) = match current {
                _ if recording => (String::new(), tr("app.prefs.press")),
                Some(shortcut) => (keys::label(shortcut), ""),
                None => (String::new(), tr("app.prefs.unassigned")),
            };
            let binding = ui
                .push_id(action.id(), |ui| {
                    kit::shortcut_binding(ui, &chord, empty, true)
                })
                .inner;
            binding.widget_info(|| {
                let value = if chord.is_empty() { empty } else { &chord };
                let text = format!("{name}: {value}");
                egui::WidgetInfo::labeled(egui::Role::Button, true, text)
            });
            if binding.clicked() {
                app.taken = None;
                app.recording = (!recording).then_some(action);
            } else if recording && binding.clicked_elsewhere() {
                app.recording = None;
            }
            if current.is_some() && !recording {
                let side = Tokens::get().control_height;
                let (rect, _) =
                    ui.allocate_exact_size(egui::vec2(side, side), egui::Sense::hover());
                let args = [("action", name)];
                let hint = solidcraft_ui_text::format("app.prefs.remove", &args);
                if kit::icon_button_at(ui, rect, "close", &hint).clicked() {
                    app.preferences().shortcuts.set(action, None);
                }
            }
        });
    });
}
