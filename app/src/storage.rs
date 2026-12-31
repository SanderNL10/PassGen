use crate::generator::PasswordOptions;
use std::fs;
use std::path::{Path, PathBuf};

fn config_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("Passgen").join("config.json"))
}

fn load_from(path: &Path) -> PasswordOptions {
    let Ok(raw) = fs::read_to_string(path) else {
        return PasswordOptions::default();
    };
    serde_json::from_str::<PasswordOptions>(&raw)
        .unwrap_or_default()
        .sanitized()
}

/// Writes beside the target and renames, so a crash cannot leave half a settings file.
fn write_json<T: serde::Serialize>(path: &Path, value: &T) {
    let Ok(json) = serde_json::to_string_pretty(value) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let temp = path.with_extension("json.tmp");
    if fs::write(&temp, json).is_ok() && fs::rename(&temp, path).is_err() {
        let _ = fs::remove_file(&temp);
    }
}

/// Load saved generator preferences from `%APPDATA%\Passgen\config.json`.
#[must_use]
pub fn load() -> PasswordOptions {
    config_path().map_or_else(PasswordOptions::default, |p| load_from(&p))
}

/// Persist generator preferences (never passwords) to `%APPDATA%\Passgen\config.json`.
pub fn save(options: &PasswordOptions) {
    if let Some(path) = config_path() {
        write_json(&path, options);
    }
}

/// App preferences, kept apart from generator options.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)]
pub struct Prefs {
    pub effects: bool,
    pub sounds: bool,
    pub always_on_top: bool,
    pub hide_from_capture: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            effects: true,
            sounds: true,
            always_on_top: false,
            hide_from_capture: false,
        }
    }
}

fn prefs_path() -> Option<PathBuf> {
    config_path().map(|p| p.with_file_name("prefs.json"))
}

#[must_use]
pub fn load_prefs() -> Prefs {
    prefs_path()
        .and_then(|p| fs::read_to_string(p).ok())
        .and_then(|raw| serde_json::from_str(&raw).ok())
        .unwrap_or_default()
}

pub fn save_prefs(prefs: Prefs) {
    if let Some(path) = prefs_path() {
        write_json(&path, &prefs);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_prefs_with_a_clear_time_still_load() {
        let raw = r#"{"effects":false,"sounds":false,"clipboard_secs":15}"#;
        assert!(
            serde_json::from_str::<Prefs>(raw).is_ok_and(|p| !p.effects && !p.sounds),
            "saved settings from 0.6.1 must survive"
        );
    }

    #[test]
    fn roundtrip_options_file() {
        let path = std::env::temp_dir().join("passgen_storage_test.json");
        let opts = PasswordOptions {
            length: 24,
            lowercase: true,
            uppercase: true,
            digits: true,
            symbols: true,
            exclude_ambiguous: true,
            ..PasswordOptions::default()
        };
        write_json(&path, &opts);
        let loaded = load_from(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(loaded, opts);
    }
}
