use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use windows::Win32::Globalization::{GetUserDefaultLocaleName, GetUserDefaultUILanguage};

const LANG_KOREAN_PRIMARY_ID: u16 = 0x12;

/// Supported UI and diagnostic message languages.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Ko,
    En,
}

impl Language {
    /// All supported languages in display order.
    pub const ALL: [Self; 2] = [Self::Ko, Self::En];

    /// Short ISO language code (`"ko"` or `"en"`).
    pub const fn code(&self) -> &'static str {
        match self {
            Self::Ko => "ko",
            Self::En => "en",
        }
    }

    /// Native display name shown in the UI language switcher.
    pub const fn display_name(&self) -> &'static str {
        match self {
            Self::Ko => "한국어",
            Self::En => "English",
        }
    }

    /// Maps a Windows `LANGID` (where primary language ID is `lang_id & 0x03FF`) to `Language`.
    /// Korean (`0x12`, e.g., `0x0412` / `0x0812`) maps to `Language::Ko`; all others fall back to `Language::En`.
    pub const fn from_lang_id(lang_id: u16) -> Self {
        if (lang_id & 0x03FF) == LANG_KOREAN_PRIMARY_ID {
            Self::Ko
        } else {
            Self::En
        }
    }

    /// Maps a BCP-47 / Windows locale string (e.g. `"ko-KR"`, `"en-US"`) to `Language`.
    pub fn from_locale_name(locale: &str) -> Self {
        let lower = locale.trim().to_ascii_lowercase();
        if lower == "ko" || lower.starts_with("ko-") || lower.starts_with("ko_") {
            Self::Ko
        } else {
            Self::En
        }
    }
}

/// Persisted user preferences stored in `settings.json`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub language: Option<Language>,
    pub dark_mode: Option<bool>,
}

/// Detects the current Windows user interface language via Win32 `GetUserDefaultUILanguage`,
/// falling back to `GetUserDefaultLocaleName` if needed.
pub fn detect_windows_language() -> Language {
    let lang_id = unsafe { GetUserDefaultUILanguage() };
    if lang_id != 0 {
        return Language::from_lang_id(lang_id);
    }

    let mut buf = [0u16; 85];
    let len = unsafe { GetUserDefaultLocaleName(&mut buf) };
    if len > 1 {
        let end = (len as usize).saturating_sub(1).min(buf.len());
        let locale = String::from_utf16_lossy(&buf[..end]);
        return Language::from_locale_name(&locale);
    }

    Language::En
}

/// Returns the per-user configuration file path (`.../gamma-keeper/settings.json`).
pub fn settings_file_path() -> Option<PathBuf> {
    ProjectDirs::from("", "", "gamma-keeper").map(|dirs| dirs.config_dir().join("settings.json"))
}

/// Loads `AppSettings` from `path`. Returns `Ok(AppSettings::default())` if the file does not exist yet.
pub fn load_settings_from(path: &Path) -> Result<AppSettings, String> {
    let content = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == ErrorKind::NotFound => return Ok(AppSettings::default()),
        Err(err) => {
            return Err(format!(
                "Failed to read settings file ({}): {err}",
                path.display()
            ));
        }
    };

    serde_json::from_str::<AppSettings>(&content)
        .map_err(|err| format!("Failed to parse settings JSON ({}): {err}", path.display()))
}

/// Saves `AppSettings` as pretty-printed JSON to `path`, creating parent directories if needed.
pub fn save_settings_to(path: &Path, settings: &AppSettings) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|err| {
            format!(
                "Failed to create settings directory ({}): {err}",
                parent.display()
            )
        })?;
    }

    let json = serde_json::to_string_pretty(settings)
        .map_err(|err| format!("Failed to serialize settings JSON: {err}"))?;

    std::fs::write(path, json).map_err(|err| {
        format!(
            "Failed to write settings file ({}): {err}",
            path.display()
        )
    })
}

/// Loads `AppSettings` from the default per-user `settings_file_path()`.
pub fn load_settings() -> Result<AppSettings, String> {
    let Some(path) = settings_file_path() else {
        return Ok(AppSettings::default());
    };
    load_settings_from(&path)
}

/// Saves `AppSettings` to the default per-user `settings_file_path()`.
pub fn save_settings(settings: &AppSettings) -> Result<(), String> {
    let path = settings_file_path()
        .ok_or_else(|| "Could not determine user configuration directory.".to_owned())?;
    save_settings_to(&path, settings)
}

/// Resolves the startup language: uses the saved user preference when present,
/// otherwise detects the Windows OS UI language.
pub fn resolve_initial_language(settings: &AppSettings) -> Language {
    settings.language.unwrap_or_else(detect_windows_language)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_settings_path(tag: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("gamma_keeper_settings_test_{}_{tag}", std::process::id()))
            .join("settings.json")
    }

    #[test]
    fn lang_id_maps_korean_and_non_korean() {
        assert_eq!(Language::from_lang_id(0x0412), Language::Ko); // ko-KR
        assert_eq!(Language::from_lang_id(0x0812), Language::Ko); // ko (Johab)
        assert_eq!(Language::from_lang_id(0x0012), Language::Ko); // neutral ko
        assert_eq!(Language::from_lang_id(0x0409), Language::En); // en-US
        assert_eq!(Language::from_lang_id(0x0809), Language::En); // en-GB
        assert_eq!(Language::from_lang_id(0x0411), Language::En); // ja-JP
        assert_eq!(Language::from_lang_id(0x0000), Language::En);
    }

    #[test]
    fn locale_name_maps_korean_and_others() {
        assert_eq!(Language::from_locale_name("ko"), Language::Ko);
        assert_eq!(Language::from_locale_name("ko-KR"), Language::Ko);
        assert_eq!(Language::from_locale_name("  KO_kr "), Language::Ko);
        assert_eq!(Language::from_locale_name("en-US"), Language::En);
        assert_eq!(Language::from_locale_name("ja-JP"), Language::En);
        assert_eq!(Language::from_locale_name(""), Language::En);
    }

    #[test]
    fn language_helpers_return_expected_codes_and_names() {
        assert_eq!(Language::Ko.code(), "ko");
        assert_eq!(Language::En.code(), "en");
        assert_eq!(Language::Ko.display_name(), "한국어");
        assert_eq!(Language::En.display_name(), "English");
    }

    #[test]
    fn resolve_initial_language_prefers_saved_otherwise_os_default() {
        let override_en = AppSettings {
            language: Some(Language::En),
            dark_mode: None,
        };
        assert_eq!(resolve_initial_language(&override_en), Language::En);

        let override_ko = AppSettings {
            language: Some(Language::Ko),
            dark_mode: Some(true),
        };
        assert_eq!(resolve_initial_language(&override_ko), Language::Ko);

        let unset = AppSettings::default();
        assert_eq!(resolve_initial_language(&unset), detect_windows_language());
    }

    #[test]
    fn settings_roundtrip_and_missing_file_behavior() {
        let path = temp_settings_path("roundtrip");
        let parent = path.parent().unwrap().to_path_buf();
        let _ = std::fs::remove_dir_all(&parent);

        let initial = load_settings_from(&path).expect("missing file should yield default");
        assert_eq!(initial, AppSettings::default());

        let saved = AppSettings {
            language: Some(Language::Ko),
            dark_mode: Some(true),
        };
        save_settings_to(&path, &saved).expect("save should create parent dir and write json");
        let loaded = load_settings_from(&path).expect("load should succeed");
        assert_eq!(loaded, saved);

        let updated = AppSettings {
            language: Some(Language::En),
            dark_mode: Some(false),
        };
        save_settings_to(&path, &updated).expect("overwrite should succeed");
        let reloaded = load_settings_from(&path).expect("reload should succeed");
        assert_eq!(reloaded, updated);

        let _ = std::fs::remove_dir_all(&parent);
    }

    #[test]
    fn settings_json_is_backward_compatible_with_partial_and_legacy_fields() {
        let empty: AppSettings = serde_json::from_str("{}").expect("empty object should parse");
        assert_eq!(empty, AppSettings::default());

        let dark_only: AppSettings =
            serde_json::from_str(r#"{"dark_mode": true}"#).expect("partial object should parse");
        assert_eq!(dark_only.language, None);
        assert_eq!(dark_only.dark_mode, Some(true));

        let lang_only: AppSettings =
            serde_json::from_str(r#"{"language": "ko"}"#).expect("language field should parse");
        assert_eq!(lang_only.language, Some(Language::Ko));
        assert_eq!(lang_only.dark_mode, None);

        let legacy_startup: AppSettings =
            serde_json::from_str(r#"{"language": "ko", "dark_mode": true, "apply_on_startup": true}"#)
                .expect("legacy apply_on_startup field should be ignored safely");
        assert_eq!(legacy_startup.language, Some(Language::Ko));
        assert_eq!(legacy_startup.dark_mode, Some(true));
    }

    #[test]
    fn settings_file_path_ends_with_settings_json() {
        if let Some(path) = settings_file_path() {
            assert_eq!(
                path.file_name().and_then(|n| n.to_str()),
                Some("settings.json")
            );
        }
    }
}
