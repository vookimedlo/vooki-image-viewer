//! Změří načtení a vykreslení obrázku: `cargo run --release -p vooki-core --example timing -- <soubor>`

use std::{path::Path, time::Instant};

use vooki_core::{loader, view::View};

fn main() {
    let file = std::env::args().nth(1).expect("chybí cesta k obrázku");
    for _ in 0..3 {
        let start = Instant::now();
        let picture = loader::load(Path::new(&file)).unwrap().picture;
        let loaded = start.elapsed();
        let mut view = View::default();
        view.set_viewport(1800.0, 1400.0);
        let (w, h) = picture.size();
        view.set_image(w, h);
        view.set_fit(true);
        let start = Instant::now();
        let image = picture.render(&view.placement().unwrap());
        println!(
            "{w} × {h}: načtení {loaded:.0?}, vykreslení {}×{} {:.0?}",
            image.width(),
            image.height(),
            start.elapsed()
        );
    }
}
