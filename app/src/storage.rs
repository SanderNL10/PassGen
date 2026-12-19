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
    serde_json::from_str(&raw).unwrap_or_default()
}

fn save_to(path: &Path, options: PasswordOptions) {
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&options) {
        let _ = fs::write(path, json);
    }
}

/// Load saved generator preferences from `%APPDATA%\Passgen\config.json`.
#[must_use]
pub fn load() -> PasswordOptions {
    config_path().map_or_else(PasswordOptions::default, |p| load_from(&p))
}

/// Persist generator preferences (never passwords) to `%APPDATA%\Passgen\config.json`.
pub fn save(options: PasswordOptions) {
    if let Some(path) = config_path() {
        save_to(&path, options);
    }
}

/// App preferences kept apart from generator options: effects and sounds on/off.
#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(default)]
pub struct Prefs {
    pub effects: bool,
    pub sounds: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            effects: true,
            sounds: true,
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
    if let (Some(path), Ok(json)) = (prefs_path(), serde_json::to_string_pretty(&prefs)) {
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let _ = fs::write(path, json);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        save_to(&path, opts);
        let loaded = load_from(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(loaded, opts);
    }
}
