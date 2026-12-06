//! Window preferences that only the UI reads (theme mode, interface
//! language, compact navigation pane), in `<config dir>/ui.json`. Engine
//! settings stay in `settings.json` and go through registered actions.

use std::sync::Arc;

use craft_theme::{ModeChoice, ThemeDef};
use serde::{Deserialize, Serialize};

use crate::i18n::Lang;

/// The theme mode the user picked.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeMode {
    /// Follow the system's light or dark mode.
    System,
    Light,
    /// The default on first start (owner's decision 2026-12-06).
    #[default]
    Dark,
}

impl ThemeMode {
    /// Every mode, in menu order.
    pub const ALL: [ThemeMode; 3] = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];

    /// The mode's name in the interface language.
    pub fn label(self) -> &'static str {
        match self {
            ThemeMode::System => crate::i18n::t("Use system setting"),
            ThemeMode::Light => crate::i18n::t("Light"),
            ThemeMode::Dark => crate::i18n::t("Dark"),
        }
    }

    pub fn choice(self) -> ModeChoice {
        match self {
            ThemeMode::System => ModeChoice::System,
            ThemeMode::Light => ModeChoice::Light,
            ThemeMode::Dark => ModeChoice::Dark,
        }
    }
}

/// What `ui.json` holds.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UiPrefs {
    pub theme: ThemeMode,
    pub language: Lang,
    /// The navigation pane shows icons only.
    pub compact_nav: bool,
}

impl Default for UiPrefs {
    fn default() -> Self {
        UiPrefs {
            theme: ThemeMode::Dark,
            language: Lang::default(),
            compact_nav: false,
        }
    }
}

impl UiPrefs {
    fn path() -> std::path::PathBuf {
        vxa_core::paths::config_dir().join("ui.json")
    }

    /// The saved preferences; `VXA_UI_THEME` / `VXA_UI_LANG` override them
    /// (screenshots, tests).
    pub fn load() -> Self {
        let mut prefs: UiPrefs = std::fs::read_to_string(Self::path())
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        match std::env::var("VXA_UI_THEME").as_deref() {
            Ok("light") => prefs.theme = ThemeMode::Light,
            Ok("dark") => prefs.theme = ThemeMode::Dark,
            Ok("system") => prefs.theme = ThemeMode::System,
            _ => {}
        }
        match std::env::var("VXA_UI_LANG").as_deref() {
            Ok("en") => prefs.language = Lang::En,
            Ok("ru") => prefs.language = Lang::Ru,
            _ => {}
        }
        prefs
    }

    /// Save; a failure only costs the preference, so it is ignored.
    pub fn save(&self) {
        let path = Self::path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(path, text);
        }
    }
}

/// The app's theme: Fluent-style neutrals with the blue accent.
pub fn fluent_theme() -> Option<Arc<ThemeDef>> {
    const JSON: &[u8] = include_bytes!("../assets/fluent-theme.json");
    craft_theme::format::parse(JSON)
        .ok()
        .map(|file| Arc::new(file.theme))
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_bundled_theme_parses() {
        assert!(super::fluent_theme().is_some());
        assert_eq!(super::UiPrefs::default().theme, super::ThemeMode::Dark);
    }
}
