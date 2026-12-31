//! Ikony příkazů z písma Segoe Fluent Icons.

use vooki_core::action::Action;

#[derive(Debug, Clone, Copy)]
pub struct Icon {
    pub glyph: char,
    pub transform: IconTransform,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconTransform {
    None,
    Mirror,
    Quarter,
}

pub fn icon(action: Action) -> Option<Icon> {
    use IconTransform::*;
    let (glyph, transform) = match action {
        Action::OpenFile => ('\u{E8E5}', None),
        Action::OpenFolder => ('\u{E838}', None),
        Action::Fullscreen => ('\u{E740}', None),
        Action::RotateLeft => ('\u{E7AD}', Mirror),
        Action::RotateRight => ('\u{E7AD}', None),
        Action::FlipHorizontally => ('\u{E8AB}', Quarter),
        Action::FlipVertically => ('\u{E8AB}', None),
        Action::ZoomIn => ('\u{E8A3}', None),
        Action::ZoomOut => ('\u{E71F}', None),
        Action::ZoomReset => ('\u{E71E}', None),
        Action::FitToWindow => ('\u{E9A6}', None),
        Action::Previous => ('\u{E76B}', None),
        Action::Next => ('\u{E76C}', None),
        _ => return Option::None,
    };
    Some(Icon { glyph, transform })
}
