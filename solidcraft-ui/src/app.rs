//! Stav aplikace a příkazy. Chování odpovídá variantě nad winio.

use std::{
    hash::{DefaultHasher, Hash, Hasher},
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver},
    time::Instant,
};

use egui::{Context, Event, Key, Rect, Ui, ViewportCommand};
use solidcraft_ui_kit::{
    Menu,
    browser::{BrowserState, NodeId},
    prefs_appearance::AppearanceSettings,
    prefs_window, window_chrome,
};
use vooki_core::{
    action::Action,
    animation::Animation,
    catalog::Catalog,
    formats,
    loader::{LoadError, Loaded},
    metadata::Property,
    picture::Picture,
    settings::{Panels, Preferences, Settings},
    shortcut::Shortcut,
    tree::FolderTree,
    view::{View, ZOOM_STEP},
    worker::Worker,
};

use crate::{
    canvas::Frame,
    chrome,
    dialogs::Dialog,
    keys,
    look::{self, tr},
};

pub const NAME: &str = "VookiImageViewer";
const SCROLL_STEP: f64 = 60.0;

/// Co se stalo při kreslení a má se provést po něm.
pub enum Request {
    Run(Action),
    Theme(String),
    Root(PathBuf),
    Show(PathBuf),
    /// Soubor z historie, její pořadí se tím nemění.
    Recent(PathBuf),
    Fold(usize, bool),
}

pub struct App {
    worker: Worker,
    results: Receiver<(PathBuf, Result<Loaded, LoadError>)>,
    pub tree: FolderTree,
    /// Identita řádků stromu pro sadu, ve stejném pořadí jako `tree.rows()`.
    pub row_ids: Vec<NodeId>,
    pub browser: BrowserState,
    pub catalog: Catalog,
    pub view: View,
    pub picture: Option<Picture>,
    pub frame: Option<Frame>,
    /// Naposledy vyžádaný soubor, výsledky pro jiné se zahodí.
    pub current: Option<PathBuf>,
    pub file_size: u64,
    pub error: Option<String>,
    pub panels: Panels,
    before_fullscreen: Option<Panels>,
    appearance: AppearanceSettings,
    pub metadata: Vec<Property>,
    animation: Option<Animation>,
    /// Má se `current` po načtení zapsat do historie?
    remember: bool,
    pub settings: Settings,
    /// Podoba, která už je na disku.
    saved: Settings,
    settings_file: Option<PathBuf>,
    pub prefs: prefs_window::State<Preferences>,
    /// Příkaz, který v předvolbách čeká na novou zkratku.
    pub recording: Option<Action>,
    /// Zkratka, kterou právě nahraný příkaz vzal jinému.
    pub taken: Option<(Shortcut, Action)>,
    pub dialog: Option<Dialog>,
}

impl App {
    /// Bez `settings_file` se nastavení nikam neukládá.
    pub fn new(ctx: &Context, start: Option<PathBuf>, settings_file: Option<PathBuf>) -> Self {
        look::install(ctx);
        let settings = settings_file
            .as_deref()
            .map(Settings::load)
            .unwrap_or_default();
        let (tx, results) = mpsc::channel();
        let repaint = ctx.clone();
        let worker = Worker::new(move |path, result| {
            // Příjemce zmizí jen při ukončení aplikace.
            let _ = tx.send((path, result));
            repaint.request_repaint();
        });
        let mut this = Self {
            worker,
            results,
            tree: FolderTree::default(),
            row_ids: Vec::new(),
            browser: BrowserState::default(),
            catalog: Catalog::default(),
            view: View::default(),
            picture: None,
            frame: None,
            current: None,
            file_size: 0,
            error: None,
            panels: settings.preferences.window,
            before_fullscreen: None,
            appearance: AppearanceSettings::default(),
            metadata: Vec::new(),
            animation: None,
            remember: false,
            saved: settings.clone(),
            settings,
            settings_file,
            prefs: Default::default(),
            recording: None,
            taken: None,
            dialog: None,
        };
        this.view.set_fit(this.settings.preferences.fit_to_window);
        if this.settings.preferences.start_fullscreen {
            this.toggle_fullscreen(ctx);
        }
        match start {
            Some(path) => this.open(ctx, &std::path::absolute(&path).unwrap_or(path), true),
            None => {
                let root = dirs::picture_dir().or_else(|| std::env::current_dir().ok());
                this.set_root(&root.unwrap_or_default());
            }
        }
        this
    }

    pub fn is_fullscreen(&self) -> bool {
        self.before_fullscreen.is_some()
    }

    /// Celé okno. `host` chybí jen v testech, slouží jako rodič dialogů.
    pub fn show(&mut self, ui: &mut Ui, host: Option<&eframe::Frame>) {
        let ctx = ui.ctx().clone();
        let _language = solidcraft_ui_text::scope(&self.settings.preferences.language);
        self.appearance
            .theme
            .clone_from(&self.settings.preferences.theme);
        look::apply(&ctx, &self.appearance);
        self.receive();
        self.animate(&ctx);
        self.dropped(&ctx);
        self.record_shortcut(&ctx);
        for action in self.shortcuts(&ctx) {
            self.run(action, &ctx, host);
        }

        let ppp = ctx.pixels_per_point();
        // Hranice plátna musí ležet na celých pixelech, jinak by se obraz rozmazal.
        let snap = |v: f32| (v * ppp).round() / ppp;
        let mut requests = Vec::new();
        let mut rest = ui.max_rect();
        if !self.is_fullscreen() {
            let (bar, below) =
                rest.split_top_bottom_at_y(snap(rest.top() + solidcraft_ui_kit::app_bar::HEIGHT));
            chrome::title_bar(self, ui, bar, &mut requests);
            rest = below;
        }
        if self.panels.status_bar {
            let (above, bar) =
                rest.split_top_bottom_at_y(snap(rest.bottom() - crate::panels::STATUS_HEIGHT));
            self.status_bar(ui, bar);
            rest = above;
        }
        if self.panels.navigation {
            let width = self.settings.navigation_width.min(rest.width() * 0.4);
            let (side, area) = rest.split_left_right_at_x(snap(rest.left() + width));
            self.navigation(ui, side, &mut requests);
            rest = area;
        }
        if self.panels.information {
            let width = self.settings.information_width.min(rest.width() * 0.5);
            let (area, side) = rest.split_left_right_at_x(snap(rest.right() - width));
            self.information(ui, side);
            rest = area;
        }
        let tool_bar = self
            .panels
            .tool_bar
            .then(|| crate::panels::tool_bar_rect(rest));
        self.canvas(ui, rest, tool_bar.unwrap_or(Rect::NOTHING));
        if let Some(bar) = tool_bar {
            self.tool_bar(ui, bar, &mut requests);
        }
        if chrome::CUSTOM_TITLE_BAR {
            window_chrome::resize_zones(ui);
        }
        self.preferences_window(&ctx);
        if self.dialog.as_ref().is_some_and(|d| !d.show(&ctx)) {
            self.dialog = None;
        }

        if !requests.is_empty() {
            for request in requests {
                self.handle(request, &ctx, host);
            }
            ctx.request_repaint();
        }
        // Rozdělané předvolby a tažení panelů se neukládají.
        if !self.prefs.open && !ctx.input(|i| i.pointer.any_down()) {
            self.save_settings();
        }
    }

    fn save_settings(&mut self) {
        if self.settings == self.saved {
            return;
        }
        if let Some(file) = &self.settings_file
            && let Err(e) = self.settings.save(file)
        {
            // Další pokus přijde až s další změnou.
            let args = [("reason", e.to_string())];
            let args = args.each_ref().map(|(k, v)| (*k, v.as_str()));
            let text = solidcraft_ui_text::format("app.error.save", &args);
            self.dialog = Some(Dialog::Problem(text));
        }
        self.saved = self.settings.clone();
    }

    /// Vystřídá snímek animace, když přišel jeho čas.
    fn animate(&mut self, ctx: &Context) {
        let (Some(animation), Some(picture)) = (&mut self.animation, &mut self.picture) else {
            return;
        };
        let step = animation.step(Instant::now());
        if let Some(pixels) = step.pixels {
            picture.set_frame(pixels);
            if let Some(frame) = &mut self.frame {
                frame.stale = true;
            }
        }
        match step.wait {
            Some(wait) => ctx.request_repaint_after(wait),
            None => self.animation = None,
        }
    }

    fn receive(&mut self) {
        while let Ok((path, result)) = self.results.try_recv() {
            if self.current.as_ref() != Some(&path) {
                continue;
            }
            self.frame = None;
            match result {
                Ok(loaded) => {
                    let (w, h) = loaded.picture.size();
                    self.view.set_image(w, h);
                    self.file_size = loaded.file_size;
                    self.picture = Some(loaded.picture);
                    self.metadata = loaded.metadata;
                    self.animation = loaded.animation;
                    self.error = None;
                    if self.remember {
                        self.settings.add_recent(&path);
                    }
                }
                Err(e) => {
                    self.view.set_image(0, 0);
                    self.picture = None;
                    self.animation = None;
                    let args = [("reason", e.to_string())];
                    let args = args.each_ref().map(|(k, v)| (*k, v.as_str()));
                    self.error = Some(solidcraft_ui_text::format("app.error.load", &args));
                }
            }
        }
    }

    fn shortcuts(&self, ctx: &Context) -> Vec<Action> {
        let busy = self.prefs.open || self.dialog.is_some();
        if busy || ctx.text_edit_focused() || Menu::any_open(ctx) {
            return Vec::new();
        }
        let events = ctx.input(|i| i.events.clone());
        let shortcuts = &self.settings.preferences.shortcuts;
        let mut actions: Vec<_> = keys::presses(&events)
            .into_iter()
            .filter_map(|press| press.meanings().find_map(|s| shortcuts.find(s)))
            .collect();
        if self.is_fullscreen() && ctx.input(|i| i.key_pressed(Key::Escape)) {
            actions.push(Action::Fullscreen);
        }
        if !actions.is_empty() {
            // Okno, které příkaz otevře, by si stejný znak vzalo do hledání.
            ctx.input_mut(|i| i.events.retain(|e| !matches!(e, Event::Text(_))));
        }
        actions
    }

    fn handle(&mut self, request: Request, ctx: &Context, host: Option<&eframe::Frame>) {
        match request {
            Request::Run(action) => self.run(action, ctx, host),
            Request::Theme(id) => self.settings.preferences.theme = id,
            Request::Recent(path) => self.open(ctx, &path, false),
            Request::Root(path) => self.set_root(&path),
            Request::Show(path) => {
                if self.current.as_ref() != Some(&path) {
                    self.show_file(ctx, &path, true);
                }
            }
            Request::Fold(at, open) => {
                if open {
                    self.tree.expand(at);
                } else {
                    self.tree.collapse(at);
                }
                self.tree_changed();
            }
        }
    }

    fn run(&mut self, action: Action, ctx: &Context, host: Option<&eframe::Frame>) {
        if action.needs_image() && self.picture.is_none() {
            return;
        }
        match action {
            Action::OpenFile => {
                let dialog = dialog(host)
                    .set_title(tr("app.dialog.file"))
                    .add_filter(
                        tr("app.dialog.images"),
                        &formats::extensions().collect::<Vec<_>>(),
                    )
                    .add_filter(tr("app.dialog.all"), &["*"]);
                if let Some(path) = dialog.pick_file() {
                    self.open(ctx, &path, true);
                }
            }
            Action::OpenFolder => {
                if let Some(path) = dialog(host)
                    .set_title(tr("app.dialog.folder"))
                    .pick_folder()
                {
                    self.open(ctx, &path, true);
                }
            }
            Action::Quit => ctx.send_viewport_cmd(ViewportCommand::Close),
            Action::Fullscreen => self.toggle_fullscreen(ctx),
            Action::RotateLeft => self.edit(true, Picture::rotate_left),
            Action::RotateRight => self.edit(true, Picture::rotate_right),
            Action::FlipHorizontally => self.edit(false, Picture::flip_horizontally),
            Action::FlipVertically => self.edit(false, Picture::flip_vertically),
            Action::ZoomIn => self.view.zoom_by(ZOOM_STEP, None),
            Action::ZoomOut => self.view.zoom_by(-ZOOM_STEP, None),
            Action::ZoomReset => self.view.reset_zoom(),
            Action::FitToWindow => self.view.set_fit(!self.view.is_fit()),
            Action::Previous => self.step(ctx, -1),
            Action::Next => self.step(ctx, 1),
            Action::ScrollUp => self.view.pan(0.0, SCROLL_STEP),
            Action::ScrollDown => self.view.pan(0.0, -SCROLL_STEP),
            Action::ScrollLeft => self.view.pan(SCROLL_STEP, 0.0),
            Action::ScrollRight => self.view.pan(-SCROLL_STEP, 0.0),
            Action::ToggleStatusBar => self.panels.status_bar = !self.panels.status_bar,
            Action::ToggleNavigation => self.panels.navigation = !self.panels.navigation,
            Action::ToggleToolBar => self.panels.tool_bar = !self.panels.tool_bar,
            Action::ToggleInformation => self.panels.information = !self.panels.information,
            Action::ClearHistory => self.settings.recent.clear(),
            Action::Settings => self.prefs.open = true,
            Action::About => self.dialog = Some(Dialog::About),
            Action::AboutComponents => self.dialog = Some(Dialog::Components),
            Action::SupportedFormats => self.dialog = Some(Dialog::Formats),
            Action::ReleaseNotes => self.dialog = Some(Dialog::ReleaseNotes),
        }
    }

    fn edit(&mut self, rotates: bool, change: impl FnOnce(&mut Picture)) {
        if let Some(picture) = &mut self.picture {
            change(picture);
            if let Some(frame) = &mut self.frame {
                frame.stale = true;
            }
            if rotates {
                self.view.image_rotated();
            }
        }
    }

    fn toggle_fullscreen(&mut self, ctx: &Context) {
        self.panels = match self.before_fullscreen.take() {
            Some(panels) => panels,
            None => {
                self.before_fullscreen = Some(self.panels);
                self.panels & self.settings.preferences.fullscreen
            }
        };
        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(self.is_fullscreen()));
    }

    /// Otevře soubor, nebo první obrázek složky, a přesune tam strom.
    fn open(&mut self, ctx: &Context, path: &Path, remember: bool) {
        if path.is_dir() {
            self.set_root(path);
            let first = Catalog::from_dir(path).unwrap_or_default();
            if let Some(first) = first.current() {
                self.show_file(ctx, first, remember);
            }
            return;
        }
        let inside = self.tree.root().is_some_and(|root| path.starts_with(root));
        if !inside && let Some(parent) = path.parent() {
            self.set_root(parent);
        }
        self.show_file(ctx, path, remember);
    }

    /// Otevře první soubor přetažený do okna, na macOS i předaný z Finderu.
    fn dropped(&mut self, ctx: &Context) {
        let first = ctx.input(|i| i.raw.dropped_files.first().map(|f| f.path().to_path_buf()));
        if let Some(path) = first {
            self.open(ctx, &path, true);
        }
    }

    /// Zobrazí soubor a srovná podle něj seznam obrázků ve složce.
    fn show_file(&mut self, ctx: &Context, path: &Path, remember: bool) {
        self.catalog = Catalog::from_file(path).unwrap_or_default();
        self.request(ctx, path, remember);
    }

    fn step(&mut self, ctx: &Context, step: isize) {
        if let Some(path) = self.catalog.advance(step).map(Path::to_path_buf) {
            self.request(ctx, &path, true);
        }
    }

    /// Pošle soubor k dekódování a ukáže ho ve stromu.
    fn request(&mut self, ctx: &Context, path: &Path, remember: bool) {
        self.remember = remember;
        self.current = Some(path.to_path_buf());
        self.worker.load(path.to_path_buf());
        let (_, row) = self.tree.reveal(path);
        self.tree_changed();
        if let Some(id) = row.and_then(|row| self.row_ids.get(row)) {
            self.browser.reveal(*id);
        }
        ctx.send_viewport_cmd(ViewportCommand::Title(format!(
            "{} – {NAME}",
            self.file_name()
        )));
    }

    pub fn file_name(&self) -> String {
        let name = self.current.as_deref().and_then(Path::file_name);
        name.unwrap_or_default().to_string_lossy().into_owned()
    }

    fn set_root(&mut self, root: &Path) {
        self.tree = FolderTree::new(root);
        self.tree_changed();
    }

    fn tree_changed(&mut self) {
        self.row_ids.clear();
        self.row_ids.extend(self.tree.rows().iter().map(|row| {
            let mut hasher = DefaultHasher::new();
            row.path.hash(&mut hasher);
            hasher.finish()
        }));
    }
}

fn dialog(host: Option<&eframe::Frame>) -> rfd::FileDialog {
    match host {
        Some(host) => rfd::FileDialog::new().set_parent(host),
        None => rfd::FileDialog::new(),
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.show(ui, Some(frame));
    }

    fn on_exit(&mut self) {
        self.save_settings();
    }
}
