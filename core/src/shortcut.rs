//! Klávesové zkratky, které si může uživatel změnit.

use std::{collections::BTreeMap, fmt, str::FromStr};

use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::action::Action;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Key {
    /// Napsaný znak, takže nezáleží na rozložení klávesnice. Písmena jsou velká.
    Char(char),
    /// F1 až F24.
    Function(u8),
    /// Jméno z [`NAMED`].
    Named(&'static str),
}

pub const NAMED: &[&str] = &[
    "Space",
    "Enter",
    "Tab",
    "Backspace",
    "Delete",
    "Insert",
    "Home",
    "End",
    "PageUp",
    "PageDown",
    "Up",
    "Down",
    "Left",
    "Right",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Shortcut {
    pub ctrl: bool,
    pub alt: bool,
    /// U holého znaku se neuvádí, je už v něm (`*` bývá Shift+8).
    pub shift: bool,
    /// Command na macOS.
    pub meta: bool,
    pub key: Key,
}

impl From<Key> for Shortcut {
    fn from(key: Key) -> Self {
        Self {
            ctrl: false,
            alt: false,
            shift: false,
            meta: false,
            key,
        }
    }
}

impl Shortcut {
    /// Zkratka z napsaného znaku.
    pub fn typed(c: char) -> Self {
        let mut upper = c.to_uppercase();
        let c = match (upper.next(), upper.next()) {
            (Some(one), None) => one,
            _ => c,
        };
        Key::Char(c).into()
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (on, name) in [
            (self.ctrl, "Ctrl+"),
            (self.meta, "Meta+"),
            (self.alt, "Alt+"),
            (self.shift, "Shift+"),
        ] {
            if on {
                f.write_str(name)?;
            }
        }
        match self.key {
            Key::Char(c) => write!(f, "{c}"),
            Key::Function(n) => write!(f, "F{n}"),
            Key::Named(name) => f.write_str(name),
        }
    }
}

impl FromStr for Shortcut {
    type Err = ();

    fn from_str(text: &str) -> Result<Self, ()> {
        // Poslední plus je klávesa, ne oddělovač: `+` nebo `Ctrl++`.
        let split = match text.strip_suffix('+') {
            Some(rest) if rest.is_empty() || rest.ends_with('+') => rest.len(),
            _ => text.rfind('+').map_or(0, |at| at + 1),
        };
        let (modifiers, key) = text.split_at(split);
        let mut out = Self::from(parse_key(key).ok_or(())?);
        for modifier in modifiers.split_terminator('+') {
            match modifier {
                "Ctrl" => out.ctrl = true,
                "Alt" => out.alt = true,
                "Shift" => out.shift = true,
                "Meta" => out.meta = true,
                _ => return Err(()),
            }
        }
        Ok(out)
    }
}

fn parse_key(text: &str) -> Option<Key> {
    let mut chars = text.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        return Some(Shortcut::typed(c).key);
    }
    if let Some(name) = NAMED.iter().find(|name| **name == text) {
        return Some(Key::Named(name));
    }
    let number = text.strip_prefix('F')?.parse().ok()?;
    (1..=24).contains(&number).then_some(Key::Function(number))
}

/// Přiřazení zkratek všem příkazům.
#[derive(Debug, Clone, PartialEq)]
pub struct Shortcuts(BTreeMap<Action, Option<Shortcut>>);

impl Default for Shortcuts {
    fn default() -> Self {
        let pair = |a: &Action| (*a, a.default_shortcut().parse().ok());
        Self(Action::ALL.iter().map(pair).collect())
    }
}

impl Shortcuts {
    pub fn get(&self, action: Action) -> Option<Shortcut> {
        self.0.get(&action).copied().flatten()
    }

    pub fn find(&self, shortcut: Shortcut) -> Option<Action> {
        let mut pairs = self.0.iter();
        pairs.find(|(_, s)| **s == Some(shortcut)).map(|(a, _)| *a)
    }

    /// Přiřadí zkratku. Vrátí příkaz, kterému ji tím vzala.
    pub fn set(&mut self, action: Action, shortcut: Option<Shortcut>) -> Option<Action> {
        let previous = shortcut
            .and_then(|s| self.find(s))
            .filter(|owner| *owner != action);
        if let Some(owner) = previous {
            self.0.insert(owner, None);
        }
        self.0.insert(action, shortcut);
        previous
    }
}

/// Ukládají se jen odchylky od výchozích, prázdný text je zrušená zkratka.
impl Serialize for Shortcuts {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let default = Self::default();
        let changed = self.0.iter().filter(|(a, s)| default.get(**a) != **s);
        serializer.collect_map(
            changed.map(|(a, s)| (a.id(), s.map(|s| s.to_string()).unwrap_or_default())),
        )
    }
}

/// Neznámé příkazy a nečitelné zkratky se přeskočí, zbytek nastavení platí.
impl<'de> Deserialize<'de> for Shortcuts {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut out = Self::default();
        for (id, text) in BTreeMap::<String, String>::deserialize(deserializer)? {
            let shortcut = text.parse().ok();
            if let Some(action) = Action::from_id(&id)
                && (text.is_empty() || shortcut.is_some())
            {
                out.0.insert(action, shortcut);
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_form_survives_a_round_trip() {
        for text in [
            "Q",
            "+",
            "Ctrl++",
            "Alt+C",
            "Ctrl+Alt+Shift+F12",
            "Meta+,",
            "PageUp",
        ] {
            assert_eq!(text.parse::<Shortcut>().unwrap().to_string(), text);
        }
        assert_eq!("q".parse::<Shortcut>(), "Q".parse());
        for text in ["", "Ctrl+", "Neco+C", "F25", "Nesmysl"] {
            assert!(text.parse::<Shortcut>().is_err(), "{text}");
        }
    }

    #[test]
    fn defaults_are_valid_and_do_not_collide() {
        let shortcuts = Shortcuts::default();
        for action in Action::ALL {
            if action.default_shortcut().is_empty() {
                continue;
            }
            let shortcut = shortcuts.get(*action).expect("platná výchozí zkratka");
            assert_eq!(shortcuts.find(shortcut), Some(*action));
        }
    }

    #[test]
    fn taking_a_shortcut_frees_its_owner() {
        let mut shortcuts = Shortcuts::default();
        let q = Shortcut::typed('q');
        assert_eq!(shortcuts.set(Action::Next, Some(q)), Some(Action::Quit));
        assert_eq!(shortcuts.find(q), Some(Action::Next));
        assert_eq!(shortcuts.get(Action::Quit), None);

        let json = serde_json::to_string(&shortcuts).unwrap();
        assert_eq!(json, r#"{"quit":"","next":"Q"}"#);
        assert_eq!(serde_json::from_str::<Shortcuts>(&json).unwrap(), shortcuts);
    }

    #[test]
    fn unknown_entries_are_skipped() {
        let json = r#"{"neznamy":"X","quit":"Nesmysl","next":"N"}"#;
        let shortcuts: Shortcuts = serde_json::from_str(json).unwrap();
        assert_eq!(shortcuts.get(Action::Quit), Some(Shortcut::typed('Q')));
        assert_eq!(shortcuts.get(Action::Next), Some(Shortcut::typed('N')));
    }
}
