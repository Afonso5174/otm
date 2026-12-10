use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use tauri::{AppHandle, Manager, State};
use crate::models::{
    AppState, SystemStatus, BoosterState, GameProfile, ServiceStatus, GameDetectionResult,
    OptimizationInfo,
};
use crate::services::{optimizations, process_manager, ProcessManager, RegistryOptimizer, ServiceManager};
use crate::services::service_manager::SERVICES;
use lazy_static::lazy_static;
use std::sync::Mutex;

lazy_static! {
    static ref PROCESS_MANAGER: Mutex<ProcessManager> = Mutex::new(ProcessManager::new());
    static ref REGISTRY_OPTIMIZER: Mutex<RegistryOptimizer> = Mutex::new(RegistryOptimizer::new());
    static ref SERVICE_MANAGER: Mutex<ServiceManager> = Mutex::new(ServiceManager::new());
}

/// Só fica true depois de o frontend validar sessão + licença + HWID.
/// Enquanto estiver false, o auto-boost não mexe no sistema.
static SESSION_AUTHORIZED: AtomicBool = AtomicBool::new(false);

pub fn is_session_authorized() -> bool {
    SESSION_AUTHORIZED.load(Ordering::SeqCst)
}

/// Recusa comandos de sistema enquanto a licença não estiver validada.
fn require_session() -> Result<(), String> {
    if is_session_authorized() {
        Ok(())
    } else {
        Err("Sessão não autorizada. Inicia sessão com uma licença válida.".to_string())
    }
}

#[tauri::command]
pub async fn get_system_status(state: State<'_, AppState>) -> Result<SystemStatus, String> {
    let mut sys = state
        .sys
        .lock()
        .map_err(|_| "Falha ao obter o estado do sistema.".to_string())?;

    sys.refresh_cpu_usage();
    sys.refresh_memory();

    let cpu_usage = sys.global_cpu_usage();
    let memory_usage = sys.used_memory();
    let memory_total = sys.total_memory();
    drop(sys);

    // Enumerar discos custa vários milissegundos; refrescamos no máximo a cada 30 s.
    let disk_usage = {
        let mut disks = state
            .disks
            .lock()
            .map_err(|_| "Falha ao obter informação dos discos.".to_string())?;
        let mut last = state
            .last_disk_refresh
            .lock()
            .map_err(|_| "Falha ao obter informação dos discos.".to_string())?;

        if last.elapsed().as_secs() >= 30 {
            disks.refresh(true);
            *last = std::time::Instant::now();
        }

        match disks.list().first() {
            Some(disk) => {
                let used = disk.total_space() - disk.available_space();
                let total = disk.total_space();
                format!(
                    "{:.1} GB / {:.1} GB",
                    used as f64 / 1_073_741_824.0,
                    total as f64 / 1_073_741_824.0
                )
            }
            None => "N/A".to_string(),
        }
    };

    let uptime_secs = sysinfo::System::uptime();
    let uptime = format!(
        "{}d {}h {}m",
        uptime_secs / 86_400,
        (uptime_secs % 86_400) / 3_600,
        (uptime_secs % 3_600) / 60
    );

    Ok(SystemStatus {
        cpu_usage,
        memory_usage,
        memory_total,
        disk_usage,
        uptime,
    })
}

/// Executáveis de todos os Game Profiles: nunca são suspensos nem têm a RAM
/// limpa, mesmo que estejam em segundo plano.
fn protected_processes(state: &AppState) -> HashSet<String> {
    state
        .game_profiles
        .iter()
        .map(|profile| profile.process_name.to_ascii_lowercase())
        .collect()
}

/// Devolve o nome do primeiro perfil de jogo cujo executável está em execução.
fn detect_running_profile(state: &AppState) -> Option<String> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let running: HashSet<String> = sys
        .processes()
        .values()
        .map(|p| p.name().to_string_lossy().to_ascii_lowercase())
        .collect();

    state
        .game_profiles
        .iter()
        .find(|profile| running.contains(&profile.process_name.to_ascii_lowercase()))
        .map(|profile| profile.name.clone())
}

/// Núcleo do boost, partilhado pelo comando manual e pelo auto-boost.
fn start_boost_internal(
    app: &AppHandle,
    state: &AppState,
    trigger_game: Option<String>,
) -> Result<String, String> {
    let mut booster = state.booster.lock().unwrap();

    if booster.is_boosting {
        return Err("Game Booster já está ativo.".to_string());
    }

    let protected = protected_processes(state);

    let suspended = {
        let mut pm = PROCESS_MANAGER.lock().unwrap();
        pm.suspend_background_processes(&protected)?
    };

    // Depois de suspender, move as páginas em memória para standby.
    let freed = process_manager::free_memory(&protected)
        .unwrap_or(process_manager::MemoryFreed { bytes: 0, processes: 0 });
    let freed_mb = freed.bytes / (1024 * 1024);

    booster.is_boosting = true;
    booster.suspended_processes = suspended.clone();
    booster.freed_memory_mb = freed_mb;
    booster.auto_boost_game = trigger_game.clone();
    if trigger_game.is_some() {
        booster.auto_paused_for = None;
    }

    drop(booster);
    crate::set_tray_boost_state(app, true);

    let prefix = match &trigger_game {
        Some(game) => format!("Game Booster ativado automaticamente ({} detetado).", game),
        None => "Game Booster ativo.".to_string(),
    };

    Ok(format!(
        "{} {} aplicações suspensas, {} MB de RAM libertados (retomadas ao desligar).",
        prefix,
        suspended.len(),
        freed_mb
    ))
}

/// Núcleo do stop. `manual` indica que foi o utilizador a desligar; nesse caso
/// o auto-boost fica suspenso até o jogo atual terminar.
fn stop_boost_internal(app: &AppHandle, state: &AppState, manual: bool) -> Result<String, String> {
    let mut booster = state.booster.lock().unwrap();

    if !booster.is_boosting {
        return Err("Game Booster não está ativo.".to_string());
    }

    let resumed = {
        let mut pm = PROCESS_MANAGER.lock().unwrap();
        pm.resume_processes()?
    };

    if manual {
        if let Some(game) = detect_running_profile(state) {
            booster.auto_paused_for = Some(game);
        }
    }

    booster.is_boosting = false;
    booster.suspended_processes.clear();
    booster.auto_boost_game = None;
    booster.freed_memory_mb = 0;

    drop(booster);
    crate::set_tray_boost_state(app, false);

    Ok(format!(
        "Game Booster parado. {} processos retomados.",
        resumed.len()
    ))
}

#[tauri::command]
pub async fn start_game_booster(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    require_session()?;
    start_boost_internal(&app, &state, None)
}

#[tauri::command]
pub async fn stop_game_booster(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    require_session()?;
    stop_boost_internal(&app, &state, true)
}

#[tauri::command]
pub async fn set_auto_boost(
    app: AppHandle,
    state: State<'_, AppState>,
    enabled: bool,
) -> Result<String, String> {
    require_session()?;
    let auto_started = {
        let mut booster = state.booster.lock().unwrap();
        booster.auto_boost = enabled;
        if !enabled {
            booster.auto_paused_for = None;
        }
        booster.auto_boost_game.is_some()
    };

    // Se o boost atual foi automático, desligá-lo também o encerra (e retoma
    // tudo), para não ficar ativo sem o utilizador esperar.
    if !enabled && auto_started {
        let _ = stop_boost_internal(&app, &state, false);
        return Ok("Auto Boost desativado e booster automático desligado.".to_string());
    }

    Ok(if enabled {
        "Auto Boost ativado: o booster liga-se quando detetar um jogo (ex.: FiveM).".to_string()
    } else {
        "Auto Boost desativado. Podes continuar a ativar o booster manualmente.".to_string()
    })
}

#[tauri::command]
pub async fn free_memory_now(state: State<'_, AppState>) -> Result<String, String> {
    require_session()?;
    let protected = protected_processes(&state);
    let freed = process_manager::free_memory(&protected)?;
    let freed_mb = freed.bytes / (1024 * 1024);

    if let Ok(mut booster) = state.booster.lock() {
        booster.freed_memory_mb = freed_mb;
    }

    Ok(format!(
        "{} MB de RAM libertados ({} processos otimizados).",
        freed_mb, freed.processes
    ))
}

// -------------------------------------------------------------------------
// Licenciamento: HWID + cache local da licença (24 h offline)
// -------------------------------------------------------------------------

#[tauri::command]
pub fn get_hwid() -> Result<String, String> {
    crate::services::hwid::compute()
}

fn license_cache_path(app: &AppHandle) -> Result<std::path::PathBuf, String> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|e| format!("Não foi possível obter a pasta de dados: {}", e))?;
    Ok(dir.join("license.cache"))
}

#[tauri::command]
pub fn save_license_cache(app: AppHandle, payload: String) -> Result<(), String> {
    let path = license_cache_path(&app)?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)
            .map_err(|e| format!("Não foi possível criar a pasta de dados: {}", e))?;
    }

    let encrypted = crate::services::dpapi::protect(payload.as_bytes())?;
    std::fs::write(&path, encrypted)
        .map_err(|e| format!("Não foi possível guardar a cache da licença: {}", e))
}

#[tauri::command]
pub fn load_license_cache(app: AppHandle) -> Result<Option<String>, String> {
    let path = license_cache_path(&app)?;
    if !path.exists() {
        return Ok(None);
    }

    let encrypted = std::fs::read(&path)
        .map_err(|e| format!("Não foi possível ler a cache da licença: {}", e))?;
    let decrypted = crate::services::dpapi::unprotect(&encrypted)?;

    String::from_utf8(decrypted)
        .map(Some)
        .map_err(|_| "Cache da licença inválida.".to_string())
}

#[tauri::command]
pub fn clear_license_cache(app: AppHandle) -> Result<(), String> {
    let path = license_cache_path(&app)?;
    if path.exists() {
        std::fs::remove_file(&path)
            .map_err(|e| format!("Não foi possível apagar a cache da licença: {}", e))?;
    }
    Ok(())
}

/// Ativa/desativa as funcionalidades do backend depois da validação da licença.
#[tauri::command]
pub async fn set_session_authorized(
    app: AppHandle,
    state: State<'_, AppState>,
    authorized: bool,
) -> Result<(), String> {
    SESSION_AUTHORIZED.store(authorized, Ordering::SeqCst);

    if !authorized {
        let is_boosting = state
            .booster
            .lock()
            .map(|booster| booster.is_boosting)
            .unwrap_or(false);

        if is_boosting {
            let _ = stop_boost_internal(&app, &state, false);
        }
    }

    Ok(())
}

/// Vigia os processos a cada 5 s e liga/desliga o booster conforme os jogos
/// conhecidos arrancam ou terminam. Corre numa thread própria para não
/// bloquear a interface.
pub fn start_auto_boost_monitor(app: AppHandle) {
    std::thread::spawn(move || loop {
        std::thread::sleep(std::time::Duration::from_secs(5));
        auto_boost_tick(&app);
    });
}

fn auto_boost_tick(app: &AppHandle) {
    // Sem sessão/licença validada, não mexer no sistema.
    if !is_session_authorized() {
        return;
    }

    let state = app.state::<AppState>();

    let (auto_boost, is_boosting, paused_for) = {
        let Ok(booster) = state.booster.lock() else {
            return;
        };
        (
            booster.auto_boost,
            booster.is_boosting,
            booster.auto_paused_for.clone(),
        )
    };

    if !auto_boost {
        return;
    }

    let running = detect_running_profile(&state);

    // O utilizador desativou manualmente; a supressão dura até o jogo sair.
    if let Some(paused) = &paused_for {
        if running.as_deref() != Some(paused.as_str()) {
            if let Ok(mut booster) = state.booster.lock() {
                booster.auto_paused_for = None;
            }
        }
    }

    match running {
        Some(game) => {
            if is_boosting || paused_for.as_deref() == Some(game.as_str()) {
                return;
            }
            let _ = start_boost_internal(app, &state, Some(game));
        }
        None => {
            if is_boosting {
                let auto_started = state
                    .booster
                    .lock()
                    .map(|b| b.auto_boost_game.is_some())
                    .unwrap_or(false);

                if auto_started {
                    let _ = stop_boost_internal(app, &state, false);
                }
            }
        }
    }
}

#[tauri::command]
pub async fn get_booster_status(state: State<'_, AppState>) -> Result<BoosterState, String> {
    Ok(state.booster.lock().unwrap().clone())
}

/// Retoma tudo o que esteja suspenso quando a app está a terminar.
/// Evita deixar aplicações congeladas se o utilizador escolher "Sair".
pub fn resume_suspended_on_exit() {
    if let Ok(mut pm) = PROCESS_MANAGER.lock() {
        let _ = pm.resume_processes();
    }
}

#[tauri::command]
pub async fn get_game_profiles(state: State<'_, AppState>) -> Result<Vec<GameProfile>, String> {
    Ok(state.game_profiles.clone())
}

#[tauri::command]
pub async fn apply_registry_optimizations() -> Result<String, String> {
    require_session()?;
    let mut reg = REGISTRY_OPTIMIZER.lock().unwrap();
    reg.apply_optimizations()
}

#[tauri::command]
pub async fn reset_registry_optimizations() -> Result<String, String> {
    require_session()?;
    let mut reg = REGISTRY_OPTIMIZER.lock().unwrap();
    reg.reset_optimizations()
}

#[tauri::command]
pub async fn get_registry_status() -> Result<HashMap<String, bool>, String> {
    let reg = REGISTRY_OPTIMIZER.lock().unwrap();
    Ok(reg.get_status())
}

#[tauri::command]
pub async fn get_optimizations() -> Result<Vec<OptimizationInfo>, String> {
    Ok(optimizations::catalog())
}

#[tauri::command]
pub async fn apply_optimization(id: String) -> Result<String, String> {
    require_session()?;
    optimizations::apply(&id)
}

#[tauri::command]
pub async fn revert_optimization(id: String) -> Result<String, String> {
    require_session()?;
    optimizations::revert(&id)
}

#[tauri::command]
pub async fn apply_optimization_group(category: String) -> Result<String, String> {
    require_session()?;
    optimizations::apply_group(&category)
}

#[tauri::command]
pub async fn revert_optimization_group(category: String) -> Result<String, String> {
    require_session()?;
    optimizations::revert_group(&category)
}

#[tauri::command]
pub async fn clean_cache() -> Result<String, String> {
    require_session()?;
    let mut cleaned = 0u64;
    let dirs = [
        std::env::temp_dir(),
        std::env::var("LOCALAPPDATA")
            .map(|p| std::path::PathBuf::from(p).join("Temp"))
            .unwrap_or_default(),
    ];

    for dir in dirs {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                let ok = if path.is_dir() {
                    std::fs::remove_dir_all(&path).is_ok()
                } else {
                    std::fs::remove_file(&path).is_ok()
                };
                if ok {
                    cleaned += 1;
                }
            }
        }
    }

    Ok(format!("{} ficheiros temporários removidos.", cleaned))
}

#[tauri::command]
pub async fn apply_game_profile(
    state: State<'_, AppState>,
    profile_name: String,
) -> Result<String, String> {
    require_session()?;
    let profile = state
        .game_profiles
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(&profile_name))
        .ok_or_else(|| format!("Perfil '{}' não encontrado", profile_name))?;

    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let found = sys
        .processes()
        .values()
        .find(|p| p.name().to_string_lossy().eq_ignore_ascii_case(&profile.process_name))
        .map(|p| {
            (
                p.pid().as_u32(),
                p.name().to_string_lossy().to_string(),
                p.exe().map(|exe| exe.to_path_buf()),
            )
        });

    let Some((pid, process_name, exe_path)) = found else {
        return Err(format!(
            "{} não está em execução (processo {}).",
            profile.name, profile.process_name
        ));
    };

    let priority_note: String = {
        #[cfg(windows)]
        {
            use windows::Win32::System::Threading::{OpenProcess, SetPriorityClass, HIGH_PRIORITY_CLASS, ABOVE_NORMAL_PRIORITY_CLASS, NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION};
            use windows::Win32::Foundation::CloseHandle;

            let priority_class = if profile.cpu_priority >= 3 {
                HIGH_PRIORITY_CLASS
            } else if profile.cpu_priority >= 2 {
                ABOVE_NORMAL_PRIORITY_CLASS
            } else {
                NORMAL_PRIORITY_CLASS
            };

            unsafe {
                match OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
                    Ok(handle) => {
                        let _ = SetPriorityClass(handle, priority_class);
                        let _ = CloseHandle(handle);
                        format!(" Prioridade {} aplicada.", profile.cpu_priority)
                    }
                    Err(e) => format!(
                        " Prioridade não aplicada ({}). Executa o OTM como administrador ou fecha overlays/anti-cheat.",
                        e
                    ),
                }
            }
        }
        #[cfg(not(windows))]
        {
            String::new()
        }
    };

    let registry_note = match &exe_path {
        Some(path) => optimizations::apply_game_tweaks(path)
            .unwrap_or_else(|e| format!("Tweaks de registo ignorados: {}", e)),
        None => "Não foi possível obter o caminho do executável; tweaks de registo ignorados."
            .to_string(),
    };

    Ok(format!(
        "Perfil {} aplicado a {}.{} {}",
        profile.name, process_name, priority_note, registry_note
    ))
}

#[tauri::command]
pub async fn revert_game_profile(
    state: State<'_, AppState>,
    profile_name: String,
) -> Result<String, String> {
    require_session()?;
    let profile = state
        .game_profiles
        .iter()
        .find(|p| p.name.eq_ignore_ascii_case(&profile_name))
        .ok_or_else(|| format!("Perfil '{}' não encontrado", profile_name))?
        .clone();

    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    let pid = sys
        .processes()
        .values()
        .find(|p| p.name().to_string_lossy().eq_ignore_ascii_case(&profile.process_name))
        .map(|p| p.pid().as_u32());

    let mut priority_note = String::new();
    if let Some(pid) = pid {
        #[cfg(windows)]
        {
            use windows::Win32::System::Threading::{OpenProcess, SetPriorityClass, NORMAL_PRIORITY_CLASS, PROCESS_SET_INFORMATION};
            use windows::Win32::Foundation::CloseHandle;

            unsafe {
                if let Ok(handle) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
                    let _ = SetPriorityClass(handle, NORMAL_PRIORITY_CLASS);
                    let _ = CloseHandle(handle);
                    priority_note = " Prioridade normal restaurada.".to_string();
                }
            }
        }
    }

    optimizations::revert_game_tweaks(&profile.process_name);

    Ok(format!(
        "Tweaks de {} revertidos.{}",
        profile.name, priority_note
    ))
}

#[tauri::command]
pub async fn toggle_services(disable: bool) -> Result<Vec<String>, String> {
    require_session()?;
    let sm = SERVICE_MANAGER.lock().unwrap();
    sm.toggle(disable)
}

#[tauri::command]
pub async fn toggle_service(name: String, disable: bool) -> Result<bool, String> {
    require_session()?;
    let sm = SERVICE_MANAGER.lock().unwrap();
    sm.toggle_service(&name, disable)
}

#[tauri::command]
pub async fn get_services_status() -> Result<Vec<ServiceStatus>, String> {
    let sm = SERVICE_MANAGER.lock().unwrap();
    Ok(sm.status().into_iter().map(|(name, is_disabled)| ServiceStatus {
        display_name: SERVICES
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.display_name.to_string())
            .unwrap_or_else(|| name.clone()),
        name,
        is_disabled,
    }).collect())
}

#[tauri::command]
pub async fn detect_running_games(state: State<'_, AppState>) -> Result<GameDetectionResult, String> {
    // `new_all()` + `refresh_all()` também lê discos, redes e componentes.
    // Para detetar jogos só precisamos da lista de processos.
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);

    // Indexa os processos uma única vez (O(n)) em vez de percorrer a lista por cada perfil.
    let running_processes: std::collections::HashMap<String, String> = sys
        .processes()
        .values()
        .map(|p| {
            let name = p.name().to_string_lossy().to_string();
            (name.to_ascii_lowercase(), name)
        })
        .collect();

    let mut games: Vec<String> = Vec::new();
    let mut processes: Vec<String> = Vec::new();

    for profile in &state.game_profiles {
        let key = profile.process_name.to_ascii_lowercase();
        if let Some(real_name) = running_processes.get(&key) {
            games.push(profile.name.clone());
            processes.push(real_name.clone());
        }
    }

Ok(GameDetectionResult {
        overlays: games.clone(),
        games,
        processes,
    })
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct SocdPayload {
    pub enabled: bool,
    pub preset: String,         // "wasd" | "arrows" | "custom"
    pub custom_binds: [u32; 4], // [Left, Right, Up, Down]
    pub disable_bind: u32,      // Ex: 0x45 ('E') ou 0
    pub esc_bind: u32,          // Ex: 0 ou VK code
}

#[tauri::command]
pub async fn set_socd_state(config: SocdPayload) -> Result<bool, String> {
    require_session()?;

    let binds = match config.preset.as_str() {
        "arrows" => [0x25, 0x27, 0x26, 0x28],
        "custom" => config.custom_binds,
        _ => [0x41, 0x44, 0x57, 0x53], // WASD
    };

    crate::services::socd::set_socd(
        config.enabled,
        binds,
        config.disable_bind,
        config.esc_bind,
    );

    Ok(crate::services::socd::is_socd_active())
}

#[tauri::command]
pub async fn get_socd_state() -> Result<bool, String> {
    Ok(crate::services::socd::is_socd_active())
}