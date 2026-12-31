//! Hlavní okno: propojuje jádro s ovládacími prvky.

use std::path::{Path, PathBuf};

use image::DynamicImage;
use vooki_core::{
    action::Action,
    catalog::Catalog,
    formats,
    loader::{LoadError, Loaded, format_size},
    picture::Picture,
    tree::FolderTree,
    view::{Placement, View, ZOOM_STEP},
    worker::Worker,
};
use winio::prelude::*;

use crate::{
    menu::AppMenu,
    platform::{self, HostEvent, TreeEvent},
    toolbar::AppToolBar,
};

const NAVIGATION_WIDTH: f64 = 280.0;
const NAVIGATION_BUTTONS: f64 = 40.0;
const STATUS_HEIGHT: f64 = 28.0;
const SCROLL_STEP: f64 = 60.0;
const DRAG_THRESHOLD: f64 = 10.0;
/// Kolik zoomu přidá jeden stupeň kolečka, stejně jako v C++ verzi.
const ZOOM_PER_DEGREE: f64 = 1.0 / 325.0;

#[derive(Debug, Clone, Copy)]
struct Panels {
    tool_bar: bool,
    navigation: bool,
    status_bar: bool,
}

#[derive(Debug, Clone, Copy)]
struct Drag {
    last: Point,
    /// Tažení začne až po překonání prahu, aby klik obrázkem necukl.
    active: bool,
}

/// Hotový výřez, platí do změny umístění nebo pixelů.
struct Frame {
    placement: Placement,
    image: DrawingImage,
}

pub struct MainWindow {
    menu: Child<AppMenu>,
    toolbar: Child<AppToolBar>,
    up: Child<Button>,
    home: Child<Button>,
    documents: Child<Button>,
    pictures: Child<Button>,
    list: Child<ListBox>,
    canvas: Child<Canvas>,
    status_path: Child<Label>,
    status_position: Child<Label>,
    status_dimensions: Child<Label>,
    status_size: Child<Label>,
    status_zoom: Child<Label>,
    window: Child<Window>,

    worker: Worker,
    tree: FolderTree,
    catalog: Catalog,
    view: View,
    picture: Option<Picture>,
    frame: Option<Frame>,
    /// Naposledy vyžádaný soubor, výsledky pro jiné se zahodí.
    current: Option<PathBuf>,
    file_size: u64,
    error: Option<String>,
    panels: Panels,
    before_fullscreen: Option<Panels>,
    drag: Option<Drag>,
    mouse: Point,
}

pub enum Message {
    Noop,
    Close,
    Redraw,
    Action(Action),
    Host(HostEvent),
    Tree(TreeEvent),
    TreeSelected,
    GoUp,
    GoTo(Option<PathBuf>),
    MouseDown(MouseButton),
    MouseUp,
    MouseMove(Point),
    Wheel(Vector),
    Loaded(PathBuf, Box<std::result::Result<Loaded, LoadError>>),
}

impl Component for MainWindow {
    type Error = Error;
    type Event = ();
    type Init<'a> = Option<PathBuf>;
    type Message = Message;

    async fn init(start: Self::Init<'_>, sender: &ComponentSender<Self>) -> Result<Self> {
        init! {
            window: Window = (()) => {
                text: "VookiImageViewer",
                size: Size::new(1200.0, 800.0),
            },
            menu: AppMenu = (&window),
            toolbar: AppToolBar = (&window),
            up: Button = (&window),
            home: Button = (&window),
            documents: Button = (&window),
            pictures: Button = (&window),
            list: ListBox = (&window),
            canvas: Canvas = (&window),
            status_path: Label = (&window),
            status_position: Label = (&window) => { halign: HAlign::Right },
            status_dimensions: Label = (&window) => { halign: HAlign::Right },
            status_size: Label = (&window) => { halign: HAlign::Right },
            status_zoom: Label = (&window) => { halign: HAlign::Right },
        }

        for (button, text) in [
            (&mut up, "Nahoru"),
            (&mut home, "Domů"),
            (&mut documents, "Dokumenty"),
            (&mut pictures, "Obrázky"),
        ] {
            platform::name_button(button, text)?;
        }

        let tx = sender.clone();
        platform::attach(&window, &canvas, move |e| tx.post(Message::Host(e)))?;
        let tx = sender.clone();
        platform::tree_attach(&list, move |e| tx.post(Message::Tree(e)))?;

        let tx = sender.clone();
        let worker = Worker::new(move |path, result| {
            tx.post(Message::Loaded(path, Box::new(result)));
        });

        let mut this = Self {
            menu,
            toolbar,
            up,
            home,
            documents,
            pictures,
            list,
            canvas,
            status_path,
            status_position,
            status_dimensions,
            status_size,
            status_zoom,
            window,
            worker,
            tree: FolderTree::default(),
            catalog: Catalog::default(),
            view: View::default(),
            picture: None,
            frame: None,
            current: None,
            file_size: 0,
            error: None,
            panels: Panels {
                tool_bar: true,
                navigation: true,
                status_bar: true,
            },
            before_fullscreen: None,
            drag: None,
            mouse: Point::zero(),
        };
        this.sync_controls()?;
        match start {
            Some(path) => this.open(&absolute(path))?,
            None => {
                let root = dirs::picture_dir().or_else(|| std::env::current_dir().ok());
                this.set_root(&root.unwrap_or_default())?;
            }
        }
        this.window.show()?;
        Ok(this)
    }

    async fn start(&mut self, sender: &ComponentSender<Self>) -> ! {
        start! {
            sender,
            self.window => {
                WindowEvent::Close => Message::Close,
                WindowEvent::Resize | WindowEvent::ThemeChanged => Message::Redraw,
            },
            self.menu => { a => Message::Action(a) },
            self.toolbar => { a => Message::Action(a) },
            self.up => { ButtonEvent::Click => Message::GoUp },
            self.home => { ButtonEvent::Click => Message::GoTo(dirs::home_dir()) },
            self.documents => { ButtonEvent::Click => Message::GoTo(dirs::document_dir()) },
            self.pictures => { ButtonEvent::Click => Message::GoTo(dirs::picture_dir()) },
            self.list => { ListBoxEvent::Select => Message::TreeSelected },
            self.canvas => {
                CanvasEvent::MouseDown(b) => Message::MouseDown(b),
                CanvasEvent::MouseUp(_) => Message::MouseUp,
                CanvasEvent::MouseMove(p) => Message::MouseMove(p),
                CanvasEvent::MouseWheel(w) => Message::Wheel(w),
                CanvasEvent::KeyChar(c) => {
                    Action::from_char(c).map_or(Message::Noop, Message::Action)
                },
            },
            self.status_path => {},
            self.status_position => {},
            self.status_dimensions => {},
            self.status_size => {},
            self.status_zoom => {},
        }
    }

    async fn update_children(&mut self) -> Result<bool> {
        update_children!(
            self.window,
            self.menu,
            self.toolbar,
            self.up,
            self.home,
            self.documents,
            self.pictures,
            self.list,
            self.canvas,
            self.status_path,
            self.status_position,
            self.status_dimensions,
            self.status_size,
            self.status_zoom
        )
    }

    async fn update(&mut self, message: Message, sender: &ComponentSender<Self>) -> Result<bool> {
        match message {
            Message::Noop => Ok(false),
            Message::Close => {
                sender.output(());
                Ok(false)
            }
            Message::Redraw => Ok(true),
            Message::Action(action) => self.run(action, sender).await,
            Message::Host(event) => match event {
                HostEvent::Layout => Ok(true),
                HostEvent::Char(c) => match Action::from_char(c) {
                    Some(action) => self.run(action, sender).await,
                    None => Ok(false),
                },
                HostEvent::Help => self.run(Action::About, sender).await,
                HostEvent::Escape if self.before_fullscreen.is_some() => {
                    self.run(Action::Fullscreen, sender).await
                }
                HostEvent::Escape => Ok(false),
                HostEvent::Wheel { dx, dy, zoom, at } => {
                    let scale = platform::scale(&self.canvas);
                    if zoom {
                        // Jeden dílek kolečka je 120 jednotek, tedy 15 stupňů.
                        let delta = dy / 8.0 * ZOOM_PER_DEGREE;
                        self.view.zoom_by(delta, Some((at.0 * scale, at.1 * scale)));
                        self.sync_controls()?;
                    } else {
                        self.view.pan(dx * scale, dy * scale);
                    }
                    Ok(true)
                }
            },
            Message::Wheel(w) => {
                if !platform::NATIVE_INPUT {
                    self.view.pan(w.x, w.y);
                }
                Ok(!platform::NATIVE_INPUT)
            }
            Message::Tree(event) => {
                let Some(at) = platform::tree_selected(&self.list)? else {
                    return Ok(false);
                };
                let change = match event {
                    TreeEvent::Toggle => self.tree.toggle(at),
                    TreeEvent::Expand => self.tree.expand(at),
                    TreeEvent::Collapse => {
                        let change = self.tree.collapse(at);
                        if change.is_none()
                            && let Some(parent) = self.tree.parent(at)
                        {
                            platform::tree_select(&mut self.list, parent)?;
                        }
                        change
                    }
                };
                if let Some(change) = change {
                    platform::tree_splice(&mut self.list, self.tree.rows(), change)?;
                }
                Ok(false)
            }
            Message::TreeSelected => {
                let row =
                    platform::tree_selected(&self.list)?.and_then(|i| self.tree.rows().get(i));
                match row {
                    Some(row) if !row.is_folder() && self.current.as_ref() != Some(&row.path) => {
                        let path = row.path.clone();
                        self.show_file(&path)?;
                        Ok(true)
                    }
                    _ => Ok(false),
                }
            }
            Message::GoUp => {
                if let Some(parent) = self.tree.root().and_then(Path::parent) {
                    let parent = parent.to_path_buf();
                    self.set_root(&parent)?;
                }
                Ok(false)
            }
            Message::GoTo(path) => {
                if let Some(path) = path {
                    self.set_root(&path)?;
                }
                Ok(false)
            }
            Message::MouseDown(button) => {
                if button == MouseButton::Left {
                    self.drag = Some(Drag {
                        last: self.mouse,
                        active: false,
                    });
                }
                Ok(false)
            }
            Message::MouseUp => {
                self.drag = None;
                Ok(false)
            }
            Message::MouseMove(p) => {
                self.mouse = p;
                let Some(drag) = &mut self.drag else {
                    return Ok(false);
                };
                let moved = p - drag.last;
                if !drag.active && moved.length() < DRAG_THRESHOLD {
                    return Ok(false);
                }
                drag.active = true;
                drag.last = p;
                let scale = platform::scale(&self.canvas);
                self.view.pan(moved.x * scale, moved.y * scale);
                Ok(true)
            }
            Message::Loaded(path, result) => {
                if self.current.as_ref() != Some(&path) {
                    return Ok(false);
                }
                self.frame = None;
                match *result {
                    Ok(loaded) => {
                        let (w, h) = loaded.picture.size();
                        self.view.set_image(w, h);
                        self.file_size = loaded.file_size;
                        self.picture = Some(loaded.picture);
                        self.error = None;
                    }
                    Err(e) => {
                        self.view.set_image(0, 0);
                        self.picture = None;
                        self.error = Some(format!("Obrázek nejde načíst: {e}"));
                    }
                }
                self.sync_controls()?;
                Ok(true)
            }
        }
    }

    fn render(&mut self, _sender: &ComponentSender<Self>) -> Result<()> {
        let size = platform::host_size(&self.window)?;
        if size.width < 1.0 || size.height < 1.0 {
            return Ok(());
        }
        self.arrange(size)?;
        self.draw()?;
        self.fill_status()
    }
}

impl MainWindow {
    async fn run(&mut self, action: Action, sender: &ComponentSender<Self>) -> Result<bool> {
        if action.needs_image() && self.picture.is_none() {
            return Ok(false);
        }
        match action {
            Action::OpenFile => {
                let dialog = FileBox::new()
                    .title("Otevřít obrázek")
                    .add_filter(("Obrázky", formats::dialog_pattern()))
                    .add_filter(("Všechny soubory", "*.*"));
                if let Some(path) = dialog.open(&self.window)?.await? {
                    self.open(Path::new(&path))?;
                }
            }
            Action::OpenFolder => {
                let dialog = FileBox::new().title("Otevřít složku");
                if let Some(path) = dialog.open_folder(&self.window)?.await? {
                    self.open(Path::new(&path))?;
                }
            }
            Action::Quit => sender.output(()),
            Action::Fullscreen => self.toggle_fullscreen()?,
            Action::RotateLeft => self.edit(true, Picture::rotate_left),
            Action::RotateRight => self.edit(true, Picture::rotate_right),
            Action::FlipHorizontally => self.edit(false, Picture::flip_horizontally),
            Action::FlipVertically => self.edit(false, Picture::flip_vertically),
            Action::ZoomIn => self.view.zoom_by(ZOOM_STEP, None),
            Action::ZoomOut => self.view.zoom_by(-ZOOM_STEP, None),
            Action::ZoomReset => self.view.reset_zoom(),
            Action::FitToWindow => {
                let fit = !self.view.is_fit();
                self.view.set_fit(fit);
            }
            Action::Previous => self.step(-1)?,
            Action::Next => self.step(1)?,
            Action::ScrollUp => self.view.pan(0.0, SCROLL_STEP),
            Action::ScrollDown => self.view.pan(0.0, -SCROLL_STEP),
            Action::ScrollLeft => self.view.pan(SCROLL_STEP, 0.0),
            Action::ScrollRight => self.view.pan(-SCROLL_STEP, 0.0),
            Action::ToggleStatusBar => self.panels.status_bar = !self.panels.status_bar,
            Action::ToggleNavigation => self.panels.navigation = !self.panels.navigation,
            Action::ToggleToolBar => {
                self.panels.tool_bar = !self.panels.tool_bar;
                self.toolbar.set_visible(self.panels.tool_bar)?;
            }
            // Umí jen varianta nad SolidCraftem.
            Action::Settings
            | Action::ClearHistory
            | Action::ToggleInformation
            | Action::AboutComponents
            | Action::SupportedFormats
            | Action::ReleaseNotes => {}
            Action::About => {
                MessageBox::new()
                    .title("O aplikaci")
                    .instruction("VookiImageViewer")
                    .message(concat!(
                        "Prototyp přepisu do Rustu, verze ",
                        env!("CARGO_PKG_VERSION"),
                        "\nLicence GPL-3.0-or-later"
                    ))
                    .style(MessageBoxStyle::Info)
                    .buttons(MessageBoxButton::Ok)
                    .show(&self.window)?
                    .await?;
            }
        }
        self.sync_controls()?;
        Ok(true)
    }

    fn edit(&mut self, rotates: bool, change: impl FnOnce(&mut Picture)) {
        if let Some(picture) = &mut self.picture {
            change(picture);
            self.frame = None;
            if rotates {
                self.view.image_rotated();
            }
        }
    }

    fn toggle_fullscreen(&mut self) -> Result<()> {
        if !platform::HAS_FULLSCREEN {
            return Ok(());
        }
        let on = self.before_fullscreen.is_none();
        self.panels = match self.before_fullscreen.take() {
            Some(panels) => panels,
            None => {
                self.before_fullscreen = Some(self.panels);
                Panels {
                    tool_bar: false,
                    navigation: false,
                    status_bar: false,
                }
            }
        };
        self.menu.set_visible(!on)?;
        self.toolbar.set_visible(self.panels.tool_bar)?;
        platform::set_fullscreen(&self.window, on)?;
        platform::focus(&self.canvas)
    }

    /// Otevře soubor, nebo první obrázek složky, a přesune tam strom.
    fn open(&mut self, path: &Path) -> Result<()> {
        if path.is_dir() {
            self.set_root(path)?;
            let first = Catalog::from_dir(path).unwrap_or_default();
            if let Some(first) = first.current() {
                let first = first.to_path_buf();
                self.show_file(&first)?;
            }
            return Ok(());
        }
        let inside = self.tree.root().is_some_and(|root| path.starts_with(root));
        if !inside && let Some(parent) = path.parent() {
            self.set_root(parent)?;
        }
        self.show_file(path)
    }

    /// Zobrazí soubor a srovná podle něj seznam obrázků ve složce.
    fn show_file(&mut self, path: &Path) -> Result<()> {
        self.catalog = Catalog::from_file(path).unwrap_or_default();
        self.request(path)
    }

    fn step(&mut self, step: isize) -> Result<()> {
        match self.catalog.advance(step).map(Path::to_path_buf) {
            Some(path) => self.request(&path),
            None => Ok(()),
        }
    }

    /// Pošle soubor k dekódování a vybere ho ve stromu.
    fn request(&mut self, path: &Path) -> Result<()> {
        self.current = Some(path.to_path_buf());
        self.worker.load(path.to_path_buf());
        let (changes, row) = self.tree.reveal(path);
        if changes.len() > 1 {
            // Víc změn najednou se počítá proti mezistavům, jednodušší je seznam vyměnit.
            platform::tree_reset(&mut self.list, self.tree.rows())?;
        } else if let Some(change) = changes.first() {
            platform::tree_splice(&mut self.list, self.tree.rows(), *change)?;
        }
        if let Some(row) = row {
            platform::tree_select(&mut self.list, row)?;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        self.window.set_text(format!("{name} – VookiImageViewer"))
    }

    fn set_root(&mut self, root: &Path) -> Result<()> {
        self.tree = FolderTree::new(root);
        platform::tree_reset(&mut self.list, self.tree.rows())
    }

    /// Promítne stav do zaškrtnutí a dostupnosti příkazů.
    fn sync_controls(&mut self) -> Result<()> {
        let (fit, has_image) = (self.view.is_fit(), self.picture.is_some());
        self.toolbar.set_fit(fit)?;
        self.toolbar.set_has_image(has_image)?;
        self.menu.set_has_image(has_image)?;
        for (action, checked) in [
            (Action::FitToWindow, fit),
            (Action::ToggleToolBar, self.panels.tool_bar),
            (Action::ToggleNavigation, self.panels.navigation),
            (Action::ToggleStatusBar, self.panels.status_bar),
        ] {
            self.menu.set_checked(action, checked)?;
        }
        Ok(())
    }

    fn arrange(&mut self, size: Size) -> Result<()> {
        let scale = platform::scale(&self.canvas);
        // Okraje plátna musí ležet na celých pixelech, jinak by se obraz rozmazal.
        let snap = |v: f64| (v * scale).floor() / scale;
        let Panels {
            navigation,
            status_bar,
            ..
        } = self.panels;
        let side = if navigation {
            snap(NAVIGATION_WIDTH.min(size.width * 0.5))
        } else {
            0.0
        };
        let bottom = if status_bar { STATUS_HEIGHT } else { 0.0 };
        let height = snap((size.height - bottom).max(0.0));

        self.canvas
            .set_rect(rect(side, 0.0, snap((size.width - side).max(0.0)), height))?;

        let buttons = [
            &mut self.up,
            &mut self.home,
            &mut self.documents,
            &mut self.pictures,
        ];
        let mut x = 4.0;
        for (button, share) in buttons.into_iter().zip([0.24, 0.2, 0.31, 0.25]) {
            button.set_visible(navigation)?;
            if navigation {
                let width = (side - 8.0) * share;
                button.set_rect(rect(x + 1.0, 4.0, width - 2.0, NAVIGATION_BUTTONS - 8.0))?;
                x += width;
            }
        }
        self.list.set_visible(navigation)?;
        if navigation {
            let height = (height - NAVIGATION_BUTTONS).max(0.0);
            self.list
                .set_rect(rect(0.0, NAVIGATION_BUTTONS, side, height))?;
        }

        let mut right = size.width - 12.0;
        for (label, width) in [
            (&mut self.status_zoom, 60.0),
            (&mut self.status_size, 80.0),
            (&mut self.status_dimensions, 120.0),
            (&mut self.status_position, 80.0),
        ] {
            label.set_visible(status_bar)?;
            right -= width;
            if status_bar {
                label.set_rect(rect(right, height + 4.0, width, STATUS_HEIGHT - 8.0))?;
            }
        }
        self.status_path.set_visible(status_bar)?;
        if status_bar {
            let width = (right - 24.0).max(0.0);
            self.status_path
                .set_rect(rect(12.0, height + 4.0, width, STATUS_HEIGHT - 8.0))?;
        }
        Ok(())
    }

    fn draw(&mut self) -> Result<()> {
        let size = self.canvas.size()?;
        let scale = platform::scale(&self.canvas);
        self.view
            .set_viewport((size.width * scale).round(), (size.height * scale).round());

        let mut context = self.canvas.context()?;
        let black = SolidColorBrush::new(Color::new(0, 0, 0, 255));
        context.fill_rect(&black, Rect::new(Point::zero(), size))?;

        if let Some(message) = &self.error {
            let brush = SolidColorBrush::new(Color::new(200, 200, 200, 255));
            let font = Font::builder().family("Segoe UI").size(15.0).build();
            let anchor = RelativePoint::zero();
            context.draw_str(&brush, font, anchor, Point::new(24.0, 24.0), message)?;
        }
        let (Some(picture), Some(placement)) = (&self.picture, self.view.placement()) else {
            return context.close();
        };
        if self.frame.as_ref().is_none_or(|f| f.placement != placement) {
            let pixels = DynamicImage::ImageRgba8(picture.render(&placement));
            self.frame = Some(Frame {
                placement,
                image: context.create_image(pixels)?,
            });
        }
        if let Some(frame) = &self.frame {
            let (x, y, w, h) = placement.dest;
            let [x, y, w, h] = [x, y, w, h].map(|v| f64::from(v) / scale);
            context.draw_image(&frame.image, rect(x, y, w, h), None)?;
        }
        context.close()
    }

    fn fill_status(&mut self) -> Result<()> {
        let path = self.current.as_ref();
        let path = path.map(|p| p.display().to_string()).unwrap_or_default();
        set_label(&mut self.status_path, path)?;
        let position = match self.catalog.len() {
            0 => String::new(),
            n => format!("{} / {n}", self.catalog.position()),
        };
        set_label(&mut self.status_position, position)?;
        let (dimensions, size, zoom) = match &self.picture {
            Some(picture) => {
                let (w, h) = picture.size();
                (
                    format!("{w} × {h} px"),
                    format_size(self.file_size, ","),
                    format!("{:.0} %", self.view.zoom() * 100.0),
                )
            }
            None => Default::default(),
        };
        set_label(&mut self.status_dimensions, dimensions)?;
        set_label(&mut self.status_size, size)?;
        set_label(&mut self.status_zoom, zoom)
    }
}

fn set_label(label: &mut Label, text: String) -> Result<()> {
    if label.text()? != text {
        label.set_text(text)?;
    }
    Ok(())
}

fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
}

fn absolute(path: PathBuf) -> PathBuf {
    std::path::absolute(&path).unwrap_or(path)
}
