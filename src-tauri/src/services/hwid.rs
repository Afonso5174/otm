//! Identificador de hardware (HWID) usado para ligar a conta a um PC.
//!
//! O valor é o UUID da motherboard (`Win32_ComputerSystemProduct.UUID`),
//! em maiúsculas e no formato `XXXXXXXX-XXXX-XXXX-XXXX-XXXXXXXXXXXX`.
//! É o mesmo formato já usado em `Usuarios/{uid}/HWID` na Realtime Database.

use winreg::enums::HKEY_LOCAL_MACHINE;
use winreg::RegKey;

#[cfg(test)]
const GUID_LEN: usize = 36;

/// Devolve o HWID deste PC.
pub fn compute() -> Result<String, String> {
    if let Some(uuid) = motherboard_uuid() {
        return Ok(uuid);
    }

    // Fallback para PCs/BIOS sem UUID de SMBIOS válido.
    machine_guid()
        .map(|guid| guid.trim().to_uppercase())
        .map_err(|e| format!("Não foi possível ler o HWID: {}", e))
}

fn machine_guid() -> std::io::Result<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let key = hklm.open_subkey("SOFTWARE\\Microsoft\\Cryptography")?;
    key.get_value("MachineGuid")
}

#[cfg(windows)]
fn motherboard_uuid() -> Option<String> {
    use windows::Win32::System::SystemInformation::{
        GetSystemFirmwareTable, FIRMWARE_TABLE_PROVIDER,
    };

    // 'RSMB' (Raw SMBIOS) em little-endian.
    const RSMB: FIRMWARE_TABLE_PROVIDER = FIRMWARE_TABLE_PROVIDER(0x424D_5352);

    let size = unsafe { GetSystemFirmwareTable(RSMB, 0, None) };
    if size <= 8 {
        return None;
    }

    let mut buffer = vec![0u8; size as usize];
    let written = unsafe { GetSystemFirmwareTable(RSMB, 0, Some(&mut buffer)) };
    if written == 0 {
        return None;
    }
    buffer.truncate(written as usize);

    let uuid = find_smbios_type1_uuid(&buffer)?;
    if is_placeholder_uuid(&uuid) {
        return None;
    }

    Some(format_uuid(&uuid))
}

/// Percorre a tabela SMBIOS e devolve o UUID da estrutura tipo 1.
fn find_smbios_type1_uuid(buffer: &[u8]) -> Option<[u8; 16]> {
    if buffer.len() < 8 {
        return None;
    }

    let mut offset = 8; // RawSMBIOSData header
    while offset + 4 <= buffer.len() {
        let table_type = buffer[offset];
        let table_len = buffer[offset + 1] as usize;

        if table_len < 4 || offset + table_len > buffer.len() {
            break;
        }

        // System Information (tipo 1): UUID em 0x08, 16 bytes.
        if table_type == 1 && table_len >= 0x18 {
            let mut uuid = [0u8; 16];
            uuid.copy_from_slice(&buffer[offset + 0x08..offset + 0x18]);
            return Some(uuid);
        }

        // Avança a área formatada e a lista de strings (terminada por 00 00).
        let mut next = offset + table_len;
        while next + 1 < buffer.len() && !(buffer[next] == 0 && buffer[next + 1] == 0) {
            next += 1;
        }
        offset = next + 2;

        if table_type == 127 {
            break;
        }
    }

    None
}

/// Converte os 16 bytes do SMBIOS para o formato textual do Windows.
fn format_uuid(bytes: &[u8; 16]) -> String {
    format!(
        "{:02X}{:02X}{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}-{:02X}{:02X}{:02X}{:02X}{:02X}{:02X}",
        bytes[3], bytes[2], bytes[1], bytes[0],
        bytes[5], bytes[4],
        bytes[7], bytes[6],
        bytes[8], bytes[9],
        bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

fn is_placeholder_uuid(bytes: &[u8; 16]) -> bool {
    bytes.iter().all(|b| *b == 0x00) || bytes.iter().all(|b| *b == 0xFF)
}

#[cfg(not(windows))]
fn motherboard_uuid() -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_format_matches_windows_byte_order() {
        let bytes = [
            0xC0, 0x15, 0x46, 0x07, 0x40, 0x73, 0xEB, 0x11, 0x80, 0xEC, 0x8C, 0x8C, 0xAA, 0xE6,
            0xD1, 0xC1,
        ];
        assert_eq!(
            format_uuid(&bytes),
            "074615C0-7340-11EB-80EC-8C8CAAE6D1C1"
        );
    }

    #[test]
    fn hwid_is_a_guid() {
        let value = compute().expect("HWID should be readable");
        assert_eq!(value.len(), GUID_LEN, "HWID must be a GUID: {}", value);
        assert_eq!(
            value.matches('-').count(),
            4,
            "HWID must contain 4 dashes: {}",
            value
        );
        assert!(
            value.chars().all(|c| c == '-' || c.is_ascii_hexdigit()),
            "HWID must be hexadecimal: {}",
            value
        );
        assert_eq!(value, value.to_uppercase(), "HWID must be uppercase");
    }

    #[test]
    fn hwid_is_stable() {
        let first = compute().expect("first HWID");
        let second = compute().expect("second HWID");
        assert_eq!(first, second, "HWID must not change between calls");
    }
}
