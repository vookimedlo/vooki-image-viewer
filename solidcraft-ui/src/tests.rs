//! Průchod aplikací bez okna: události dovnitř, stav a pixely ven.

use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use egui::{
    ColorImage, Context, Event, Key, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton,
    Pos2, RawInput, Rect, TextureId, TouchPhase, Vec2, pos2, vec2,
};
use image::{Rgb, RgbImage};
use solidcraft_ui_kit::test_support;
use vooki_core::{action::Action, shortcut::Shortcut};

use crate::app::App;

fn pressed(key: Key, modifiers: Modifiers) -> Event {
    Event::Key {
        key,
        physical_key: None,
        pressed: true,
        repeat: false,
        modifiers,
    }
}

struct Host {
    ctx: Context,
    app: App,
    size: Vec2,
    ppp: f32,
    time: f64,
    textures: HashMap<TextureId, ColorImage>,
    output: egui::FullOutput,
}

impl Host {
    fn new(start: &Path, size: Vec2, ppp: f32) -> Self {
        Self::with_settings(start, size, ppp, None)
    }

    fn with_settings(start: &Path, size: Vec2, ppp: f32, settings: Option<PathBuf>) -> Self {
        let ctx = Context::default();
        ctx.enable_accesskit();
        let mut app = App::new(&ctx, Some(start.to_path_buf()), settings);
        app.settings.preferences.language = "cs".into();
        let mut host = Self {
            ctx,
            app,
            size,
            ppp,
            time: 0.0,
            textures: HashMap::new(),
            output: Default::default(),
        };
        host.wait();
        host
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.frame_with(events, Vec::new());
    }

    fn frame_with(&mut self, events: Vec<Event>, dropped_files: Vec<egui::DroppedFileHandle>) {
        self.time += 1.0 / 60.0;
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
            time: Some(self.time),
            focused: true,
            events,
            dropped_files,
            ..Default::default()
        };
        let viewport = input.viewports.entry(input.viewport_id).or_default();
        viewport.native_pixels_per_point = Some(self.ppp);
        let app = &mut self.app;
        self.output = self.ctx.run_ui(input, |ui| app.show(ui, None));
        test_support::textures_update(&mut self.textures, &self.output.textures_delta);
        self.output.textures_delta.clear();
    }

    /// Nechá doběhnout dekódování, animace a odložené změny.
    fn wait(&mut self) {
        let end = Instant::now() + Duration::from_secs(60);
        loop {
            self.frame(Vec::new());
            if self.app.picture.is_some() || self.app.error.is_some() {
                break;
            }
            assert!(Instant::now() < end, "obrázek se nenačetl");
            std::thread::sleep(Duration::from_millis(5));
        }
        self.settle();
    }

    fn settle(&mut self) {
        for _ in 0..30 {
            self.frame(Vec::new());
        }
    }

    fn text(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.into())]);
        self.settle();
    }

    fn key(&mut self, key: Key) {
        self.chord(key, Modifiers::NONE);
    }

    fn chord(&mut self, key: Key, modifiers: Modifiers) {
        self.frame(vec![pressed(key, modifiers)]);
        self.settle();
    }

    /// Klávesa i se znakem, který napíše.
    fn typed(&mut self, key: Key, text: &str) {
        self.frame(vec![
            pressed(key, Modifiers::NONE),
            Event::Text(text.into()),
        ]);
        self.settle();
    }

    /// Výchozí zkratkou, na macOS je jiná.
    fn open_preferences(&mut self) {
        if cfg!(target_os = "macos") {
            self.chord(Key::Comma, Modifiers::COMMAND);
        } else {
            self.text("p");
        }
        assert!(self.app.prefs.open);
    }

    fn move_to(&mut self, at: Pos2) {
        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(Vec::new());
    }

    fn button(&mut self, at: Pos2, pressed: bool) {
        self.frame(vec![Event::PointerButton {
            pos: at,
            button: PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }

    fn click(&mut self, at: Pos2) {
        self.move_to(at);
        self.button(at, true);
        self.button(at, false);
        self.settle();
    }

    fn wheel(&mut self, delta: Vec2, modifiers: Modifiers) {
        self.frame(vec![Event::MouseWheel {
            unit: MouseWheelUnit::Line,
            delta,
            phase: TouchPhase::Move,
            source: MouseWheelSource::Wheel,
            modifiers,
        }]);
        self.frame(Vec::new());
    }

    /// Místa ovládacích prvků podle popisku pro čtečky obrazovky.
    fn find_all(&self, label: &str) -> Vec<Pos2> {
        let Some(update) = &self.output.platform_output.accesskit_update else {
            return Vec::new();
        };
        let named = update
            .nodes
            .iter()
            .filter(|(_, node)| node.label() == Some(label) || node.value() == Some(label));
        // Souřadnice jsou v bodech, měřítko nese až kořen stromu.
        named
            .filter_map(|(_, node)| node.bounds())
            .map(|b| pos2((b.x0 + b.x1) as f32 / 2.0, (b.y0 + b.y1) as f32 / 2.0))
            .collect()
    }

    fn find(&self, label: &str) -> Option<Pos2> {
        self.find_all(label).first().copied()
    }

    fn click_on(&mut self, label: &str) {
        let at = self
            .find(label)
            .unwrap_or_else(|| panic!("chybí „{label}“"));
        self.click(at);
    }

    fn save(&self, file: &Path) {
        let bounds = Rect::from_min_size(Pos2::ZERO, self.size);
        let shapes = self.output.shapes.clone();
        test_support::raster(&self.ctx, shapes, self.ppp, bounds, &self.textures)
            .save(file)
            .unwrap();
    }

    fn name(&self) -> String {
        self.app.file_name()
    }
}

/// Tři obrázky, z toho jeden ve složce uvnitř.
fn samples() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("Uvnitř")).unwrap();
    for (name, w, h) in [
        ("1.png", 1600, 1200),
        ("2.png", 300, 200),
        ("Uvnitř/3.png", 64, 64),
    ] {
        let image = RgbImage::from_fn(w, h, |x, y| Rgb([(x / 8) as u8, (y / 8) as u8, 90]));
        image.save(dir.path().join(name)).unwrap();
    }
    dir
}

fn start(dir: &Path) -> Host {
    Host::new(&dir.join("1.png"), vec2(1200.0, 800.0), 1.0)
}

/// Bod uprostřed plátna.
const CANVAS: Pos2 = pos2(740.0, 400.0);

#[test]
fn shortcuts_navigate_zoom_and_rotate() {
    let dir = samples();
    let mut host = start(dir.path());
    assert_eq!(host.name(), "1.png");
    host.text("]");
    host.wait();
    assert_eq!(host.name(), "2.png");
    assert_eq!(host.app.picture.as_ref().unwrap().size(), (300, 200));
    host.text(".");
    assert_eq!(host.app.picture.as_ref().unwrap().size(), (200, 300));
    host.text("*");
    host.text("+");
    assert!((host.app.view.zoom() - 1.1).abs() < 1e-9);
    host.text("w");
    assert!(host.app.view.is_fit());
}

#[test]
fn wheel_pans_and_ctrl_wheel_zooms_at_pointer() {
    let dir = samples();
    let mut host = start(dir.path());
    host.text("*");
    host.move_to(CANVAS);
    let before = host.app.view.placement().unwrap().source;
    host.wheel(vec2(0.0, -1.0), Modifiers::NONE);
    let after = host.app.view.placement().unwrap().source;
    assert_eq!(after.1 - before.1, 120.0);
    host.wheel(vec2(0.0, 1.0), Modifiers::CTRL);
    assert!((host.app.view.zoom() - (1.0 + 15.0 / 325.0)).abs() < 1e-9);
    // Nad stromem kolečko obrázkem nehýbe.
    let zoomed = host.app.view.placement();
    host.move_to(pos2(100.0, 400.0));
    host.wheel(vec2(0.0, 1.0), Modifiers::CTRL);
    assert_eq!(host.app.view.placement(), zoomed);
}

#[test]
fn drag_pans_the_picture() {
    let dir = samples();
    let mut host = start(dir.path());
    host.text("*");
    let before = host.app.view.placement().unwrap().source;
    host.move_to(CANVAS);
    host.button(CANVAS, true);
    for step in 1..=10 {
        host.frame(vec![Event::PointerMoved(
            CANVAS - vec2(0.0, 5.0 * step as f32),
        )]);
    }
    host.button(CANVAS - vec2(0.0, 50.0), false);
    let after = host.app.view.placement().unwrap().source;
    assert!(
        (after.1 - before.1 - 50.0).abs() <= 10.0,
        "{before:?} {after:?}"
    );
}

#[test]
fn tool_bar_and_menu_run_actions() {
    let dir = samples();
    let mut host = start(dir.path());
    host.click_on("Další obrázek");
    host.wait();
    assert_eq!(host.name(), "2.png");
    host.click_on("Otočit doprava");
    assert_eq!(host.app.picture.as_ref().unwrap().size(), (200, 300));
    host.click_on("Zobrazení");
    host.click_on("Stavový řádek");
    assert!(!host.app.panels.status_bar);
    // Otevřené menu následuje ukazatel.
    host.click_on("Soubor");
    let next = host.find("Nápověda").unwrap();
    host.move_to(next);
    host.settle();
    host.click_on("O aplikaci");
    let zoom = host.app.view.zoom();
    host.text("+");
    assert_eq!(host.app.view.zoom(), zoom, "dialog má zkratky zablokovat");
    host.key(Key::Escape);
    host.text("*");
    host.text("+");
    assert!((host.app.view.zoom() - 1.1).abs() < 1e-9);
}

#[test]
fn tree_opens_folders_and_pictures() {
    let dir = samples();
    let mut host = start(dir.path());
    let rows = host.app.tree.rows().len();
    host.click_on("Uvnitř");
    assert_eq!(host.app.tree.rows().len(), rows + 1);
    host.click_on("3.png");
    host.wait();
    assert_eq!(host.name(), "3.png");
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        unreachable!("aplikace čte soubory podle cesty")
    }
}

#[test]
fn dropped_file_is_opened() {
    let dir = samples();
    let mut host = start(dir.path());
    let other = tempfile::tempdir().unwrap();
    let path = other.path().join("jiny.png");
    RgbImage::new(3, 2).save(&path).unwrap();
    host.frame_with(Vec::new(), vec![Arc::new(Dropped(path.clone()))]);
    host.settle();
    assert_eq!(host.app.current.as_deref(), Some(path.as_path()));
}

#[test]
fn fullscreen_hides_everything_and_escape_restores() {
    let dir = samples();
    let mut host = start(dir.path());
    host.text("n");
    host.text("f");
    assert!(host.app.is_fullscreen());
    assert_eq!(host.find("Soubor"), None);
    host.key(Key::Escape);
    assert!(!host.app.is_fullscreen());
    assert!(!host.app.panels.navigation && host.app.panels.tool_bar);
}

#[test]
fn error_replaces_the_picture() {
    let dir = samples();
    let broken = dir.path().join("0.png");
    std::fs::write(&broken, b"tohle neni png").unwrap();
    let host = Host::new(&broken, vec2(900.0, 600.0), 1.0);
    assert!(host.app.picture.is_none());
    assert!(
        host.app
            .error
            .as_ref()
            .unwrap()
            .starts_with("Obrázek nejde načíst")
    );
}

#[test]
fn preferences_can_be_searched() {
    let dir = samples();
    let mut host = start(dir.path());
    host.open_preferences();
    host.text("pozadí");
    assert_eq!(host.app.prefs.filter, "pozadí");
    assert!(host.find("Barva pozadí").is_some());
    assert_eq!(host.find("Barva okraje"), None);
}

/// Pixel na místě v bodech, měřítko testů je 1.
fn pixel(host: &Host, at: Pos2) -> [u8; 3] {
    let bounds = Rect::from_min_size(Pos2::ZERO, host.size);
    let shapes = host.output.shapes.clone();
    let image = test_support::raster(&host.ctx, shapes, host.ppp, bounds, &host.textures);
    let [r, g, b, _] = image.get_pixel(at.x as u32, at.y as u32).0;
    [r, g, b]
}

#[test]
fn information_lists_the_file() {
    let dir = samples();
    let mut host = start(dir.path());
    assert!(host.find("1600 px").is_some() && host.find("1200 px").is_some());
    host.text("e");
    assert_eq!(host.find("1600 px"), None);
}

#[test]
fn history_follows_shown_pictures() {
    let dir = samples();
    let mut host = start(dir.path());
    host.text("]");
    host.wait();
    let names = |host: &Host| -> Vec<_> {
        let files = host.app.settings.recent.iter();
        files.map(|p| p.file_name().unwrap().to_owned()).collect()
    };
    assert_eq!(names(&host), ["2.png", "1.png"]);

    // Soubor otevřený z historie její pořadí nemění.
    let folder = dir
        .path()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    host.click_on("Soubor");
    host.click_on("Naposledy otevřené");
    host.click_on(&format!("1.png – {folder}"));
    host.wait();
    assert_eq!(host.name(), "1.png");
    assert_eq!(names(&host), ["2.png", "1.png"]);

    host.chord(Key::C, Modifiers::ALT);
    assert!(host.app.settings.recent.is_empty());
}

#[test]
fn settings_survive_a_restart() {
    let dir = samples();
    let file = dir.path().join("config/settings.json");
    let picture = dir.path().join("1.png");
    let open = || Host::with_settings(&picture, vec2(900.0, 700.0), 1.0, Some(file.clone()));
    let mut host = open();
    host.app.settings.preferences.window.navigation = false;
    host.app.settings.preferences.start_fullscreen = true;
    host.app.settings.preferences.fullscreen.status_bar = true;
    host.app.settings.preferences.fullscreen.navigation = true;
    host.settle();

    let host = open();
    assert_eq!(host.app.settings.recent, [picture.as_path()]);
    assert!(host.app.is_fullscreen());
    // Panel skrytý v okně neukáže ani celá obrazovka.
    let panels = host.app.panels;
    assert!(panels.status_bar && !panels.navigation && !panels.tool_bar);
}

#[test]
fn preferences_apply_at_once_and_cancel_reverts() {
    let dir = samples();
    let mut host = start(dir.path());
    host.open_preferences();
    assert_eq!(host.app.prefs.filter, "", "zkratka nepatří do hledání");
    // Stejně se jmenuje i nabídka v titulku, ta leží nad stránkami předvoleb.
    let pages = host.find_all("Obrázek").into_iter();
    let page = pages.max_by(|a, b| a.x.total_cmp(&b.x)).unwrap();
    host.click(page);
    host.click_on("Přizpůsobit obrázky oknu");
    assert!(host.app.view.is_fit());
    host.click_on("Zrušit");
    assert!(!host.app.prefs.open && !host.app.view.is_fit());

    host.open_preferences();
    host.click_on("Přizpůsobit obrázky oknu");
    host.click_on("OK");
    assert!(!host.app.prefs.open && host.app.view.is_fit());
}

#[test]
fn shortcut_can_be_recorded_and_taken_over() {
    let dir = samples();
    let mut host = start(dir.path());
    host.open_preferences();
    host.click_on("Zkratky");
    host.click_on("Otevřít soubor: O");
    assert_eq!(host.app.recording, Some(Action::OpenFile));
    host.key(Key::Escape);
    assert!(host.app.recording.is_none() && host.app.prefs.open);

    host.click_on("Otevřít soubor: O");
    host.typed(Key::Q, "q");
    let shortcuts = &host.app.settings.preferences.shortcuts;
    assert_eq!(shortcuts.find(Shortcut::typed('q')), Some(Action::OpenFile));
    assert_eq!(shortcuts.get(Action::Quit), None);
    let note = "Zkratku Q dosud používal příkaz Konec, ten je teď bez zkratky.";
    assert!(host.find(note).is_some());

    host.click_on("Obnovit výchozí hodnoty stránky");
    let shortcuts = &host.app.settings.preferences.shortcuts;
    assert_eq!(*shortcuts, Default::default());
}

#[test]
fn language_changes_without_restart() {
    let dir = samples();
    let mut host = start(dir.path());
    host.app.settings.preferences.language = "en".into();
    host.settle();
    assert!(host.find("File").is_some() && host.find("Next Image").is_some());
    assert_eq!(host.find("Zobrazení"), None);
}

#[test]
fn background_and_border_are_painted() {
    let dir = samples();
    let mut host = Host::new(&dir.path().join("2.png"), vec2(1200.0, 800.0), 1.0);
    for key in ["n", "e", "t", "s"] {
        host.text(key);
    }
    let preferences = &mut host.app.settings.preferences;
    preferences.background_color = [10, 20, 30];
    preferences.border_color = [200, 100, 50];
    host.settle();
    let top = solidcraft_ui_kit::app_bar::HEIGHT;
    let corner = pos2(1200.0 - 300.0, 800.0 + top - 200.0) / 2.0;
    let inside = corner + vec2(1.0, 1.0);
    assert_eq!(pixel(&host, corner - vec2(2.0, 2.0)), [10, 20, 30]);
    assert_eq!(pixel(&host, inside), [0, 0, 90]);
    host.app.settings.preferences.border = true;
    host.settle();
    assert_eq!(pixel(&host, inside), [200, 100, 50]);
    assert_eq!(pixel(&host, corner + vec2(4.0, 4.0)), [0, 0, 90]);
}

#[test]
fn animation_plays_and_keeps_rotation() {
    let dir = samples();
    let file = dir.path().join("anim.gif");
    let mut gif = image::codecs::gif::GifEncoder::new(std::fs::File::create(&file).unwrap());
    for red in [0, 255] {
        let pixels = image::RgbaImage::from_pixel(8, 4, image::Rgba([red, 0, 0, 255]));
        let delay = image::Delay::from_numer_denom_ms(30, 1);
        gif.encode_frame(image::Frame::from_parts(pixels, 0, 0, delay))
            .unwrap();
    }
    drop(gif);
    let mut host = Host::new(&file, vec2(1200.0, 800.0), 1.0);
    host.text(".");
    let mut seen = std::collections::HashSet::new();
    let end = Instant::now() + Duration::from_secs(20);
    while seen.len() < 2 {
        assert!(Instant::now() < end, "animace stojí");
        std::thread::sleep(Duration::from_millis(5));
        host.frame(Vec::new());
        assert_eq!(host.app.picture.as_ref().unwrap().size(), (4, 8));
        seen.insert(pixel(&host, pos2(590.0, 404.0)));
    }
    assert_eq!(seen, [[0, 0, 0], [255, 0, 0]].into());
}

#[test]
fn help_dialogs_open_and_close() {
    let dir = samples();
    let mut host = start(dir.path());
    for (item, text) in [
        ("Podporované formáty", "Quite OK Image Format"),
        ("O komponentách", "OFL-1.1"),
        ("Poznámky k vydání", "v2025.11.30"),
        ("O aplikaci", "Michal Duda"),
    ] {
        host.click_on("Nápověda");
        host.click_on(item);
        assert!(host.find(text).is_some(), "{item}");
        host.key(Key::Escape);
        assert!(host.app.dialog.is_none(), "{item}");
    }
}

/// Každý text použitý v kódu musí být v obou jazycích.
#[test]
fn texts_are_complete() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let texts = |name: &str| -> std::collections::BTreeMap<String, String> {
        let json = std::fs::read_to_string(source.join("texts").join(name)).unwrap();
        serde_json::from_str(&json).unwrap()
    };
    let (cs, en) = (texts("cs.json"), texts("en.json"));
    assert!(cs.keys().eq(en.keys()));
    for action in Action::ALL {
        assert!(cs.contains_key(action.id()), "{}", action.id());
    }
    for entry in std::fs::read_dir(&source).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") || path.ends_with("tests.rs") {
            continue;
        }
        let code = std::fs::read_to_string(&path).unwrap();
        for part in code.split("\"app.").skip(1) {
            let id = format!("app.{}", part.split('"').next().unwrap());
            assert!(id.contains('{') || cs.contains_key(&id), "{id} v {path:?}");
        }
    }
    for id in "orientation date flash iso aperture exposure focal_length camera_maker \
               camera_model lens_maker lens_model lens_focal_length latitude longitude \
               altitude orientation.1 orientation.8 flash.fired flash.off"
        .split_whitespace()
    {
        assert!(cs.contains_key(&format!("app.info.{id}")), "{id}");
    }
}

/// Snímky pro ruční prohlídku:
/// `VOOKI_VZORKY=<složka> VOOKI_SNIMKY=<složka> cargo test snapshots -- --ignored`
#[test]
#[ignore = "jen ukládá snímky"]
fn snapshots() {
    let samples = PathBuf::from(std::env::var_os("VOOKI_VZORKY").expect("VOOKI_VZORKY"));
    let out = PathBuf::from(std::env::var_os("VOOKI_SNIMKY").expect("VOOKI_SNIMKY"));
    let mut host = Host::new(&samples, vec2(1200.0, 800.0), 1.5);
    let themes = std::env::var("VOOKI_MOTIVY").unwrap_or("dark,light".into());
    for theme in themes.split(',') {
        host.app.settings.preferences.theme = theme.into();
        host.settle();
        host.save(&out.join(format!("okno-{theme}.png")));
    }
    host.click_on("Zobrazení");
    host.save(&out.join("menu.png"));
    host.key(Key::Escape);
    host.key(Key::F1);
    host.save(&out.join("o-aplikaci.png"));
    host.key(Key::Escape);
    host.click_on("Nápověda");
    host.click_on("Podporované formáty");
    host.save(&out.join("formaty.png"));
    host.key(Key::Escape);
    host.open_preferences();
    for page in ["Obecné", "Obrázek", "Panely", "Zkratky"] {
        // Stejně se jmenuje i nabídka, stránku proto určuje pořadí.
        host.app.prefs.section = ["Obecné", "Obrázek", "Panely", "Zkratky"]
            .iter()
            .position(|p| *p == page)
            .unwrap();
        host.settle();
        host.save(&out.join(format!("predvolby-{page}.png")));
    }
    host.text("okraj");
    host.save(&out.join("predvolby-hledani.png"));
}
