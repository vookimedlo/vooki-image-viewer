//! Zoom, posun a přizpůsobení oknu. Vše ve fyzických pixelech displeje, takže
//! 100 % znamená jeden pixel obrázku na jeden pixel obrazovky.

pub const ZOOM_MIN: f64 = 0.1;
pub const ZOOM_MAX: f64 = 2.0;
pub const ZOOM_STEP: f64 = 0.1;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    /// Kam kreslit ve výřezu: x, y, šířka, výška.
    pub dest: (u32, u32, u32, u32),
    /// Jakou část obrázku použít: x, y, šířka, výška.
    pub source: (f64, f64, f64, f64),
}

#[derive(Debug, Clone)]
pub struct View {
    image: (u32, u32),
    viewport: (f64, f64),
    zoom: f64,
    fit: bool,
    /// Bod obrázku uprostřed výřezu.
    center: (f64, f64),
}

impl Default for View {
    fn default() -> Self {
        Self {
            image: (0, 0),
            viewport: (0.0, 0.0),
            zoom: 1.0,
            fit: false,
            center: (0.0, 0.0),
        }
    }
}

impl View {
    pub fn zoom(&self) -> f64 {
        self.zoom
    }

    pub fn is_fit(&self) -> bool {
        self.fit
    }

    pub fn has_image(&self) -> bool {
        self.image.0 > 0 && self.image.1 > 0
    }

    /// Nový obrázek začíná na 100 %, pokud není zapnuté přizpůsobení oknu.
    pub fn set_image(&mut self, width: u32, height: u32) {
        self.image = (width, height);
        self.zoom = 1.0;
        self.recenter();
    }

    /// Rozměry se prohodily otočením, zoom zůstává.
    pub fn image_rotated(&mut self) {
        self.image = (self.image.1, self.image.0);
        self.recenter();
    }

    pub fn set_viewport(&mut self, width: f64, height: f64) {
        self.viewport = (width.max(0.0), height.max(0.0));
        self.settle();
    }

    pub fn set_fit(&mut self, fit: bool) {
        self.fit = fit;
        self.settle();
    }

    pub fn reset_zoom(&mut self) {
        self.fit = false;
        self.zoom = 1.0;
        self.settle();
    }

    /// Změní zoom o `delta` a podrží bod `anchor` (ve výřezu) na místě.
    pub fn zoom_by(&mut self, delta: f64, anchor: Option<(f64, f64)>) {
        self.fit = false;
        let new = (self.zoom + delta).clamp(ZOOM_MIN, ZOOM_MAX);
        if let Some((x, y)) = anchor {
            let (dx, dy) = (x - self.viewport.0 / 2.0, y - self.viewport.1 / 2.0);
            self.center.0 += dx / self.zoom - dx / new;
            self.center.1 += dy / self.zoom - dy / new;
        }
        self.zoom = new;
        self.settle();
    }

    /// Posune obrázek o zadaný počet pixelů obrazovky.
    pub fn pan(&mut self, dx: f64, dy: f64) {
        self.center.0 -= dx / self.zoom;
        self.center.1 -= dy / self.zoom;
        self.settle();
    }

    pub fn placement(&self) -> Option<Placement> {
        if !self.has_image() || self.viewport.0 < 1.0 || self.viewport.1 < 1.0 {
            return None;
        }
        let x = axis(self.image.0, self.viewport.0, self.zoom, self.center.0)?;
        let y = axis(self.image.1, self.viewport.1, self.zoom, self.center.1)?;
        Some(Placement {
            dest: (x.0, y.0, x.1, y.1),
            source: (x.2, y.2, x.3, y.3),
        })
    }

    fn recenter(&mut self) {
        self.center = (self.image.0 as f64 / 2.0, self.image.1 as f64 / 2.0);
        self.settle();
    }

    /// Dopočítá zoom při přizpůsobení a nepustí obrázek mimo výřez.
    fn settle(&mut self) {
        if !self.has_image() {
            return;
        }
        let (w, h) = (self.image.0 as f64, self.image.1 as f64);
        if self.fit && self.viewport.0 >= 1.0 && self.viewport.1 >= 1.0 {
            self.zoom = (self.viewport.0 / w).min(self.viewport.1 / h);
        }
        self.center.0 = clamp_center(self.center.0, w, self.viewport.0 / self.zoom);
        self.center.1 = clamp_center(self.center.1, h, self.viewport.1 / self.zoom);
    }
}

fn clamp_center(center: f64, image: f64, visible: f64) -> f64 {
    if visible >= image {
        image / 2.0
    } else {
        center.clamp(visible / 2.0, image - visible / 2.0)
    }
}

/// Vrací (cíl, cílová délka, zdroj, zdrojová délka) pro jednu osu.
fn axis(image: u32, viewport: f64, zoom: f64, center: f64) -> Option<(u32, u32, f64, f64)> {
    let viewport = viewport.floor();
    let scaled = (image as f64 * zoom).round().max(1.0);
    let left = (viewport / 2.0 - center * zoom).round();
    let (from, to) = (left.max(0.0), (left + scaled).min(viewport));
    if to <= from {
        return None;
    }
    let ratio = image as f64 / scaled;
    let source = ((from - left) * ratio).clamp(0.0, image as f64);
    let length = ((to - from) * ratio).min(image as f64 - source);
    Some((from as u32, (to - from) as u32, source, length))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn view(image: (u32, u32), viewport: (f64, f64)) -> View {
        let mut v = View::default();
        v.set_viewport(viewport.0, viewport.1);
        v.set_image(image.0, image.1);
        v
    }

    #[test]
    fn small_image_is_centered_one_to_one() {
        let p = view((100, 50), (300.0, 200.0)).placement().unwrap();
        assert_eq!(p.dest, (100, 75, 100, 50));
        assert_eq!(p.source, (0.0, 0.0, 100.0, 50.0));
    }

    #[test]
    fn fit_scales_down_and_up() {
        let mut v = view((4000, 1000), (1000.0, 1000.0));
        v.set_fit(true);
        assert_eq!(v.zoom(), 0.25);
        assert_eq!(v.placement().unwrap().dest, (0, 375, 1000, 250));
        v.set_image(10, 10);
        assert_eq!(v.zoom(), 100.0);
    }

    #[test]
    fn rotation_refits() {
        let mut v = view((4000, 1000), (1000.0, 500.0));
        v.set_fit(true);
        v.image_rotated();
        assert_eq!(v.zoom(), 0.125);
    }

    #[test]
    fn zoom_keeps_range_and_turns_fit_off() {
        let mut v = view((100, 100), (50.0, 50.0));
        v.set_fit(true);
        v.zoom_by(5.0, None);
        assert_eq!(v.zoom(), ZOOM_MAX);
        assert!(!v.is_fit());
        v.zoom_by(-9.0, None);
        assert_eq!(v.zoom(), ZOOM_MIN);
    }

    #[test]
    fn pan_stops_at_edges() {
        let mut v = view((1000, 1000), (100.0, 100.0));
        v.pan(1e6, 1e6);
        assert_eq!(v.placement().unwrap().source, (0.0, 0.0, 100.0, 100.0));
        v.pan(-1e6, -30.0);
        assert_eq!(v.placement().unwrap().source, (900.0, 30.0, 100.0, 100.0));
    }

    #[test]
    fn zoom_holds_point_under_cursor() {
        let mut v = view((1000, 1000), (200.0, 200.0));
        let anchor = (150.0, 60.0);
        let at = |v: &View| {
            let p = v.placement().unwrap();
            (
                p.source.0 + anchor.0 / v.zoom(),
                p.source.1 + anchor.1 / v.zoom(),
            )
        };
        let before = at(&v);
        v.zoom_by(0.5, Some(anchor));
        let after = at(&v);
        assert!((before.0 - after.0).abs() < 1.0 && (before.1 - after.1).abs() < 1.0);
    }

    #[test]
    fn placement_never_leaves_image_or_viewport() {
        for zoom in [0.1, 0.33, 0.77, 1.0, 1.9] {
            for size in [(1, 1), (3, 7000), (1237, 911)] {
                let mut v = view(size, (333.7, 211.2));
                v.zoom_by(zoom - 1.0, None);
                v.pan(37.3, -211.9);
                let p = v.placement().unwrap();
                assert!(p.dest.0 + p.dest.2 <= 333 && p.dest.1 + p.dest.3 <= 211);
                assert!(p.source.0 + p.source.2 <= size.0 as f64 + 1e-9);
                assert!(p.source.1 + p.source.3 <= size.1 as f64 + 1e-9);
            }
        }
    }
}
