use crate::generator::PasswordOptions;
use std::fs;
use std::path::PathBuf;

fn config_path() -> Option<PathBuf> {
    let appdata = std::env::var_os("APPDATA")?;
    Some(PathBuf::from(appdata).join("Passgen").join("config.json"))
}

/// Load saved generator preferences from `%APPDATA%\Passgen\config.json`.
/// Falls back to defaults if missing or unreadable.
#[must_use]
pub fn load() -> PasswordOptions {
    let Some(path) = config_path() else {
        return PasswordOptions::default();
    };
    let Ok(raw) = fs::read_to_string(path) else {
        return PasswordOptions::default();
    };
    serde_json::from_str(&raw).unwrap_or_default()
}

/// Persist generator preferences (never passwords) to `%APPDATA%\Passgen\config.json`.
pub fn save(options: PasswordOptions) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if let Ok(json) = serde_json::to_string_pretty(&options) {
        let _ = fs::write(path, json);
    }
}
