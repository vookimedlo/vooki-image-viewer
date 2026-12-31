//! Co winio samo neumí a řeší se zvlášť pro každý systém.
//!
//! Každý backend nabízí stejné funkce. `portable` používá jen API winia, takže
//! funguje všude, ale bez ikon, tooltipů, celé obrazovky a ovládání stromu
//! klávesami.

#[cfg(all(windows, feature = "winui"))]
mod icons;
#[cfg(all(windows, feature = "winui"))]
mod winui;
#[cfg(all(windows, feature = "winui"))]
pub use winui::*;

#[cfg(not(all(windows, feature = "winui")))]
mod portable;
#[cfg(not(all(windows, feature = "winui")))]
pub use portable::*;

/// Události okna, které winio nehlásí nebo jim chybí modifikátory.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum HostEvent {
    /// Změnila se plocha pro obsah nebo měřítko displeje.
    Layout,
    /// Klávesa napsala znak, ať je fokus kdekoli v okně.
    Char(char),
    Help,
    Escape,
    /// Kolečko nebo gesto na touchpadu. Hodnoty jsou v dílcích po 120.
    Wheel {
        dx: f64,
        dy: f64,
        zoom: bool,
        at: (f64, f64),
    },
}

/// Ovládání stromu, vztahuje se k vybranému řádku.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub enum TreeEvent {
    Toggle,
    Expand,
    Collapse,
}
