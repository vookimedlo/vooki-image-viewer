//! Plocha s obrázkem: kreslení, tažení a kolečko.

use egui::{
    Color32, ColorImage, CursorIcon, Event, FontId, MouseWheelUnit, PointerButton, Rect, Sense,
    Stroke, StrokeKind, TextureHandle, TextureOptions, Ui, WidgetInfo, pos2, vec2,
};
use vooki_core::view::Placement;

use crate::app::App;

/// Jeden dílek kolečka je 120 jednotek, tedy 15 stupňů.
const NOTCH: f64 = 120.0;
/// Kolik zoomu přidá jeden stupeň kolečka, stejně jako v C++ verzi.
const ZOOM_PER_DEGREE: f64 = 1.0 / 325.0;

/// Hotový výřez, platí do změny umístění nebo pixelů.
pub struct Frame {
    placement: Placement,
    texture: TextureHandle,
    /// Pixely obrázku se změnily.
    pub stale: bool,
}

/// Tloušťka okraje kolem obrázku, stejná jako v C++ verzi.
const BORDER: f32 = 3.0;

impl App {
    /// `covered` je místo, kde nad obrázkem leží panel nástrojů.
    pub fn canvas(&mut self, ui: &mut Ui, area: Rect, covered: Rect) {
        let ppp = f64::from(ui.pixels_per_point());
        let response = ui.interact(area, ui.scope_id().with("canvas"), Sense::click_and_drag());
        let [r, g, b] = self.settings.preferences.background_color;
        let background = Color32::from_rgb(r, g, b);
        ui.painter().rect_filled(area, 0.0, background);

        self.view.set_viewport(
            (f64::from(area.width()) * ppp).round(),
            (f64::from(area.height()) * ppp).round(),
        );
        if response.dragged_by(PointerButton::Primary) {
            let moved = response.drag_delta();
            self.view
                .pan(f64::from(moved.x) * ppp, f64::from(moved.y) * ppp);
            ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
        }
        let pointer = ui.ctx().pointer_latest_pos();
        if let Some(at) = pointer.filter(|at| response.contains_pointer() && !covered.contains(*at))
        {
            let at = at - area.min;
            let at = (f64::from(at.x) * ppp, f64::from(at.y) * ppp);
            self.wheel(ui, at, ppp);
        }

        if let Some(message) = &self.error {
            let font = FontId::proportional(15.0);
            let ink = Color32::from_gray(if background.intensity() > 0.5 {
                40
            } else {
                200
            });
            let galley =
                ui.painter()
                    .layout(message.clone(), font, ink, (area.width() - 48.0).max(0.0));
            let rect = Rect::from_min_size(area.min + vec2(24.0, 24.0), galley.size());
            ui.painter().galley(rect.min, galley, ink);
            ui.interact(rect, ui.scope_id().with("error"), Sense::hover())
                .widget_info(|| WidgetInfo::labeled(egui::Role::Label, true, message));
        }
        self.draw(ui, area, ppp as f32);
    }

    fn wheel(&mut self, ui: &Ui, at: (f64, f64), ppp: f64) {
        let events = ui.input(|i| i.events.clone());
        for event in events {
            match event {
                Event::MouseWheel {
                    unit,
                    delta,
                    modifiers,
                    ..
                } => {
                    // Windows i Linux hlásí jeden dílek jako jeden řádek.
                    let points = match unit {
                        MouseWheelUnit::Point => 1.0,
                        MouseWheelUnit::Line => NOTCH,
                        MouseWheelUnit::Page => 5.0 * NOTCH,
                    };
                    let (dx, dy) = (f64::from(delta.x) * points, f64::from(delta.y) * points);
                    if modifiers.command || modifiers.ctrl {
                        self.view.zoom_by(dy / 8.0 * ZOOM_PER_DEGREE, Some(at));
                    } else {
                        self.view.pan(dx * ppp, dy * ppp);
                    }
                }
                Event::Zoom(factor) => {
                    let delta = self.view.zoom() * (f64::from(factor) - 1.0);
                    self.view.zoom_by(delta, Some(at));
                }
                _ => {}
            }
        }
    }

    fn draw(&mut self, ui: &Ui, area: Rect, ppp: f32) {
        let (Some(picture), Some(placement)) = (&self.picture, self.view.placement()) else {
            return;
        };
        if self
            .frame
            .as_ref()
            .is_none_or(|f| f.stale || f.placement != placement)
        {
            let pixels = picture.render(&placement);
            let size = [pixels.width() as usize, pixels.height() as usize];
            let image = ColorImage::from_rgba_unmultiplied(size, pixels.as_raw());
            match &mut self.frame {
                Some(frame) => {
                    frame.texture.set(image, TextureOptions::NEAREST);
                    frame.placement = placement;
                    frame.stale = false;
                }
                None => {
                    let texture = ui
                        .ctx()
                        .load_texture("picture", image, TextureOptions::NEAREST);
                    self.frame = Some(Frame {
                        placement,
                        texture,
                        stale: false,
                    });
                }
            }
        }
        if let Some(frame) = &self.frame {
            let (x, y, w, h) = frame.placement.dest;
            let at = Rect::from_min_size(
                area.min + vec2(x as f32, y as f32) / ppp,
                vec2(w as f32, h as f32) / ppp,
            );
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            let painter = ui.painter().with_clip_rect(area);
            painter.image(frame.texture.id(), at, uv, Color32::WHITE);
            if self.settings.preferences.border {
                // Okraj patří celému obrázku, takže u výřezu může ležet mimo plátno.
                let (sx, sy, sw, _) = placement.source;
                let scale = at.width() / sw as f32;
                let (w, h) = picture.size();
                let whole = Rect::from_min_size(
                    at.min - vec2(sx as f32, sy as f32) * scale,
                    vec2(w as f32, h as f32) * scale,
                );
                let [r, g, b] = self.settings.preferences.border_color;
                let stroke = Stroke::new(BORDER, Color32::from_rgb(r, g, b));
                painter.rect_stroke(whole, 0.0, stroke, StrokeKind::Inside);
            }
        }
    }
}
