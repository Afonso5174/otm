use std::collections::HashMap;
use winreg::enums::*;
use winreg::RegKey;

const TCP_PATH: &str = "SYSTEM\\CurrentControlSet\\Services\\Tcpip\\Parameters";
const PRIORITY_PATH: &str = "SYSTEM\\CurrentControlSet\\Control\\PriorityControl";

fn read_value(path: &str, name: &str) -> Option<u32> {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey_with_flags(path, KEY_READ)
        .ok()
        .and_then(|k| k.get_value::<u32, _>(name).ok())
}

pub struct RegistryOptimizer;

impl RegistryOptimizer {
    pub fn new() -> Self {
        Self
    }

    pub fn apply_optimizations(&mut self) -> Result<String, String> {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

        let tcp_key = hklm
            .open_subkey_with_flags(TCP_PATH, KEY_READ | KEY_WRITE)
            .map_err(|e| format!("Não foi possível abrir parâmetros TCP: {:?}", e))?;
        tcp_key.set_value("TcpNoDelay", &1u32).map_err(|e| format!("TcpNoDelay: {:?}", e))?;
        tcp_key.set_value("TcpAckFrequency", &1u32).map_err(|e| format!("TcpAckFrequency: {:?}", e))?;

        let priority_key = hklm
            .open_subkey_with_flags(PRIORITY_PATH, KEY_READ | KEY_WRITE)
            .map_err(|e| format!("Não foi possível abrir PriorityControl: {:?}", e))?;
        priority_key
            .set_value("Win32PrioritySeparation", &38u32)
            .map_err(|e| format!("Win32PrioritySeparation: {:?}", e))?;

        Ok("Otimizações aplicadas. Reinicia o PC para surtirem efeito.".to_string())
    }

    pub fn reset_optimizations(&mut self) -> Result<String, String> {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);

        let tcp_key = hklm
            .open_subkey_with_flags(TCP_PATH, KEY_READ | KEY_WRITE)
            .map_err(|e| format!("Não foi possível abrir parâmetros TCP: {:?}", e))?;
        tcp_key.set_value("TcpNoDelay", &0u32).map_err(|e| format!("TcpNoDelay reset: {:?}", e))?;
        tcp_key.set_value("TcpAckFrequency", &0u32).map_err(|e| format!("TcpAckFrequency reset: {:?}", e))?;

        let priority_key = hklm
            .open_subkey_with_flags(PRIORITY_PATH, KEY_READ | KEY_WRITE)
            .map_err(|e| format!("Não foi possível abrir PriorityControl: {:?}", e))?;
        priority_key
            .set_value("Win32PrioritySeparation", &2u32)
            .map_err(|e| format!("Win32PrioritySeparation reset: {:?}", e))?;

        Ok("Otimizações revertidas para os valores padrão.".to_string())
    }

    pub fn get_status(&self) -> HashMap<String, bool> {
        let mut status = HashMap::new();
        status.insert("TcpNoDelay".to_string(), read_value(TCP_PATH, "TcpNoDelay") == Some(1));
        status.insert("TcpAckFrequency".to_string(), read_value(TCP_PATH, "TcpAckFrequency") == Some(1));
        status.insert(
            "Win32PrioritySeparation".to_string(),
            read_value(PRIORITY_PATH, "Win32PrioritySeparation") == Some(38),
        );
        status
    }
}
