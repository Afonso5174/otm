// Helpers for OTM's own persisted files (%LOCALAPPDATA%\OTM).
//
// All settings live under the same folder so cleanup and support are simple.

use std::path::PathBuf;

/// `%LOCALAPPDATA%\OTM` (or the temp folder if LOCALAPPDATA is unavailable).
pub fn otm_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir)
        .join("OTM")
}

pub fn path(file_name: &str) -> PathBuf {
    otm_dir().join(file_name)
}

pub fn ensure_dir() -> Result<(), String> {
    std::fs::create_dir_all(otm_dir())
        .map_err(|e| format!("Não foi possível criar a pasta de dados do OTM: {}", e))
}

/// Serializes `value` as pretty JSON into `%LOCALAPPDATA%\OTM\<file_name>`.
pub fn write_json<T: serde::Serialize>(file_name: &str, value: &T) -> Result<(), String> {
    ensure_dir()?;
    let contents = serde_json::to_string_pretty(value)
        .map_err(|e| format!("Não foi possível serializar {}: {}", file_name, e))?;
    std::fs::write(path(file_name), contents)
        .map_err(|e| format!("Não foi possível guardar {}: {}", file_name, e))
}

/// Reads and parses `%LOCALAPPDATA%\OTM\<file_name>`. Missing or corrupt files
/// are treated as "no saved value" so a broken file never blocks the app.
pub fn read_json<T: serde::de::DeserializeOwned>(file_name: &str) -> Option<T> {
    let contents = std::fs::read_to_string(path(file_name)).ok()?;
    serde_json::from_str(&contents).ok()
}
