use winreg::enums::*;
use winreg::RegKey;

use super::friendly_io;

pub struct ServiceDef {
    pub name: &'static str,
    pub display_name: &'static str,
    pub description: &'static str,
    pub default_start: u32,
}

/// Serviços do Windows que podem ser desativados com segurança durante gaming.
/// `default_start` é o valor original do registo para o qual o serviço deve voltar
/// ao ser reativado (2 = Automático, 3 = Manual).
pub const SERVICES: &[ServiceDef] = &[
    ServiceDef {
        name: "SysMain",
        display_name: "Superfetch / ReadyBoost",
        description: "Pré-carrega aplicações em memória. Pode causar picos de disco e CPU durante o jogo.",
        default_start: 2,
    },
    ServiceDef {
        name: "WSearch",
        display_name: "Windows Search",
        description: "Indexa ficheiros em segundo plano. Desativa se não usas a pesquisa do Windows.",
        default_start: 2,
    },
    ServiceDef {
        name: "DiagTrack",
        display_name: "Connected User Experiences and Telemetry",
        description: "Envia dados de diagnóstico e utilização para a Microsoft.",
        default_start: 2,
    },
    ServiceDef {
        name: "dmwappushservice",
        display_name: "WAP Push Message Routing",
        description: "Auxiliar de gestão de dispositivos móveis. Desnecessário num desktop.",
        default_start: 3,
    },
    ServiceDef {
        name: "lfsvc",
        display_name: "Geolocation Service",
        description: "Rastreia a localização do dispositivo para aplicações.",
        default_start: 3,
    },
    ServiceDef {
        name: "WerSvc",
        display_name: "Windows Error Reporting",
        description: "Envia relatórios de falhas em segundo plano.",
        default_start: 3,
    },
    ServiceDef {
        name: "Spooler",
        display_name: "Print Spooler",
        description: "Fila de impressão. Só desativar se nunca imprimes.",
        default_start: 2,
    },
    ServiceDef {
        name: "Fax",
        display_name: "Fax",
        description: "Suporte legado de fax.",
        default_start: 3,
    },
    ServiceDef {
        name: "MapsBroker",
        display_name: "Downloaded Maps Manager",
        description: "Serve dados de mapas offline.",
        default_start: 2,
    },
    ServiceDef {
        name: "RemoteRegistry",
        display_name: "Remote Registry",
        description: "Permite editar o registo remotamente. Desnecessário num PC de gaming.",
        default_start: 3,
    },
    ServiceDef {
        name: "WMPNetworkSvc",
        display_name: "Windows Media Player Network Sharing",
        description: "Partilha bibliotecas de multimédia pela rede.",
        default_start: 3,
    },
    ServiceDef {
        name: "TabletInputService",
        display_name: "Touch Keyboard and Handwriting",
        description: "Input para ecrãs táteis e canetas. Desativa se usas teclado e rato.",
        default_start: 3,
    },
];

pub struct ServiceManager;

impl ServiceManager {
    pub fn new() -> Self {
        Self
    }

    fn open(&self, name: &str) -> Result<RegKey, String> {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(
                format!("SYSTEM\\CurrentControlSet\\Services\\{}", name),
                KEY_READ | KEY_WRITE,
            )
            .map_err(|e| friendly_io(&format!("Falha ao abrir o serviço {}", name), &e))
    }

    fn read_start(&self, name: &str) -> Option<u32> {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(
                format!("SYSTEM\\CurrentControlSet\\Services\\{}", name),
                KEY_READ,
            )
            .ok()
            .and_then(|k| k.get_value::<u32, _>("Start").ok())
    }

    /// True quando o serviço existe nesta instalação do Windows.
    pub fn exists(&self, name: &str) -> bool {
        RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey_with_flags(
                format!("SYSTEM\\CurrentControlSet\\Services\\{}", name),
                KEY_READ,
            )
            .is_ok()
    }

    pub fn is_disabled(&self, name: &str) -> bool {
        self.read_start(name) == Some(4)
    }

    pub fn set_service_state(
        &self,
        name: &str,
        disable: bool,
        default_start: u32,
    ) -> Result<(), String> {
        let key = self.open(name)?;
        let value = if disable { 4u32 } else { default_start };
        key.set_value("Start", &value)
            .map_err(|e| friendly_io(&format!("Falha ao alterar o serviço {}", name), &e))
    }

    pub fn disable(&self) -> Result<Vec<String>, String> {
        let mut disabled = Vec::new();
        for def in SERVICES {
            self.set_service_state(def.name, true, def.default_start)?;
            disabled.push(def.name.to_string());
        }
        Ok(disabled)
    }

    pub fn enable(&self) -> Result<Vec<String>, String> {
        let mut enabled = Vec::new();
        for def in SERVICES {
            self.set_service_state(def.name, false, def.default_start)?;
            enabled.push(def.name.to_string());
        }
        Ok(enabled)
    }

    pub fn toggle(&self, disable: bool) -> Result<Vec<String>, String> {
        let mut changes = Vec::new();
        for def in SERVICES {
            if !self.exists(def.name) {
                continue;
            }
            if disable != self.is_disabled(def.name) {
                self.set_service_state(def.name, disable, def.default_start)?;
                changes.push(def.name.to_string());
            }
        }
        Ok(changes)
    }

    pub fn status(&self) -> Vec<(String, bool)> {
        SERVICES
            .iter()
            .map(|def| (def.name.to_string(), self.is_disabled(def.name)))
            .collect()
    }

    pub fn toggle_service(&self, name: &str, disable: bool) -> Result<bool, String> {
        let def = SERVICES
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| format!("Serviço '{}' não encontrado", name))?;

        // Serviços ausentes nesta edição do Windows são ignorados sem erro.
        if !self.exists(name) {
            return Ok(disable);
        }

        if disable != self.is_disabled(name) {
            self.set_service_state(name, disable, def.default_start)?;
        }

        Ok(disable)
    }
}
