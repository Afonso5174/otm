// Personalised Game Boost whitelist.
//
// Entries are executable names (e.g. `spotify.exe`) that must never be
// suspended nor have their working set trimmed. The list is edited in the UI
// and persisted at `%LOCALAPPDATA%\OTM\custom_whitelist.json`.

use std::collections::HashSet;

use super::storage;

const FILE_NAME: &str = "custom_whitelist.json";

/// Turns user input into a bare, lower-case executable name.
/// Accepts full paths as a convenience (`C:\Apps\Spotify.exe` -> `spotify.exe`).
pub fn normalize(raw: &str) -> Option<String> {
    let name = raw
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if name.is_empty() || name == ".exe" || name.len() > 128 {
        return None;
    }
    // Names are plain file names, never extra arguments or paths.
    if name.contains(char::is_whitespace) || name.contains(':') {
        return None;
    }

    Some(name)
}

pub fn load() -> Vec<String> {
    let mut list: Vec<String> = storage::read_json::<Vec<String>>(FILE_NAME)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|entry| normalize(&entry))
        .collect();
    list.sort();
    list.dedup();
    list
}

pub fn save(entries: &[String]) -> Result<(), String> {
    let mut list: Vec<String> = entries
        .iter()
        .filter_map(|entry| normalize(entry))
        .collect();
    list.sort();
    list.dedup();
    storage::write_json(FILE_NAME, &list)
}

pub fn add(raw: &str) -> Result<Vec<String>, String> {
    let entry = normalize(raw).ok_or_else(|| {
        "Nome de executável inválido. Usa apenas o nome do ficheiro, ex.: spotify.exe.".to_string()
    })?;

    let mut list = load();
    if !list.contains(&entry) {
        list.push(entry);
        save(&list)?;
    }
    Ok(list)
}

pub fn remove(raw: &str) -> Result<Vec<String>, String> {
    let entry = normalize(raw).ok_or_else(|| "Nome de executável inválido.".to_string())?;
    let mut list = load();
    list.retain(|item| item != &entry);
    save(&list)?;
    Ok(list)
}

/// Loads the whitelist as a set for the process scans. `process_name` is
/// compared with and without the `.exe` suffix so both forms work.
pub fn load_set() -> HashSet<String> {
    load().into_iter().collect()
}

pub fn matches(entries: &HashSet<String>, process_name: &str) -> bool {
    if entries.is_empty() {
        return false;
    }

    let name = process_name.trim().to_ascii_lowercase();
    if entries.contains(&name) {
        return true;
    }

    let base = name.strip_suffix(".exe").unwrap_or(&name);
    entries.contains(base)
}
