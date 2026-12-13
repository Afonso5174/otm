use std::path::Path;
use std::process::Command;

use winreg::enums::*;
use winreg::RegKey;

use super::friendly_io;
use super::service_manager::{ServiceManager, SERVICES};
use crate::models::OptimizationInfo;

struct OptDef {
    id: &'static str,
    name: &'static str,
    description: &'static str,
    category: &'static str,
    risk: &'static str,
    requires_restart: bool,
}

const OPT_DEFS: &[OptDef] = &[
    // ---------- CPU ----------
    OptDef {
        id: "cpu_power_plan",
        name: "High Performance Power Plan",
        description: "Muda o Windows para o plano de energia de Alto Desempenho, mantendo a CPU responsiva sob carga.",
        category: "cpu",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "cpu_priority_separation",
        name: "Foreground CPU Priority Boost",
        description: "Win32PrioritySeparation = 38: quanta curtos e fixos que favorecem a janela do jogo.",
        category: "cpu",
        risk: "moderate",
        requires_restart: true,
    },
    OptDef {
        id: "cpu_power_throttling_off",
        name: "Disable Power Throttling",
        description: "Impede o Windows de limitar processos com EcoQoS, mantendo o jogo a plena velocidade.",
        category: "cpu",
        risk: "moderate",
        requires_restart: true,
    },
    OptDef {
        id: "cpu_timer_resolution",
        name: "Global Timer Resolution Requests",
        description: "Permite pedidos de timer de alta resolução em todo o sistema (Windows 11 22H2+).",
        category: "cpu",
        risk: "advanced",
        requires_restart: true,
    },
    OptDef {
        id: "cpu_min_processor_state",
        name: "Keep CPU at Max Clocks",
        description: "Define o estado mínimo do processador em 100% para evitar atrasos de rampa de frequência.",
        category: "cpu",
        risk: "moderate",
        requires_restart: false,
    },
    OptDef {
        id: "cpu_boost_mode",
        name: "Aggressive CPU Boost",
        description: "Força o modo de boost agressivo do processador (PERFBOOSTMODE = 2).",
        category: "cpu",
        risk: "moderate",
        requires_restart: false,
    },
    OptDef {
        id: "cpu_core_parking_off",
        name: "Disable CPU Core Parking",
        description: "Mantém todos os cores desbloqueados (CPMINCORES = 100%), evitando atrasos ao acordar cores parados.",
        category: "cpu",
        risk: "moderate",
        requires_restart: false,
    },
    OptDef {
        id: "cpu_distribute_timers",
        name: "Spread Kernel Timers",
        description: "Distribui os DPCs do timer do kernel pelos cores, reduzindo picos de stutter ligados ao timer.",
        category: "cpu",
        risk: "moderate",
        requires_restart: true,
    },
    OptDef {
        id: "cpu_idle_states_off",
        name: "Disable CPU Idle States",
        description: "Impede o CPU de entrar em C-states (IDLEDISABLE = 1), mantendo a latência de resposta constante. Aumenta consumo/calor.",
        category: "cpu",
        risk: "advanced",
        requires_restart: false,
    },
    // ---------- GPU ----------
    OptDef {
        id: "gpu_hardware_scheduling",
        name: "Hardware-Accelerated GPU Scheduling",
        description: "Entrega o agendamento da GPU ao driver, reduzindo a latência de frame.",
        category: "gpu",
        risk: "moderate",
        requires_restart: true,
    },
    OptDef {
        id: "gpu_game_dvr_off",
        name: "Disable Game DVR Recording",
        description: "Desliga a gravação de gameplay em segundo plano que consome frames.",
        category: "gpu",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "gpu_fullscreen_optimizations_off",
        name: "Disable Fullscreen Optimizations",
        description: "Força fullscreen exclusivo real para menor latência (alguns jogos antigos).",
        category: "gpu",
        risk: "moderate",
        requires_restart: false,
    },
    OptDef {
        id: "gpu_mpo_off",
        name: "Disable Multiplane Overlays (MPO)",
        description: "Correção conhecida para flicker e stutter em alguns drivers de GPU.",
        category: "gpu",
        risk: "advanced",
        requires_restart: true,
    },
    OptDef {
        id: "gpu_pcie_aspm_off",
        name: "Disable PCIe Link Power Saving",
        description: "Desativa o ASPM (Active State Power Management) no PCIe, mantendo a ligação GPU/CPU a plena velocidade.",
        category: "gpu",
        risk: "moderate",
        requires_restart: false,
    },
    OptDef {
        id: "gpu_preemption_off",
        name: "Disable GPU Scheduler Preemption",
        description: "Reduz a preempção do escalonador gráfico para frame pacing mais estável. Em alguns drivers pode causar hangs.",
        category: "gpu",
        risk: "advanced",
        requires_restart: true,
    },
    // ---------- Windows ----------
    OptDef {
        id: "win_game_mode",
        name: "Windows Game Mode",
        description: "Ativa o Game Mode para priorizar o jogo e reduzir interrupções do sistema.",
        category: "windows",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "win_game_bar_off",
        name: "Disable Xbox Game Bar",
        description: "Desativa o painel da Game Bar e as dicas de arranque que capturam atalhos.",
        category: "windows",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "win_animations_off",
        name: "Disable Window Animations",
        description: "Coloca os efeitos visuais em 'melhor desempenho', libertando GPU/CPU para o jogo.",
        category: "windows",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "win_transparency_off",
        name: "Disable Transparency Effects",
        description: "Remove o blur/transparência do Windows, poupando composição gráfica.",
        category: "windows",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "win_telemetry_off",
        name: "Disable Windows Telemetry",
        description: "Bloqueia o envio de dados de diagnóstico através de política de grupo.",
        category: "windows",
        risk: "safe",
        requires_restart: true,
    },
    OptDef {
        id: "win_fast_startup_off",
        name: "Disable Fast Startup",
        description: "O Fast Startup guarda estado do kernel e pode causar problemas de drivers. Desligar garante arranque limpo.",
        category: "windows",
        risk: "moderate",
        requires_restart: true,
    },
    OptDef {
        id: "win_hibernation_off",
        name: "Disable Hibernation",
        description: "Remove o hiberfil.sys e a suspensão híbrida, libertando espaço em disco.",
        category: "windows",
        risk: "advanced",
        requires_restart: true,
    },
    OptDef {
        id: "win_mouse_accel_off",
        name: "Disable Mouse Acceleration",
        description: "Remove a aceleração do ponteiro para maior consistência em shooters.",
        category: "windows",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "win_sticky_keys_off",
        name: "Disable Sticky/Filter Keys Hotkeys",
        description: "Evita que Shift pressionado várias vezes abra o diálogo de teclas presas a meio do jogo.",
        category: "windows",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "win_widgets_off",
        name: "Disable Widgets Panel",
        description: "Remove o painel de widgets da barra de tarefas por política, cortando processos e tráfego em segundo plano.",
        category: "windows",
        risk: "safe",
        requires_restart: true,
    },
    OptDef {
        id: "win_search_suggestions_off",
        name: "Disable Search Web Suggestions",
        description: "Desliga as sugestões/Bing na pesquisa do Windows, reduzindo chamadas de rede e CPU em background.",
        category: "windows",
        risk: "safe",
        requires_restart: false,
    },
    OptDef {
        id: "win_background_apps_off",
        name: "Disable Background Apps",
        description: "Impede apps da Store de correr em segundo plano, libertando CPU, RAM e I/O durante o jogo.",
        category: "windows",
        risk: "moderate",
        requires_restart: false,
    },
    OptDef {
        id: "win_tips_off",
        name: "Disable Tips & Suggestions",
        description: "Desativa dicas, sugestões e conteúdo promocional do Windows que descarregam e correm em background.",
        category: "windows",
        risk: "safe",
        requires_restart: false,
    },
    // ---------- Network ----------
    OptDef {
        id: "net_tcp_nodelay",
        name: "TCP No Delay (Nagle Off)",
        description: "Desativa o algoritmo de Nagle em todas as interfaces para reduzir latência de pacotes.",
        category: "network",
        risk: "moderate",
        requires_restart: true,
    },
    OptDef {
        id: "net_tcp_ack_frequency",
        name: "TCP ACK Frequency",
        description: "Aumenta a frequência de ACKs TCP, reduzindo jitter em jogos online.",
        category: "network",
        risk: "moderate",
        requires_restart: true,
    },
    OptDef {
        id: "net_network_throttling_off",
        name: "Disable Network Throttling",
        description: "Remove o limite de pacotes por segundo do perfil multimédia do Windows.",
        category: "network",
        risk: "safe",
        requires_restart: true,
    },
    OptDef {
        id: "net_system_responsiveness",
        name: "Prioritise Game Multimedia Tasks",
        description: "SystemResponsiveness = 0 reserva mais CPU para tarefas multimédia/jogos.",
        category: "network",
        risk: "moderate",
        requires_restart: true,
    },
    OptDef {
        id: "net_wifi_power_saving_off",
        name: "Disable Wi-Fi Power Saving",
        description: "Força o adaptador wireless em modo de máximo desempenho, reduzindo latência e picos de ping.",
        category: "network",
        risk: "moderate",
        requires_restart: false,
    },
];

const PRIORITY_PATH: &str = r"SYSTEM\CurrentControlSet\Control\PriorityControl";
const POWER_PATH: &str = r"SYSTEM\CurrentControlSet\Control\Power";
const POWER_THROTTLING_PATH: &str = r"SYSTEM\CurrentControlSet\Control\Power\PowerThrottling";
const KERNEL_PATH: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\kernel";
const SESSION_POWER_PATH: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager\Power";
const GRAPHICS_PATH: &str = r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers";
const DWM_PATH: &str = r"SOFTWARE\Microsoft\Windows\Dwm";
const GAMECONFIG_PATH: &str = r"System\GameConfigStore";
const GAMEDVR_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\GameDVR";
const GAMEBAR_PATH: &str = r"Software\Microsoft\GameBar";
const VISUAL_EFFECTS_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\Explorer\VisualEffects";
const PERSONALIZE_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize";
const SEARCH_PATH: &str = r"Software\Microsoft\Windows\CurrentVersion\Search";
const BACKGROUND_APPS_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\BackgroundAccessApplications";
const CONTENT_DELIVERY_PATH: &str =
    r"Software\Microsoft\Windows\CurrentVersion\ContentDeliveryManager";
const GPU_SCHEDULER_PATH: &str = r"SYSTEM\CurrentControlSet\Control\GraphicsDrivers\Scheduler";
const DATACOLLECTION_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\DataCollection";
const WIDGETS_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Dsh";
const GAMEDVR_POLICY: &str = r"SOFTWARE\Policies\Microsoft\Windows\GameDVR";
const MOUSE_PATH: &str = r"Control Panel\Mouse";
const STICKY_KEYS_PATH: &str = r"Control Panel\Accessibility\StickyKeys";
const FILTER_KEYS_PATH: &str = r"Control Panel\Accessibility\Keyboard Response";
const MEDIA_PATH: &str =
    r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Multimedia\SystemProfile";
const TCP_INTERFACES_PATH: &str = r"SYSTEM\CurrentControlSet\Services\Tcpip\Parameters\Interfaces";
const APPCOMPAT_LAYERS_PATH: &str =
    r"Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers";
const GPU_PREFERENCES_PATH: &str = r"Software\Microsoft\DirectX\UserGpuPreferences";

const HIGH_PERFORMANCE_GUID: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
const ULTIMATE_PERFORMANCE_GUID: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";

// ---------------------------------------------------------------------------
// Helpers de registo
// ---------------------------------------------------------------------------

fn read_u32(root: &RegKey, path: &str, name: &str) -> Option<u32> {
    root.open_subkey_with_flags(path, KEY_READ)
        .ok()
        .and_then(|k| k.get_value::<u32, _>(name).ok())
}

fn read_string(root: &RegKey, path: &str, name: &str) -> Option<String> {
    root.open_subkey_with_flags(path, KEY_READ)
        .ok()
        .and_then(|k| k.get_value::<String, _>(name).ok())
}

fn open_for_write(root: &RegKey, path: &str) -> Result<RegKey, String> {
    // Pedir apenas KEY_SET_VALUE evita falhas em chaves protegidas cujo ACL
    // não concede KEY_ALL_ACCESS (o que `create_subkey` exige).
    if let Ok(key) = root.open_subkey_with_flags(path, KEY_SET_VALUE) {
        return Ok(key);
    }

    root.create_subkey(path)
        .map(|(key, _)| key)
        .map_err(|e| friendly_io(&format!("Não foi possível abrir {}", path), &e))
}

fn write_u32(root: &RegKey, path: &str, name: &str, value: u32) -> Result<(), String> {
    let key = open_for_write(root, path)?;
    key.set_value(name, &value)
        .map_err(|e| friendly_io(&format!("Falha ao definir {}", name), &e))
}

fn write_string(root: &RegKey, path: &str, name: &str, value: &str) -> Result<(), String> {
    let key = open_for_write(root, path)?;
    key.set_value(name, &value.to_string())
        .map_err(|e| friendly_io(&format!("Falha ao definir {}", name), &e))
}

fn delete_value(root: &RegKey, path: &str, name: &str) {
    if let Ok(key) = root.open_subkey_with_flags(path, KEY_SET_VALUE) {
        let _ = key.delete_value(name);
    }
}

// ---------------------------------------------------------------------------
// Helpers powercfg
// ---------------------------------------------------------------------------

fn run_powercfg(args: &[&str]) -> Result<String, String> {
    let output = Command::new("powercfg")
        .args(args)
        .output()
        .map_err(|e| format!("Falha ao executar powercfg: {}", e))?;

    if output.status.success() {
        Ok(String::from_utf8_lossy(&output.stdout).to_string())
    } else {
        let err = String::from_utf8_lossy(&output.stderr).trim().to_string();
        Err(format!("powercfg falhou: {}", err))
    }
}

fn set_power_value(setting: &str, ac: u32, dc: u32) -> Result<(), String> {
    set_power_setting(SUB_PROCESSOR_GUID, setting, ac, dc)
}

fn set_power_setting(subgroup: &str, setting: &str, ac: u32, dc: u32) -> Result<(), String> {
    let ac_str = ac.to_string();
    let dc_str = dc.to_string();
    run_powercfg(&[
        "-setacvalueindex",
        "SCHEME_CURRENT",
        subgroup,
        setting,
        &ac_str,
    ])?;
    run_powercfg(&[
        "-setdcvalueindex",
        "SCHEME_CURRENT",
        subgroup,
        setting,
        &dc_str,
    ])?;
    run_powercfg(&["-setactive", "SCHEME_CURRENT"])?;
    Ok(())
}

const ACTIVE_SCHEME_PATH: &str = r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes";
const SUB_PROCESSOR_GUID: &str = "54533251-82be-4824-96c1-47b60b740d00";
const PROCTHROTTLEMIN_GUID: &str = "893dee8e-2bef-41e0-89c6-b55d0929964c";
const PERFBOOSTMODE_GUID: &str = "be337238-0d82-4146-a960-4f3749d470c7";
const CORE_PARKING_GUID: &str = "0cc5b647-c1df-4637-891a-dec35c318583";
const IDLE_DISABLE_GUID: &str = "5d76a2ca-e8c0-402f-a133-2158492d58ad";
const SUB_PCIEXPRESS_GUID: &str = "501a4d13-42af-4429-9fd1-a8218c268e20";
const PCIEXPRESS_ASPM_GUID: &str = "ee12f906-d277-404b-b6da-e5fa1a576df5";
const SUB_WIRELESS_GUID: &str = "19cbb8fa-5279-450e-9fac-8a3d5fedd0c1";
const WIRELESS_POWER_MODE_GUID: &str = "12bbebe6-58d6-4636-95bb-3217ef867c1a";

/// GUID do plano de energia ativo, lido do registo (evita lançar `powercfg` a cada leitura).
fn active_power_scheme() -> Option<String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    read_string(&hklm, ACTIVE_SCHEME_PATH, "ActivePowerScheme").map(|s| s.to_ascii_lowercase())
}

fn setting_guid(setting: &str) -> Option<&'static str> {
    match setting {
        "PROCTHROTTLEMIN" => Some(PROCTHROTTLEMIN_GUID),
        "PERFBOOSTMODE" => Some(PERFBOOSTMODE_GUID),
        _ => None,
    }
}

/// Lê o índice AC da definição de energia diretamente do registo.
fn setting_index_from_registry(setting: &str) -> Option<u32> {
    let setting_guid = setting_guid(setting)?;
    let scheme = active_power_scheme()?;
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let path = format!(
        r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\{}\{}\{}",
        scheme, SUB_PROCESSOR_GUID, setting_guid
    );
    read_u32(&hklm, &path, "ACSettingIndex")
}

fn power_value_is(setting: &str, expected: u32) -> bool {
    if let Some(value) = setting_index_from_registry(setting) {
        return value == expected;
    }

    // Fallback para sistemas onde o valor ainda não está materializado no registo.
    let expected_hex = format!("0x{:08x}", expected);
    match run_powercfg(&["-query", "SCHEME_CURRENT", "SUB_PROCESSOR", setting]) {
        Ok(out) => out.to_ascii_lowercase().contains(&expected_hex),
        Err(_) => false,
    }
}

/// Verifica uma definição de energia de qualquer subgrupo (processor, pcie, wireless...).
fn power_setting_is(subgroup: &str, setting: &str, expected: u32) -> bool {
    if let Some(scheme) = active_power_scheme() {
        let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
        let path = format!(
            r"SYSTEM\CurrentControlSet\Control\Power\User\PowerSchemes\{}\{}\{}",
            scheme, subgroup, setting
        );
        if let Some(value) = read_u32(&hklm, &path, "ACSettingIndex") {
            return value == expected;
        }
    }

    let expected_hex = format!("0x{:08x}", expected);
    match run_powercfg(&["-query", "SCHEME_CURRENT", subgroup, setting]) {
        Ok(out) => out.to_ascii_lowercase().contains(&expected_hex),
        Err(_) => false,
    }
}

// ---------------------------------------------------------------------------
// Helpers de rede
// ---------------------------------------------------------------------------

fn set_tcp_interface_value(name: &str, value: u32) -> Result<(), String> {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let base = hklm
        .open_subkey_with_flags(TCP_INTERFACES_PATH, KEY_READ)
        .map_err(|e| friendly_io("Não foi possível abrir as interfaces TCP", &e))?;

    let mut changed = 0;
    for sub in base.enum_keys().flatten() {
        if let Ok(key) = base.open_subkey_with_flags(&sub, KEY_READ | KEY_WRITE) {
            if key.set_value(name, &value).is_ok() {
                changed += 1;
            }
        }
    }

    if changed == 0 {
        Err("Nenhuma interface de rede encontrada.".to_string())
    } else {
        Ok(())
    }
}

fn tcp_interface_value_is(name: &str, value: u32) -> bool {
    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let Ok(base) = hklm.open_subkey_with_flags(TCP_INTERFACES_PATH, KEY_READ) else {
        return false;
    };

    let mut checked = 0;
    for sub in base.enum_keys().flatten() {
        if let Ok(key) = base.open_subkey_with_flags(&sub, KEY_READ) {
            let current: Option<u32> = key.get_value(name).ok();
            if current.is_some() {
                checked += 1;
                if current != Some(value) {
                    return false;
                }
            }
        }
    }

    checked > 0
}

// ---------------------------------------------------------------------------
// Catálogo
// ---------------------------------------------------------------------------

fn all_ids() -> Vec<(String, &'static str)> {
    let mut ids: Vec<(String, &'static str)> = OPT_DEFS
        .iter()
        .map(|d| (d.id.to_string(), d.category))
        .collect();
    let manager = ServiceManager::new();
    for svc in SERVICES {
        // Serviços ausentes nesta edição do Windows não entram nos grupos.
        if manager.exists(svc.name) {
            ids.push((format!("svc_{}", svc.name), "services"));
        }
    }
    ids
}

pub fn catalog() -> Vec<OptimizationInfo> {
    let mut out = Vec::new();

    for def in OPT_DEFS {
        out.push(OptimizationInfo {
            id: def.id.to_string(),
            name: def.name.to_string(),
            description: def.description.to_string(),
            category: def.category.to_string(),
            risk: def.risk.to_string(),
            requires_restart: def.requires_restart,
            applied: is_applied(def.id),
            supported: true,
        });
    }

    let manager = ServiceManager::new();
    for svc in SERVICES {
        out.push(OptimizationInfo {
            id: format!("svc_{}", svc.name),
            name: svc.display_name.to_string(),
            description: format!("{} Requer reinício para aplicar.", svc.description),
            category: "services".to_string(),
            risk: if svc.name == "Spooler" || svc.name == "Fax" {
                "advanced"
            } else {
                "safe"
            }
            .to_string(),
            requires_restart: false,
            applied: manager.is_disabled(svc.name),
            supported: manager.exists(svc.name),
        });
    }

    out
}

// ---------------------------------------------------------------------------
// Estado
// ---------------------------------------------------------------------------

pub fn is_applied(id: &str) -> bool {
    if let Some(name) = id.strip_prefix("svc_") {
        return ServiceManager::new().is_disabled(name);
    }

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    match id {
        "cpu_power_plan" => {
            let scheme = active_power_scheme().unwrap_or_else(|| {
                run_powercfg(&["/getactivescheme"])
                    .unwrap_or_default()
                    .to_ascii_lowercase()
            });
            scheme.contains(HIGH_PERFORMANCE_GUID) || scheme.contains(ULTIMATE_PERFORMANCE_GUID)
        }
        "cpu_priority_separation" => {
            read_u32(&hklm, PRIORITY_PATH, "Win32PrioritySeparation") == Some(38)
        }
        "cpu_power_throttling_off" => {
            read_u32(&hklm, POWER_THROTTLING_PATH, "PowerThrottlingOff") == Some(1)
        }
        "cpu_timer_resolution" => {
            read_u32(&hklm, KERNEL_PATH, "GlobalTimerResolutionRequests") == Some(1)
        }
        "cpu_min_processor_state" => power_value_is("PROCTHROTTLEMIN", 100),
        "cpu_boost_mode" => power_value_is("PERFBOOSTMODE", 2),
        "cpu_core_parking_off" => power_setting_is(SUB_PROCESSOR_GUID, CORE_PARKING_GUID, 100),
        "cpu_distribute_timers" => read_u32(&hklm, KERNEL_PATH, "DistributeTimers") == Some(1),
        "cpu_idle_states_off" => power_setting_is(SUB_PROCESSOR_GUID, IDLE_DISABLE_GUID, 1),

        "gpu_hardware_scheduling" => read_u32(&hklm, GRAPHICS_PATH, "HwSchMode") == Some(2),
        "gpu_game_dvr_off" => {
            read_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_Enabled") == Some(0)
                && read_u32(&hkcu, GAMEDVR_PATH, "AppCaptureEnabled") == Some(0)
        }
        "gpu_fullscreen_optimizations_off" => {
            read_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_FSEBehaviorMode") == Some(2)
                && read_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_HonorUserFSEBehaviorMode") == Some(1)
                && read_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_DXGIHonorFSEWindowsCompatible")
                    == Some(1)
        }
        "gpu_mpo_off" => read_u32(&hklm, DWM_PATH, "OverlayTestMode") == Some(5),
        "gpu_pcie_aspm_off" => power_setting_is(SUB_PCIEXPRESS_GUID, PCIEXPRESS_ASPM_GUID, 0),
        "gpu_preemption_off" => read_u32(&hklm, GPU_SCHEDULER_PATH, "EnablePreemption") == Some(0),

        "win_game_mode" => {
            read_u32(&hkcu, GAMEBAR_PATH, "AutoGameModeEnabled") == Some(1)
                && read_u32(&hkcu, GAMEBAR_PATH, "AllowAutoGameMode") == Some(1)
        }
        "win_game_bar_off" => {
            read_u32(&hkcu, GAMEBAR_PATH, "ShowStartupPanel") == Some(0)
                && read_u32(&hkcu, GAMEBAR_PATH, "UseNexusForGameBarEnabled") == Some(0)
        }
        "win_animations_off" => {
            read_u32(&hkcu, VISUAL_EFFECTS_PATH, "VisualFXSetting") == Some(2)
        }
        "win_transparency_off" => {
            read_u32(&hkcu, PERSONALIZE_PATH, "EnableTransparency") == Some(0)
        }
        "win_telemetry_off" => {
            read_u32(&hklm, DATACOLLECTION_POLICY, "AllowTelemetry") == Some(0)
        }
        "win_fast_startup_off" => read_u32(&hklm, SESSION_POWER_PATH, "HiberbootEnabled") == Some(0),
        "win_hibernation_off" => read_u32(&hklm, POWER_PATH, "HibernateEnabled") == Some(0),
        "win_mouse_accel_off" => read_string(&hkcu, MOUSE_PATH, "MouseSpeed").as_deref() == Some("0"),
        "win_sticky_keys_off" => {
            read_string(&hkcu, STICKY_KEYS_PATH, "Flags").as_deref() == Some("506")
        }
        "win_widgets_off" => read_u32(&hklm, WIDGETS_POLICY, "AllowNewsAndInterests") == Some(0),
        "win_search_suggestions_off" => {
            read_u32(&hkcu, SEARCH_PATH, "BingSearchEnabled") == Some(0)
                && read_u32(&hkcu, SEARCH_PATH, "CortanaConsent") == Some(0)
        }
        "win_background_apps_off" => {
            read_u32(&hkcu, BACKGROUND_APPS_PATH, "GlobalUserDisabled") == Some(1)
        }
        "win_tips_off" => {
            read_u32(&hkcu, CONTENT_DELIVERY_PATH, "SoftLandingEnabled") == Some(0)
                && read_u32(&hkcu, CONTENT_DELIVERY_PATH, "SubscribedContent-338389Enabled")
                    == Some(0)
                && read_u32(&hkcu, CONTENT_DELIVERY_PATH, "SystemPaneSuggestionsEnabled") == Some(0)
        }

        "net_tcp_nodelay" => tcp_interface_value_is("TCPNoDelay", 1),
        "net_tcp_ack_frequency" => tcp_interface_value_is("TcpAckFrequency", 1),
        "net_network_throttling_off" => {
            read_u32(&hklm, MEDIA_PATH, "NetworkThrottlingIndex") == Some(0xFFFF_FFFF)
        }
        "net_system_responsiveness" => read_u32(&hklm, MEDIA_PATH, "SystemResponsiveness") == Some(0),
        "net_wifi_power_saving_off" => {
            power_setting_is(SUB_WIRELESS_GUID, WIRELESS_POWER_MODE_GUID, 0)
        }

        _ => false,
    }
}

// ---------------------------------------------------------------------------
// Aplicar / reverter
// ---------------------------------------------------------------------------

fn apply_service(name: &str, disable: bool) -> Result<String, String> {
    let def = SERVICES
        .iter()
        .find(|s| s.name == name)
        .ok_or_else(|| format!("Serviço '{}' desconhecido.", name))?;

    let manager = ServiceManager::new();
    if !manager.exists(name) {
        return Ok(format!(
            "{} não existe nesta versão do Windows; ignorado.",
            def.display_name
        ));
    }

    manager.set_service_state(name, disable, def.default_start)?;

    let action = if disable { "desativado" } else { "reativado" };
    Ok(format!(
        "{} {} (aplica-se no próximo reinício).",
        def.display_name, action
    ))
}

pub fn apply(id: &str) -> Result<String, String> {
    if let Some(name) = id.strip_prefix("svc_") {
        return apply_service(name, true);
    }

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    match id {
        "cpu_power_plan" => {
            run_powercfg(&["/setactive", "SCHEME_MIN"])?;
            Ok("Plano de energia de Alto Desempenho ativado.".to_string())
        }
        "cpu_priority_separation" => {
            write_u32(&hklm, PRIORITY_PATH, "Win32PrioritySeparation", 38)?;
            Ok("Prioridade de CPU para a janela ativa otimizada.".to_string())
        }
        "cpu_power_throttling_off" => {
            write_u32(&hklm, POWER_THROTTLING_PATH, "PowerThrottlingOff", 1)?;
            Ok("Power Throttling desativado.".to_string())
        }
        "cpu_timer_resolution" => {
            write_u32(&hklm, KERNEL_PATH, "GlobalTimerResolutionRequests", 1)?;
            Ok("Timer de alta resolução global ativado.".to_string())
        }
        "cpu_min_processor_state" => {
            set_power_value("PROCTHROTTLEMIN", 100, 100)?;
            Ok("Estado mínimo do CPU definido em 100%.".to_string())
        }
        "cpu_boost_mode" => {
            set_power_value("PERFBOOSTMODE", 2, 2)?;
            Ok("Modo de boost da CPU definido como agressivo.".to_string())
        }
        "cpu_core_parking_off" => {
            set_power_setting(SUB_PROCESSOR_GUID, CORE_PARKING_GUID, 100, 100)?;
            Ok("Core parking desativado: todos os cores ficam disponíveis.".to_string())
        }
        "cpu_distribute_timers" => {
            write_u32(&hklm, KERNEL_PATH, "DistributeTimers", 1)?;
            Ok("Timers do kernel distribuídos pelos cores (requer reinício).".to_string())
        }
        "cpu_idle_states_off" => {
            set_power_setting(SUB_PROCESSOR_GUID, IDLE_DISABLE_GUID, 1, 1)?;
            Ok("C-states desativados; CPU mantém latência de resposta constante.".to_string())
        }

        "gpu_hardware_scheduling" => {
            write_u32(&hklm, GRAPHICS_PATH, "HwSchMode", 2)?;
            Ok("Agendamento de GPU por hardware ativado (requer reinício).".to_string())
        }
        "gpu_game_dvr_off" => {
            write_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_Enabled", 0)?;
            write_u32(&hkcu, GAMEDVR_PATH, "AppCaptureEnabled", 0)?;
            let _ = write_u32(&hklm, GAMEDVR_POLICY, "AllowGameDVR", 0);
            Ok("Gravação Game DVR desativada.".to_string())
        }
        "gpu_fullscreen_optimizations_off" => {
            write_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_FSEBehaviorMode", 2)?;
            write_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_HonorUserFSEBehaviorMode", 1)?;
            write_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_DXGIHonorFSEWindowsCompatible", 1)?;
            Ok("Otimizações de fullscreen desativadas.".to_string())
        }
        "gpu_mpo_off" => {
            write_u32(&hklm, DWM_PATH, "OverlayTestMode", 5)?;
            Ok("Multiplane Overlays (MPO) desativados (requer reinício).".to_string())
        }
        "gpu_pcie_aspm_off" => {
            set_power_setting(SUB_PCIEXPRESS_GUID, PCIEXPRESS_ASPM_GUID, 0, 0)?;
            Ok("ASPM do PCIe desativado; ligação GPU/CPU a plena velocidade.".to_string())
        }
        "gpu_preemption_off" => {
            write_u32(&hklm, GPU_SCHEDULER_PATH, "EnablePreemption", 0)?;
            Ok("Preempção do escalonador GPU desativada (requer reinício).".to_string())
        }

        "win_game_mode" => {
            write_u32(&hkcu, GAMEBAR_PATH, "AutoGameModeEnabled", 1)?;
            write_u32(&hkcu, GAMEBAR_PATH, "AllowAutoGameMode", 1)?;
            Ok("Windows Game Mode ativado.".to_string())
        }
        "win_game_bar_off" => {
            write_u32(&hkcu, GAMEBAR_PATH, "ShowStartupPanel", 0)?;
            write_u32(&hkcu, GAMEBAR_PATH, "UseNexusForGameBarEnabled", 0)?;
            write_u32(&hkcu, GAMEBAR_PATH, "GamePanelStartupTipIndex", 3)?;
            Ok("Xbox Game Bar desativada.".to_string())
        }
        "win_animations_off" => {
            write_u32(&hkcu, VISUAL_EFFECTS_PATH, "VisualFXSetting", 2)?;
            Ok("Animações do Windows desativadas.".to_string())
        }
        "win_transparency_off" => {
            write_u32(&hkcu, PERSONALIZE_PATH, "EnableTransparency", 0)?;
            Ok("Efeitos de transparência desativados.".to_string())
        }
        "win_telemetry_off" => {
            write_u32(&hklm, DATACOLLECTION_POLICY, "AllowTelemetry", 0)?;
            Ok("Telemetria do Windows bloqueada.".to_string())
        }
        "win_fast_startup_off" => {
            write_u32(&hklm, SESSION_POWER_PATH, "HiberbootEnabled", 0)?;
            Ok("Fast Startup desativado.".to_string())
        }
        "win_hibernation_off" => {
            run_powercfg(&["/h", "off"])?;
            Ok("Hibernação desativada e hiberfil.sys removido.".to_string())
        }
        "win_mouse_accel_off" => {
            write_string(&hkcu, MOUSE_PATH, "MouseSpeed", "0")?;
            write_string(&hkcu, MOUSE_PATH, "MouseThreshold1", "0")?;
            write_string(&hkcu, MOUSE_PATH, "MouseThreshold2", "0")?;
            Ok("Aceleração do rato desativada.".to_string())
        }
        "win_sticky_keys_off" => {
            write_string(&hkcu, STICKY_KEYS_PATH, "Flags", "506")?;
            write_string(&hkcu, FILTER_KEYS_PATH, "Flags", "122")?;
            Ok("Atalhos de teclas presas/filtro desativados.".to_string())
        }
        "win_widgets_off" => {
            write_u32(&hklm, WIDGETS_POLICY, "AllowNewsAndInterests", 0)?;
            Ok("Painel de widgets desativado por política.".to_string())
        }
        "win_search_suggestions_off" => {
            write_u32(&hkcu, SEARCH_PATH, "BingSearchEnabled", 0)?;
            write_u32(&hkcu, SEARCH_PATH, "CortanaConsent", 0)?;
            Ok("Sugestões web da pesquisa desativadas.".to_string())
        }
        "win_background_apps_off" => {
            write_u32(&hkcu, BACKGROUND_APPS_PATH, "GlobalUserDisabled", 1)?;
            Ok("Apps em segundo plano desativadas.".to_string())
        }
        "win_tips_off" => {
            write_u32(&hkcu, CONTENT_DELIVERY_PATH, "SoftLandingEnabled", 0)?;
            write_u32(&hkcu, CONTENT_DELIVERY_PATH, "SubscribedContent-338389Enabled", 0)?;
            write_u32(&hkcu, CONTENT_DELIVERY_PATH, "SystemPaneSuggestionsEnabled", 0)?;
            Ok("Dicas e sugestões do Windows desativadas.".to_string())
        }

        "net_tcp_nodelay" => {
            set_tcp_interface_value("TCPNoDelay", 1)?;
            Ok("TCP No Delay aplicado a todas as interfaces.".to_string())
        }
        "net_tcp_ack_frequency" => {
            set_tcp_interface_value("TcpAckFrequency", 1)?;
            Ok("TCP ACK Frequency aplicado a todas as interfaces.".to_string())
        }
        "net_network_throttling_off" => {
            write_u32(&hklm, MEDIA_PATH, "NetworkThrottlingIndex", 0xFFFF_FFFF)?;
            Ok("Network Throttling desativado.".to_string())
        }
        "net_system_responsiveness" => {
            write_u32(&hklm, MEDIA_PATH, "SystemResponsiveness", 0)?;
            Ok("System Responsiveness otimizado para multimédia/jogos.".to_string())
        }
        "net_wifi_power_saving_off" => {
            set_power_setting(SUB_WIRELESS_GUID, WIRELESS_POWER_MODE_GUID, 0, 0)?;
            Ok("Poupança de energia do Wi-Fi desativada.".to_string())
        }

        _ => Err(format!("Otimização '{}' desconhecida.", id)),
    }
}

pub fn revert(id: &str) -> Result<String, String> {
    if let Some(name) = id.strip_prefix("svc_") {
        return apply_service(name, false);
    }

    let hklm = RegKey::predef(HKEY_LOCAL_MACHINE);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    match id {
        "cpu_power_plan" => {
            run_powercfg(&["/setactive", "SCHEME_BALANCED"])?;
            Ok("Plano de energia equilibrado restaurado.".to_string())
        }
        "cpu_priority_separation" => {
            write_u32(&hklm, PRIORITY_PATH, "Win32PrioritySeparation", 2)?;
            Ok("Prioridade de CPU restaurada ao valor padrão.".to_string())
        }
        "cpu_power_throttling_off" => {
            write_u32(&hklm, POWER_THROTTLING_PATH, "PowerThrottlingOff", 0)?;
            Ok("Power Throttling reativado.".to_string())
        }
        "cpu_timer_resolution" => {
            delete_value(&hklm, KERNEL_PATH, "GlobalTimerResolutionRequests");
            Ok("Timer de alta resolução global removido.".to_string())
        }
        "cpu_min_processor_state" => {
            set_power_value("PROCTHROTTLEMIN", 5, 5)?;
            Ok("Estado mínimo do CPU restaurado (5%).".to_string())
        }
        "cpu_boost_mode" => {
            set_power_value("PERFBOOSTMODE", 1, 1)?;
            Ok("Modo de boost da CPU restaurado.".to_string())
        }
        "cpu_core_parking_off" => {
            set_power_setting(SUB_PROCESSOR_GUID, CORE_PARKING_GUID, 0, 0)?;
            Ok("Core parking restaurado.".to_string())
        }
        "cpu_distribute_timers" => {
            delete_value(&hklm, KERNEL_PATH, "DistributeTimers");
            Ok("Distribuição de timers do kernel restaurada.".to_string())
        }
        "cpu_idle_states_off" => {
            set_power_setting(SUB_PROCESSOR_GUID, IDLE_DISABLE_GUID, 0, 0)?;
            Ok("C-states do CPU reativados.".to_string())
        }

        "gpu_hardware_scheduling" => {
            write_u32(&hklm, GRAPHICS_PATH, "HwSchMode", 1)?;
            Ok("Agendamento de GPU por hardware desativado.".to_string())
        }
        "gpu_game_dvr_off" => {
            write_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_Enabled", 1)?;
            write_u32(&hkcu, GAMEDVR_PATH, "AppCaptureEnabled", 1)?;
            delete_value(&hklm, GAMEDVR_POLICY, "AllowGameDVR");
            Ok("Gravação Game DVR reativada.".to_string())
        }
        "gpu_fullscreen_optimizations_off" => {
            write_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_FSEBehaviorMode", 0)?;
            write_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_HonorUserFSEBehaviorMode", 0)?;
            write_u32(&hkcu, GAMECONFIG_PATH, "GameDVR_DXGIHonorFSEWindowsCompatible", 0)?;
            Ok("Otimizações de fullscreen restauradas.".to_string())
        }
        "gpu_mpo_off" => {
            delete_value(&hklm, DWM_PATH, "OverlayTestMode");
            Ok("Multiplane Overlays (MPO) restaurados.".to_string())
        }
        "gpu_pcie_aspm_off" => {
            set_power_setting(SUB_PCIEXPRESS_GUID, PCIEXPRESS_ASPM_GUID, 2, 2)?;
            Ok("Poupança de energia do PCIe restaurada.".to_string())
        }
        "gpu_preemption_off" => {
            delete_value(&hklm, GPU_SCHEDULER_PATH, "EnablePreemption");
            Ok("Preempção do escalonador GPU restaurada.".to_string())
        }

        "win_game_mode" => {
            write_u32(&hkcu, GAMEBAR_PATH, "AutoGameModeEnabled", 0)?;
            write_u32(&hkcu, GAMEBAR_PATH, "AllowAutoGameMode", 0)?;
            Ok("Windows Game Mode desativado.".to_string())
        }
        "win_game_bar_off" => {
            write_u32(&hkcu, GAMEBAR_PATH, "ShowStartupPanel", 1)?;
            write_u32(&hkcu, GAMEBAR_PATH, "UseNexusForGameBarEnabled", 1)?;
            Ok("Xbox Game Bar reativada.".to_string())
        }
        "win_animations_off" => {
            write_u32(&hkcu, VISUAL_EFFECTS_PATH, "VisualFXSetting", 0)?;
            Ok("Animações do Windows restauradas.".to_string())
        }
        "win_transparency_off" => {
            write_u32(&hkcu, PERSONALIZE_PATH, "EnableTransparency", 1)?;
            Ok("Efeitos de transparência reativados.".to_string())
        }
        "win_telemetry_off" => {
            delete_value(&hklm, DATACOLLECTION_POLICY, "AllowTelemetry");
            Ok("Telemetria do Windows reativada.".to_string())
        }
        "win_fast_startup_off" => {
            write_u32(&hklm, SESSION_POWER_PATH, "HiberbootEnabled", 1)?;
            Ok("Fast Startup reativado.".to_string())
        }
        "win_hibernation_off" => {
            run_powercfg(&["/h", "on"])?;
            Ok("Hibernação reativada.".to_string())
        }
        "win_mouse_accel_off" => {
            write_string(&hkcu, MOUSE_PATH, "MouseSpeed", "1")?;
            write_string(&hkcu, MOUSE_PATH, "MouseThreshold1", "6")?;
            write_string(&hkcu, MOUSE_PATH, "MouseThreshold2", "10")?;
            Ok("Aceleração do rato restaurada.".to_string())
        }
        "win_sticky_keys_off" => {
            write_string(&hkcu, STICKY_KEYS_PATH, "Flags", "510")?;
            write_string(&hkcu, FILTER_KEYS_PATH, "Flags", "126")?;
            Ok("Atalhos de teclas presas/filtro restaurados.".to_string())
        }
        "win_widgets_off" => {
            delete_value(&hklm, WIDGETS_POLICY, "AllowNewsAndInterests");
            Ok("Painel de widgets reativado.".to_string())
        }
        "win_search_suggestions_off" => {
            write_u32(&hkcu, SEARCH_PATH, "BingSearchEnabled", 1)?;
            write_u32(&hkcu, SEARCH_PATH, "CortanaConsent", 1)?;
            Ok("Sugestões web da pesquisa reativadas.".to_string())
        }
        "win_background_apps_off" => {
            write_u32(&hkcu, BACKGROUND_APPS_PATH, "GlobalUserDisabled", 0)?;
            Ok("Apps em segundo plano reativadas.".to_string())
        }
        "win_tips_off" => {
            write_u32(&hkcu, CONTENT_DELIVERY_PATH, "SoftLandingEnabled", 1)?;
            write_u32(&hkcu, CONTENT_DELIVERY_PATH, "SubscribedContent-338389Enabled", 1)?;
            write_u32(&hkcu, CONTENT_DELIVERY_PATH, "SystemPaneSuggestionsEnabled", 1)?;
            Ok("Dicas e sugestões do Windows reativadas.".to_string())
        }

        "net_tcp_nodelay" => {
            set_tcp_interface_value("TCPNoDelay", 0)?;
            Ok("TCP No Delay removido das interfaces.".to_string())
        }
        "net_tcp_ack_frequency" => {
            set_tcp_interface_value("TcpAckFrequency", 0)?;
            Ok("TCP ACK Frequency removido das interfaces.".to_string())
        }
        "net_network_throttling_off" => {
            write_u32(&hklm, MEDIA_PATH, "NetworkThrottlingIndex", 10)?;
            Ok("Network Throttling restaurado ao padrão.".to_string())
        }
        "net_system_responsiveness" => {
            write_u32(&hklm, MEDIA_PATH, "SystemResponsiveness", 20)?;
            Ok("System Responsiveness restaurado ao padrão.".to_string())
        }
        "net_wifi_power_saving_off" => {
            set_power_setting(SUB_WIRELESS_GUID, WIRELESS_POWER_MODE_GUID, 1, 1)?;
            Ok("Poupança de energia do Wi-Fi restaurada.".to_string())
        }

        _ => Err(format!("Otimização '{}' desconhecida.", id)),
    }
}

// ---------------------------------------------------------------------------
// Grupos
// ---------------------------------------------------------------------------

fn run_group(category: &str, enable: bool) -> Result<String, String> {
    let ids: Vec<String> = all_ids()
        .into_iter()
        .filter(|(_, cat)| category == "all" || *cat == category)
        .map(|(id, _)| id)
        .collect();

    if ids.is_empty() {
        return Err(format!("Categoria '{}' não encontrada.", category));
    }

    let mut ok = 0usize;
    let mut failures: Vec<String> = Vec::new();

    for id in &ids {
        let result = if enable { apply(id) } else { revert(id) };
        match result {
            Ok(_) => ok += 1,
            Err(e) => failures.push(format!("{} ({})", id, e)),
        }
    }

    let action = if enable { "aplicadas" } else { "revertidas" };
    let mut message = format!("{} de {} otimizações {} com sucesso.", ok, ids.len(), action);

    if !failures.is_empty() {
        message.push_str(&format!(" Falhas: {}", failures.join("; ")));
    }

    Ok(message)
}

pub fn apply_group(category: &str) -> Result<String, String> {
    run_group(category, true)
}

pub fn revert_group(category: &str) -> Result<String, String> {
    run_group(category, false)
}

// ---------------------------------------------------------------------------
// Tweaks por jogo (aplicados ao executável em execução)
// ---------------------------------------------------------------------------

pub fn apply_game_tweaks(exe: &Path) -> Result<String, String> {
    let exe_str = exe.to_string_lossy().to_string();
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    let (layers, _) = hkcu
        .create_subkey(APPCOMPAT_LAYERS_PATH)
        .map_err(|e| friendly_io("Não foi possível abrir AppCompatFlags", &e))?;

    let existing: String = layers.get_value(&exe_str).unwrap_or_default();
    let mut tokens: Vec<String> = existing
        .split_whitespace()
        .map(|token| token.to_string())
        .collect();

    if !tokens.iter().any(|t| t == "~") {
        tokens.insert(0, "~".to_string());
    }
    for flag in ["DISABLEDXMAXIMIZEDWINDOWEDMODE", "HIGHDPIAWARE"] {
        if !tokens.iter().any(|t| t.eq_ignore_ascii_case(flag)) {
            tokens.push(flag.to_string());
        }
    }

    layers
        .set_value(&exe_str, &tokens.join(" "))
        .map_err(|e| friendly_io("Falha ao definir AppCompatFlags", &e))?;

    let (gpu, _) = hkcu
        .create_subkey(GPU_PREFERENCES_PATH)
        .map_err(|e| friendly_io("Não foi possível abrir UserGpuPreferences", &e))?;
    gpu.set_value(&exe_str, &"GpuPreference=2;".to_string())
        .map_err(|e| friendly_io("Falha ao definir GPU preference", &e))?;

    Ok(format!(
        "Fullscreen otimizado, DPI e GPU dedicada aplicados a {}.",
        exe_str
    ))
}

pub fn revert_game_tweaks(process_name: &str) {
    let target = process_name.to_ascii_lowercase();
    let suffix = format!(r"\{}", target);
    let hkcu = RegKey::predef(HKEY_CURRENT_USER);

    if let Ok(key) = hkcu.open_subkey_with_flags(APPCOMPAT_LAYERS_PATH, KEY_READ | KEY_WRITE) {
        let names: Vec<String> = key.enum_values().flatten().map(|(name, _)| name).collect();
        for name in names {
            let lower = name.to_ascii_lowercase();
            if !(lower.ends_with(&suffix) || lower == target) {
                continue;
            }

            match key.get_value::<String, _>(&name) {
                Ok(existing) => {
                    let remaining: Vec<&str> = existing
                        .split_whitespace()
                        .filter(|token| {
                            *token != "~"
                                && !token.eq_ignore_ascii_case("DISABLEDXMAXIMIZEDWINDOWEDMODE")
                                && !token.eq_ignore_ascii_case("HIGHDPIAWARE")
                        })
                        .collect();

                    if remaining.is_empty() {
                        let _ = key.delete_value(&name);
                    } else {
                        let _ = key.set_value(&name, &format!("~ {}", remaining.join(" ")));
                    }
                }
                Err(_) => {
                    let _ = key.delete_value(&name);
                }
            }
        }
    }

    if let Ok(key) = hkcu.open_subkey_with_flags(GPU_PREFERENCES_PATH, KEY_READ | KEY_WRITE) {
        let names: Vec<String> = key.enum_values().flatten().map(|(name, _)| name).collect();
        for name in names {
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(&suffix) || lower == target {
                let _ = key.delete_value(&name);
            }
        }
    }
}
