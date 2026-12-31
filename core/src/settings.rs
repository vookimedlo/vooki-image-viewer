//! Nastavení uložené mezi spuštěními.

use std::{
    fs, io,
    ops::BitAnd,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

use crate::shortcut::Shortcuts;

/// Hodnota jazyka i motivu, která se řídí systémem.
pub const SYSTEM: &str = "system";
const MAX_RECENT: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Panels {
    pub tool_bar: bool,
    pub navigation: bool,
    pub information: bool,
    pub status_bar: bool,
}

impl Panels {
    pub const ALL: Self = Self {
        tool_bar: true,
        navigation: true,
        information: true,
        status_bar: true,
    };
    pub const NONE: Self = Self {
        tool_bar: false,
        navigation: false,
        information: false,
        status_bar: false,
    };
}

impl BitAnd for Panels {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        Self {
            tool_bar: self.tool_bar && other.tool_bar,
            navigation: self.navigation && other.navigation,
            information: self.information && other.information,
            status_bar: self.status_bar && other.status_bar,
        }
    }
}

impl Default for Panels {
    fn default() -> Self {
        Self::ALL
    }
}

/// Co se nastavuje v okně předvoleb.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub language: String,
    pub theme: String,
    pub start_fullscreen: bool,
    /// Co je vidět po spuštění.
    pub window: Panels,
    /// Co může zůstat vidět na celé obrazovce.
    pub fullscreen: Panels,
    pub fit_to_window: bool,
    pub border: bool,
    pub border_color: [u8; 3],
    pub background_color: [u8; 3],
    pub remember_recent: bool,
    pub shortcuts: Shortcuts,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            language: SYSTEM.into(),
            theme: SYSTEM.into(),
            start_fullscreen: false,
            window: Panels::ALL,
            fullscreen: Panels::NONE,
            fit_to_window: false,
            border: false,
            border_color: [255; 3],
            background_color: [0; 3],
            remember_recent: true,
            shortcuts: Shortcuts::default(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub preferences: Preferences,
    /// Naposledy zobrazené soubory od nejnovějšího.
    pub recent: Vec<PathBuf>,
    pub navigation_width: f32,
    pub information_width: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            preferences: Preferences::default(),
            recent: Vec::new(),
            navigation_width: 280.0,
            information_width: 300.0,
        }
    }
}

impl Settings {
    /// Chybějící soubor dá výchozí nastavení. Poškozený také, ale odloží se
    /// stranou, aby ho příští uložení nepřepsalo.
    pub fn load(file: &Path) -> Self {
        let Ok(text) = fs::read_to_string(file) else {
            return Self::default();
        };
        serde_json::from_str(&text).unwrap_or_else(|_| {
            let _ = fs::rename(file, file.with_extension("invalid.json"));
            Self::default()
        })
    }

    /// Zapíše vedle a přejmenuje, takže pád uprostřed nastavení nepoškodí.
    pub fn save(&self, file: &Path) -> io::Result<()> {
        if let Some(dir) = file.parent() {
            fs::create_dir_all(dir)?;
        }
        let part = file.with_extension("part");
        fs::write(&part, serde_json::to_string_pretty(self)?)?;
        fs::rename(&part, file)
    }

    pub fn add_recent(&mut self, path: &Path) {
        // Do JSON jde jen cesta v Unicode.
        if !self.preferences.remember_recent || path.to_str().is_none() {
            return;
        }
        self.recent.retain(|p| p != path);
        self.recent.insert(0, path.to_path_buf());
        self.recent.truncate(MAX_RECENT);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_settings_come_back() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("a/b/settings.json");
        assert_eq!(Settings::load(&file), Settings::default());
        let mut settings = Settings::default();
        settings.preferences.border_color = [1, 2, 3];
        settings.preferences.fullscreen.status_bar = true;
        settings.add_recent(Path::new("žluťoučký.png"));
        settings.save(&file).unwrap();
        settings.save(&file).unwrap();
        assert_eq!(Settings::load(&file), settings);
    }

    #[test]
    fn missing_fields_are_default_and_damage_is_kept_aside() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("settings.json");
        fs::write(&file, r#"{"preferences": {"border": true, "neznámé": 1}}"#).unwrap();
        let loaded = Settings::load(&file).preferences;
        assert!(loaded.border && loaded.remember_recent);

        fs::write(&file, "{rozbité").unwrap();
        assert_eq!(Settings::load(&file), Settings::default());
        assert!(!file.exists() && dir.path().join("settings.invalid.json").exists());
    }

    #[test]
    fn recent_files_are_unique_and_limited() {
        let mut settings = Settings::default();
        for name in ["1", "2", "3", "4", "5", "6", "3"] {
            settings.add_recent(Path::new(name));
        }
        let names: Vec<_> = settings
            .recent
            .iter()
            .map(|p| p.to_str().unwrap())
            .collect();
        assert_eq!(names, ["3", "6", "5", "4", "2"]);

        settings.preferences.remember_recent = false;
        settings.add_recent(Path::new("7"));
        assert_eq!(settings.recent.len(), MAX_RECENT);
    }
}
