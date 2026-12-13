// Power plan and USB selective suspend management.
//
// * Duplicates (once) and activates Windows' "Ultimate Performance" scheme.
// * Disables USB Selective Suspend on the active scheme, a common source of
//   micro-stutters on wireless/2.4 GHz peripherals.
//
// Everything is backed up (previous scheme GUID, previous AC/DC USB values) so
// the user can restore the original configuration at any time.

use serde::{Deserialize, Serialize};
use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

use super::storage;

pub const ULTIMATE_PERFORMANCE_GUID: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
const USB_SUBGROUP_GUID: &str = "2a737441-1930-4402-8d77-b2bebba308a3";
const USB_SELECTIVE_SUSPEND_GUID: &str = "48e6b7a6-50f5-4782-a5d4-53bb8f07e226";
const BACKUP_FILE: &str = "power_backup.json";

#[derive(Debug, Clone, Serialize)]
pub struct PowerStatus {
    pub active_scheme: String,
    pub active_guid: String,
    pub ultimate_available: bool,
    pub usb_suspend_disabled: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
struct PowerBackup {
    previous_scheme: Option<String>,
    usb_ac: Option<u32>,
    usb_dc: Option<u32>,
}

fn backup() -> PowerBackup {
    storage::read_json(BACKUP_FILE).unwrap_or_default()
}

fn save_backup(backup: &PowerBackup) -> Result<(), String> {
    storage::write_json(BACKUP_FILE, backup)
}

fn run_powercfg(args: &[&str]) -> Result<String, String> {
    let output = super::hidden_command("powercfg")
        .args(args)
        .output()
        .map_err(|e| format!("Não foi possível executar powercfg: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout).to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        return Err(if stderr.is_empty() {
            format!("powercfg {:?} falhou (código {}).", args, output.status)
        } else {
            format!("powercfg falhou: {}", stderr)
        });
    }

    Ok(format!("{}\n{}", stdout, stderr))
}

fn extract_guid(text: &str) -> Option<String> {
    text.split(|c: char| !(c.is_ascii_hexdigit() || c == '-'))
        .find(|token| token.len() == 36 && token.chars().filter(|c| *c == '-').count() == 4)
        .map(|token| token.to_ascii_lowercase())
}

fn extract_scheme_name(text: &str) -> Option<String> {
    let start = text.find('(')?;
    let end = text[start..].find(')')? + start;
    let name = text[start + 1..end].trim();
    if name.is_empty() {
        None
    } else {
        Some(name.to_string())
    }
}

fn setting_path(scheme: &str) -> String {
    format!(
        r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\{}\{}\{}",
        scheme, USB_SUBGROUP_GUID, USB_SELECTIVE_SUSPEND_GUID
    )
}

fn read_usb_index(scheme: &str, value_name: &str) -> Option<u32> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm.open_subkey(setting_path(scheme)).ok()?;
    key.get_value(value_name).ok()
}

fn active_scheme_guid() -> Result<String, String> {
    let output = run_powercfg(&["/getactivescheme"])?;
    extract_guid(&output).ok_or_else(|| {
        "Não foi possível identificar o plano de energia ativo.".to_string()
    })
}

fn scheme_list() -> String {
    run_powercfg(&["/list"]).unwrap_or_default()
}

pub fn status() -> PowerStatus {
    let active = run_powercfg(&["/getactivescheme"]).unwrap_or_default();
    let active_guid = extract_guid(&active).unwrap_or_default();
    let active_scheme =
        extract_scheme_name(&active).unwrap_or_else(|| "Desconhecido".to_string());
    let list = scheme_list().to_ascii_lowercase();

    PowerStatus {
        active_scheme,
        ultimate_available: list.contains(ULTIMATE_PERFORMANCE_GUID),
        usb_suspend_disabled: !active_guid.is_empty()
            && read_usb_index(&active_guid, "ACSettingIndex") == Some(0),
        active_guid,
    }
}

/// Duplicates (if needed) and activates Ultimate Performance.
pub fn enable_ultimate_performance() -> Result<String, String> {
    let current = active_scheme_guid().ok();

    let guid = if scheme_list().to_ascii_lowercase().contains(ULTIMATE_PERFORMANCE_GUID) {
        ULTIMATE_PERFORMANCE_GUID.to_string()
    } else {
        let output = run_powercfg(&["-duplicatescheme", ULTIMATE_PERFORMANCE_GUID])?;
        extract_guid(&output).ok_or_else(|| {
            "O Windows não devolveu o GUID do plano Ultimate Performance. Este plano só existe em Windows 10/11 Pro, Enterprise ou Education.".to_string()
        })?
    };

    let mut backup = backup();
    if backup.previous_scheme.is_none() {
        backup.previous_scheme = current;
    }
    save_backup(&backup)?;

    run_powercfg(&["/setactive", &guid])?;
    Ok(
        "Plano de energia Ultimate Performance ativado. A alteração fica reversível em Restore Power Defaults."
            .to_string(),
    )
}

/// Disables USB Selective Suspend for the active scheme (AC + battery).
pub fn disable_usb_selective_suspend() -> Result<String, String> {
    let active = active_scheme_guid()?;

    let mut backup = backup();
    if backup.usb_ac.is_none() {
        backup.usb_ac = read_usb_index(&active, "ACSettingIndex");
    }
    if backup.usb_dc.is_none() {
        backup.usb_dc = read_usb_index(&active, "DCSettingIndex");
    }
    save_backup(&backup)?;

    run_powercfg(&[
        "/setacvalueindex",
        "SCHEME_CURRENT",
        USB_SUBGROUP_GUID,
        USB_SELECTIVE_SUSPEND_GUID,
        "0",
    ])?;
    run_powercfg(&[
        "/setdcvalueindex",
        "SCHEME_CURRENT",
        USB_SUBGROUP_GUID,
        USB_SELECTIVE_SUSPEND_GUID,
        "0",
    ])?;
    run_powercfg(&["/setactive", "SCHEME_CURRENT"])?;

    Ok("USB Selective Suspend desativado (AC e bateria).".to_string())
}

/// Restores the previous power scheme and USB suspend values.
pub fn restore_defaults() -> Result<String, String> {
    let backup = backup();
    let mut notes: Vec<String> = Vec::new();

    if let Some(scheme) = backup.previous_scheme.as_deref() {
        if extract_guid(scheme).is_some() {
            run_powercfg(&["/setactive", scheme])?;
            notes.push("plano de energia anterior restaurado".to_string());
        }
    }

    if backup.usb_ac.is_some() || backup.usb_dc.is_some() {
        let ac = backup.usb_ac.unwrap_or(1).to_string();
        let dc = backup.usb_dc.unwrap_or(1).to_string();
        run_powercfg(&[
            "/setacvalueindex",
            "SCHEME_CURRENT",
            USB_SUBGROUP_GUID,
            USB_SELECTIVE_SUSPEND_GUID,
            &ac,
        ])?;
        run_powercfg(&[
            "/setdcvalueindex",
            "SCHEME_CURRENT",
            USB_SUBGROUP_GUID,
            USB_SELECTIVE_SUSPEND_GUID,
            &dc,
        ])?;
        run_powercfg(&["/setactive", "SCHEME_CURRENT"])?;
        notes.push("USB Selective Suspend restaurado".to_string());
    }

    if notes.is_empty() {
        Ok("Não havia alterações de energia guardadas para restaurar.".to_string())
    } else {
        Ok(format!("Energia restaurada: {}.", notes.join("; ")))
    }
}
