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
        };
        save_to(&path, opts);
        let loaded = load_from(&path);
        let _ = fs::remove_file(&path);
        assert_eq!(loaded, opts);
    }
}
