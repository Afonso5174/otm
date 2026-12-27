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
/// Spaces are allowed because Windows executables commonly contain them
/// (e.g. `VantaDesk StartMenu.exe`).
pub fn normalize(raw: &str) -> Option<String> {
    let name = raw
        .trim()
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase();

    if name.is_empty() || name == ".exe" || name == "." || name == ".." || name.len() > 128 {
        return None;
    }
    // Names are plain file names, never extra arguments or invalid Windows
    // filename characters.
    if name.contains(':')
        || name
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '*' | '?' | '<' | '>' | '|'))
    {
        return None;
    }

    Some(name)
}

fn clean<I: IntoIterator<Item = String>>(entries: I) -> Vec<String> {
    let mut list: Vec<String> = entries
        .into_iter()
        .filter_map(|entry| normalize(&entry))
        .collect();
    list.sort();
    list.dedup();
    list
}

/// Recovers entries from a hand-edited/invalid JSON file. This happens when
/// someone adds entries manually and forgets commas. Extracting every quoted
/// string means an existing list is never silently lost or capped.
fn decode_lenient(raw: &str) -> Vec<String> {
    let mut quoted = Vec::new();
    let mut current = String::new();
    let mut in_quotes = false;
    let mut escaped = false;

    for ch in raw.chars() {
        if in_quotes {
            if escaped {
                current.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                quoted.push(std::mem::take(&mut current));
                in_quotes = false;
            } else {
                current.push(ch);
            }
        } else if ch == '"' {
            in_quotes = true;
            current.clear();
        }
    }

    if quoted.is_empty() {
        // Fallback for unquoted line lists.
        for line in raw.lines() {
            let candidate = line
                .trim()
                .trim_matches(|c| matches!(c, '[' | ']' | ','))
                .trim();
            if !candidate.is_empty() {
                quoted.push(candidate.to_string());
            }
        }
    }

    clean(quoted)
}

pub fn load() -> Vec<String> {
    if let Some(parsed) = storage::read_json::<Vec<String>>(FILE_NAME) {
        return clean(parsed);
    }

    // Corrupt/manually-edited file: recover entries and rewrite a valid JSON
    // file, without imposing any maximum number of exclusions.
    let Ok(raw) = std::fs::read_to_string(storage::path(FILE_NAME)) else {
        return Vec::new();
    };
    if raw.trim().is_empty() {
        return Vec::new();
    }

    let recovered = decode_lenient(&raw);
    if !recovered.is_empty() {
        let _ = save(&recovered);
    }
    recovered
}

pub fn save(entries: &[String]) -> Result<(), String> {
    let list = clean(entries.iter().cloned());
    storage::write_json(FILE_NAME, &list)
}

pub fn add(raw: &str) -> Result<Vec<String>, String> {
    let entry = normalize(raw).ok_or_else(|| {
        "Nome de executável inválido. Usa apenas o nome do ficheiro, ex.: spotify.exe.".to_string()
    })?;

    let mut list = load();
    if !list.contains(&entry) {
        list.push(entry);
        list.sort();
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_spaces_and_full_paths() {
        assert_eq!(
            normalize(r"C:\Program Files\VantaDesk\VantaDesk StartMenu.exe").as_deref(),
            Some("vantadesk startmenu.exe")
        );
        assert_eq!(
            normalize("  VantaDesk Sensores.exe  ").as_deref(),
            Some("vantadesk sensores.exe")
        );
        assert_eq!(normalize("spotify.exe").as_deref(), Some("spotify.exe"));
        assert_eq!(normalize(""), None);
        assert_eq!(normalize("bad|name.exe"), None);
        assert_eq!(normalize("bad:name.exe"), None);
    }

    #[test]
    fn recovers_malformed_file_without_limit() {
        let mut raw = String::from("[\n");
        for i in 0..20 {
            raw.push_str(&format!("  \"App {i}.exe\"\n"));
        }
        raw.push(']');

        let recovered = decode_lenient(&raw);
        assert_eq!(recovered.len(), 20);
        assert!(recovered.contains(&"app 0.exe".to_string()));
        assert!(recovered.contains(&"app 19.exe".to_string()));
    }

    #[test]
    fn clean_dedups_and_keeps_large_lists() {
        let input: Vec<String> = (0..50)
            .map(|i| format!("process{i}.exe"))
            .chain(std::iter::once("process0.exe".to_string()))
            .collect();
        let cleaned = clean(input);
        assert_eq!(cleaned.len(), 50);
    }
}
