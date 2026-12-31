//! Příkazy aplikace společné pro menu, panel nástrojů i klávesové zkratky.

macro_rules! actions {
    ($($name:ident $id:literal $label:literal $shortcut:literal,)*) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum Action {
            $($name,)*
        }

        impl Action {
            pub const ALL: &[Self] = &[$(Self::$name,)*];

            /// Stálé jméno pro soubor s nastavením a pro texty.
            pub fn id(self) -> &'static str {
                match self {
                    $(Self::$name => $id,)*
                }
            }

            pub fn label(self) -> &'static str {
                match self {
                    $(Self::$name => $label,)*
                }
            }

            /// Výchozí zkratka C++ verze, prázdná znamená žádnou.
            pub(crate) fn default_shortcut(self) -> &'static str {
                match self {
                    // Na macOS má předvolby pevně dané systém.
                    Self::Settings if cfg!(target_os = "macos") => "Meta+,",
                    $(Self::$name => $shortcut,)*
                }
            }
        }
    };
}

actions! {
    OpenFile "open_file" "Otevřít soubor…" "O",
    OpenFolder "open_folder" "Otevřít složku…" "",
    ClearHistory "clear_history" "Vymazat historii" "Alt+C",
    Settings "settings" "Předvolby…" "P",
    Quit "quit" "Konec" "Q",
    Fullscreen "fullscreen" "Celá obrazovka" "F",
    RotateLeft "rotate_left" "Otočit doleva" ",",
    RotateRight "rotate_right" "Otočit doprava" ".",
    FlipHorizontally "flip_horizontally" "Překlopit kolem vodorovné osy" "H",
    FlipVertically "flip_vertically" "Překlopit kolem svislé osy" "V",
    ZoomIn "zoom_in" "Přiblížit" "+",
    ZoomOut "zoom_out" "Oddálit" "-",
    ZoomReset "zoom_reset" "Původní velikost" "*",
    FitToWindow "fit_to_window" "Přizpůsobit oknu" "W",
    Previous "previous" "Předchozí obrázek" "[",
    Next "next" "Další obrázek" "]",
    ScrollUp "scroll_up" "Posunout nahoru" "I",
    ScrollDown "scroll_down" "Posunout dolů" "K",
    ScrollLeft "scroll_left" "Posunout doleva" "J",
    ScrollRight "scroll_right" "Posunout doprava" "L",
    ToggleStatusBar "toggle_status_bar" "Stavový řádek" "S",
    ToggleNavigation "toggle_navigation" "Navigace" "N",
    ToggleInformation "toggle_information" "Informace" "E",
    ToggleToolBar "toggle_tool_bar" "Panel nástrojů" "T",
    About "about" "O aplikaci" "F1",
    AboutComponents "about_components" "O komponentách" "",
    SupportedFormats "supported_formats" "Podporované formáty" "",
    ReleaseNotes "release_notes" "Poznámky k vydání" "",
}

impl Action {
    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|a| a.id() == id)
    }

    /// Příkaz s výchozí jednoznakovou zkratkou `c`.
    pub fn from_char(c: char) -> Option<Self> {
        let c = c.to_uppercase().to_string();
        Self::ALL
            .iter()
            .copied()
            .find(|a| a.default_shortcut() == c)
    }

    pub fn shortcut(self) -> Option<String> {
        Some(self.default_shortcut().to_owned()).filter(|s| !s.is_empty())
    }

    /// Bez načteného obrázku nedává příkaz smysl.
    pub fn needs_image(self) -> bool {
        use Action::*;
        matches!(
            self,
            RotateLeft
                | RotateRight
                | FlipHorizontally
                | FlipVertically
                | ZoomIn
                | ZoomOut
                | ZoomReset
                | ScrollUp
                | ScrollDown
                | ScrollLeft
                | ScrollRight
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_lead_back() {
        for action in Action::ALL {
            assert_eq!(Action::from_id(action.id()), Some(*action));
        }
        assert_eq!(Action::from_id("nic"), None);
    }

    #[test]
    fn default_characters_ignore_case() {
        assert_eq!(Action::from_char('q'), Some(Action::Quit));
        assert_eq!(Action::from_char('+'), Some(Action::ZoomIn));
        assert_eq!(Action::from_char('x'), None);
    }
}
