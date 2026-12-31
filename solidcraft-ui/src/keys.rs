//! Převod kláves z egui na zkratky.

use egui::{Event, Key as Egui, Modifiers};
use vooki_core::shortcut::{Key, NAMED, Shortcut};

/// Jeden stisk. Stejná klávesa může znamenat zkratku s modifikátorem i napsaný
/// znak, třeba AltGr+F je na české klávesnici `[`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Press {
    chord: Option<Shortcut>,
    typed: Option<Shortcut>,
    alt_gr: bool,
}

impl Press {
    /// Významy v pořadí, ve kterém se zkoušejí.
    pub fn meanings(self) -> impl Iterator<Item = Shortcut> {
        self.chord.into_iter().chain(self.typed)
    }

    /// Co si při nahrávání zapamatovat.
    pub fn recorded(self) -> Option<Shortcut> {
        if self.alt_gr && self.typed.is_some() {
            return self.typed;
        }
        self.chord.or(self.typed)
    }
}

pub fn presses(events: &[Event]) -> Vec<Press> {
    let mut out: Vec<Press> = Vec::new();
    // Znak přichází hned po klávese, která ho napsala.
    let mut pending = false;
    for event in events {
        let mut key = None;
        match event {
            Event::Key {
                key: k,
                pressed: true,
                modifiers,
                ..
            } => key = Some((*k, *modifiers)),
            // Tyhle tři zkratky egui předává jako příkazy pro schránku.
            Event::Copy => key = Some((Egui::C, Modifiers::COMMAND)),
            Event::Cut => key = Some((Egui::X, Modifiers::COMMAND)),
            Event::Paste(_) => key = Some((Egui::V, Modifiers::COMMAND)),
            Event::Text(text) => {
                let mut chars = text.chars();
                if let (Some(c), None) = (chars.next(), chars.next())
                    && !c.is_whitespace()
                    && !c.is_control()
                {
                    let typed = Shortcut::typed(c);
                    match out.last_mut().filter(|_| pending) {
                        // Stejné písmeno jako na klávese znak nepřidává.
                        Some(last) if last.chord.is_some_and(|c| c.key == typed.key) => {}
                        Some(last) => last.typed = Some(typed),
                        None => out.push(Press {
                            chord: None,
                            typed: Some(typed),
                            alt_gr: false,
                        }),
                    }
                }
            }
            _ => {}
        }
        pending = false;
        if let Some((key, modifiers)) = key {
            let chord = chord(key, modifiers);
            if chord.is_some() {
                out.push(Press {
                    chord,
                    typed: None,
                    alt_gr: modifiers.ctrl && modifiers.alt,
                });
                pending = true;
            }
        }
    }
    out
}

/// Holý znak se bere z napsaného textu, tady vyjde naprázdno.
fn chord(key: Egui, modifiers: Modifiers) -> Option<Shortcut> {
    let mac = cfg!(target_os = "macos");
    let meta = modifiers.mac_cmd || (mac && modifiers.command);
    let ctrl = modifiers.ctrl || (!mac && modifiers.command);
    let name = key.name();
    let key = if let Some(name) = NAMED.iter().find(|n| **n == name) {
        Key::Named(name)
    } else if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse().ok()) {
        Key::Function(n)
    } else if ctrl || modifiers.alt || meta {
        let symbol = if key == Egui::Minus {
            "-"
        } else {
            key.symbol_or_name()
        };
        let mut chars = symbol.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Shortcut::typed(c).key,
            _ => return None,
        }
    } else {
        return None;
    };
    Some(Shortcut {
        ctrl,
        alt: modifiers.alt,
        shift: modifiers.shift,
        meta,
        key,
    })
}

/// Zkratka tak, jak ji zná uživatel dané platformy.
pub fn label(shortcut: Shortcut) -> String {
    let text = shortcut.to_string();
    if cfg!(target_os = "macos") {
        text.replace("Meta+", "Cmd+").replace("Alt+", "Option+")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(key: Egui, modifiers: Modifiers) -> Event {
        Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers,
        }
    }

    fn text(text: &str) -> Event {
        Event::Text(text.into())
    }

    fn meanings(events: &[Event]) -> Vec<String> {
        let presses = presses(events);
        let all = presses.iter().flat_map(|p| p.meanings());
        all.map(|s| s.to_string()).collect()
    }

    #[test]
    fn plain_keys_are_the_typed_character() {
        assert_eq!(meanings(&[key(Egui::Q, Modifiers::NONE), text("q")]), ["Q"]);
        // Shift+8 na anglické klávesnici.
        assert_eq!(
            meanings(&[key(Egui::Num8, Modifiers::SHIFT), text("*")]),
            ["*"]
        );
        assert_eq!(
            meanings(&[key(Egui::Space, Modifiers::NONE), text(" ")]),
            ["Space"]
        );
        assert_eq!(meanings(&[key(Egui::F12, Modifiers::SHIFT)]), ["Shift+F12"]);
    }

    #[test]
    fn modifiers_make_a_chord() {
        let alt_c = [key(Egui::C, Modifiers::ALT), text("c")];
        assert_eq!(meanings(&alt_c), ["Alt+C"]);
        assert_eq!(meanings(&[key(Egui::Minus, Modifiers::ALT)]), ["Alt+-"]);
        let copy = if cfg!(target_os = "macos") {
            "Meta+C"
        } else {
            "Ctrl+C"
        };
        assert_eq!(meanings(&[Event::Copy]), [copy]);
    }

    #[test]
    fn alt_gr_character_wins_when_recording() {
        let both = Modifiers::CTRL | Modifiers::ALT;
        let events = [key(Egui::F, both), text("[")];
        assert_eq!(meanings(&events), ["Ctrl+Alt+F", "["]);
        let recorded = presses(&events)[0].recorded().unwrap();
        assert_eq!(recorded.to_string(), "[");
    }

    #[test]
    fn releases_and_modifiers_alone_do_nothing() {
        let mut release = key(Egui::F1, Modifiers::NONE);
        if let Event::Key { pressed, .. } = &mut release {
            *pressed = false;
        }
        assert!(presses(&[release]).is_empty());
    }
}
