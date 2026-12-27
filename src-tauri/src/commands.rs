use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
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

/// Minimum interval between automatic RAM purges, to avoid stutters caused by
/// trimming the same working sets over and over.
const AUTO_PURGE_COOLDOWN: Duration = Duration::from_secs(60);
static LAST_AUTO_PURGE: Mutex<Option<Instant>> = Mutex::new(None);

/// Amostras anteriores de CPU (idle, kernel, user) para calcular a utilização
/// desde a leitura anterior. O `sysinfo` reporta 100% de forma errada em
/// algumas builds do Windows, por isso usamos `GetSystemTimes`.
static CPU_TIMES: Mutex<Option<(u64, u64, u64)>> = Mutex::new(None);

#[cfg(windows)]
fn system_cpu_usage() -> Option<f32> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetSystemTimes;

    let mut idle = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut kernel = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
    let mut user = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };

    unsafe {
        GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()?;
    }

    let to_u64 = |ft: FILETIME| ((ft.dwHighDateTime as u64) << 32) | ft.dwLowDateTime as u64;
    let idle = to_u64(idle);
    let kernel = to_u64(kernel);
    let user = to_u64(user);

    let mut previous = CPU_TIMES.lock().ok()?;
    let usage = match *previous {
        Some((prev_idle, prev_kernel, prev_user)) => {
            let idle_delta = idle.saturating_sub(prev_idle);
            let total_delta =
                kernel.saturating_sub(prev_kernel) + user.saturating_sub(prev_user);
            if total_delta == 0 {
                0.0
            } else {
                ((total_delta.saturating_sub(idle_delta)) as f64 / total_delta as f64 * 100.0)
                    .clamp(0.0, 100.0) as f32
            }
        }
        // Primeira amostra: ainda não existe delta temporal.
        None => 0.0,
    };
    *previous = Some((idle, kernel, user));
    Some(usage)
}

#[cfg(not(windows))]
fn system_cpu_usage() -> Option<f32> {
    None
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

    sys.refresh_memory();

    let cpu_usage = match system_cpu_usage() {
        Some(usage) => usage,
        None => {
            sys.refresh_cpu_usage();
            sys.global_cpu_usage()
        }
    };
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
    let running = process_manager::running_process_names();

    state
        .game_profiles
        .iter()
        .find(|profile| {
            running.iter().any(|name| {
                process_manager::process_matches_profile(name, &profile.process_name)
            })
        })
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

    // Pedir 0.5 ms ao Windows enquanto o boost estiver ativo. Falhas não são
    // fatais: o boost continua a funcionar sem a resolução elevada.
    let timer_note = match crate::services::timer_resolution::enable() {
        Ok(ms) => format!(" Timer resolution: {:.4} ms.", ms),
        Err(_) => String::new(),
    };

    let prefix = match &trigger_game {
        Some(game) => format!("Game Booster ativado automaticamente ({} detetado).", game),
        None => "Game Booster ativo.".to_string(),
    };

    Ok(format!(
        "{} {} aplicações suspensas, {} MB de RAM libertados (retomadas ao desligar).{}",
        prefix,
        suspended.len(),
        freed_mb,
        timer_note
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
    crate::services::timer_resolution::restore();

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
pub async fn set_auto_purge(
    state: State<'_, AppState>,
    enabled: bool,
    threshold_mb: Option<u64>,
) -> Result<String, String> {
    require_session()?;

    let threshold = threshold_mb
        .unwrap_or(crate::services::settings::DEFAULT_PURGE_THRESHOLD_MB)
        .clamp(
            crate::services::settings::MIN_PURGE_THRESHOLD_MB,
            32 * 1024,
        );

    let settings = crate::services::settings::BoosterSettings {
        auto_purge: enabled,
        purge_threshold_mb: threshold,
    };
    settings.save()?;

    {
        let mut booster = state
            .booster
            .lock()
            .map_err(|_| "Falha ao atualizar o estado do booster.".to_string())?;
        booster.auto_purge = enabled;
        booster.purge_threshold_mb = threshold;
    }

    Ok(if enabled {
        format!(
            "Auto-Purge RAM ativado: limpa working sets quando a RAM livre descer abaixo de {} MB (máx. 1x por minuto).",
            threshold
        )
    } else {
        "Auto-Purge RAM desativado.".to_string()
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
        auto_purge_tick(&app);
        auto_boost_tick(&app);
    });
}

/// Auto-Purge: enquanto o boost está ativo, verifica a RAM livre e limpa os
/// working sets dos processos não protegidos quando passa abaixo do limite.
/// O cooldown de 60 s evita stutters causados por limpezas repetidas.
fn auto_purge_tick(app: &AppHandle) {
    if !is_session_authorized() {
        return;
    }

    let state = app.state::<AppState>();
    let (is_boosting, auto_purge, threshold_mb) = {
        let Ok(booster) = state.booster.lock() else {
            return;
        };
        (
            booster.is_boosting,
            booster.auto_purge,
            booster.purge_threshold_mb,
        )
    };

    if !is_boosting || !auto_purge {
        return;
    }

    let mut sys = sysinfo::System::new();
    sys.refresh_memory();
    let available_mb = sys.available_memory() / (1024 * 1024);
    if available_mb >= threshold_mb {
        return;
    }

    {
        let Ok(mut last) = LAST_AUTO_PURGE.lock() else {
            return;
        };
        if let Some(previous) = *last {
            if previous.elapsed() < AUTO_PURGE_COOLDOWN {
                return;
            }
        }
        *last = Some(Instant::now());
    }

    let protected = protected_processes(&state);
    if let Ok(freed) = process_manager::free_memory(&protected) {
        let freed_mb = freed.bytes / (1024 * 1024);
        if freed_mb > 0 {
            if let Ok(mut booster) = state.booster.lock() {
                booster.freed_memory_mb = booster.freed_memory_mb.saturating_add(freed_mb);
            }
        }
    }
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
    crate::services::timer_resolution::restore();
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
    affinity_mode: Option<String>,
    affinity_cores: Option<Vec<u32>>,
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

    let affinity_mode = affinity_mode.unwrap_or_else(|| profile.affinity_mode.clone());
    let affinity_cores = affinity_cores.unwrap_or_else(|| profile.affinity_cores.clone());
    let affinity_note = crate::services::cpu_affinity::apply(pid, &affinity_mode, &affinity_cores)
        .map(|note| format!(" {}", note))
        .unwrap_or_else(|e| format!(" Affinity não aplicada ({}).", e));

    let registry_note = match &exe_path {
        Some(path) => optimizations::apply_game_tweaks(path)
            .unwrap_or_else(|e| format!("Tweaks de registo ignorados: {}", e)),
        None => "Não foi possível obter o caminho do executável; tweaks de registo ignorados."
            .to_string(),
    };

    Ok(format!(
        "Perfil {} aplicado a {}.{} {}{}",
        profile.name, process_name, priority_note, affinity_note, registry_note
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

    let affinity_note = pid
        .map(crate::services::cpu_affinity::revert)
        .unwrap_or_default();

    optimizations::revert_game_tweaks(&profile.process_name);

    Ok(format!(
        "Tweaks de {} revertidos.{}{}",
        profile.name,
        priority_note,
        if affinity_note.is_empty() {
            String::new()
        } else {
            format!(" {}", affinity_note)
        }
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

fn default_socd_game_only() -> bool {
    true
}

#[derive(serde::Serialize, serde::Deserialize, Clone)]
pub struct SocdPayload {
    pub enabled: bool,
    pub preset: String,         // "wasd" | "arrows" | "custom"
    pub custom_binds: [u32; 4], // [Left, Right, Up, Down]
    pub disable_bind: u32,      // Ex: 0x45 ('E') ou 0
    pub esc_bind: u32,          // Ex: 0 ou VK code
    #[serde(default = "default_socd_game_only")]
    pub game_only: bool,
}

#[tauri::command]
pub async fn set_socd_state(
    state: State<'_, AppState>,
    config: SocdPayload,
) -> Result<bool, String> {
    require_session()?;

    let binds = match config.preset.as_str() {
        "arrows" => [0x25, 0x27, 0x26, 0x28],
        "custom" => config.custom_binds,
        _ => [0x41, 0x44, 0x57, 0x53], // WASD
    };

    let game_profiles = state
        .game_profiles
        .iter()
        .map(|profile| profile.process_name.clone())
        .collect();

    crate::services::socd::set_socd(
        config.enabled,
        binds,
        config.disable_bind,
        config.esc_bind,
        config.game_only,
        game_profiles,
    );

    Ok(crate::services::socd::is_socd_active())
}

#[tauri::command]
pub async fn get_socd_state() -> Result<bool, String> {
    Ok(crate::services::socd::is_socd_active())
}

// -------------------------------------------------------------------------
// Timer resolution, CPU topology and Auto-Purge
// -------------------------------------------------------------------------

#[derive(serde::Serialize)]
pub struct TimerResolutionStatus {
    pub active: bool,
    pub resolution_ms: f64,
}

#[tauri::command]
pub async fn get_timer_resolution_status() -> Result<TimerResolutionStatus, String> {
    let (active, resolution_ms) = crate::services::timer_resolution::status();
    Ok(TimerResolutionStatus {
        active,
        resolution_ms,
    })
}

#[tauri::command]
pub async fn get_cpu_topology() -> Result<crate::services::cpu_affinity::CpuTopology, String> {
    Ok(crate::services::cpu_affinity::topology())
}

// -------------------------------------------------------------------------
// Custom whitelist
// -------------------------------------------------------------------------

#[tauri::command]
pub async fn get_custom_whitelist() -> Result<Vec<String>, String> {
    Ok(crate::services::whitelist::load())
}

#[tauri::command]
pub async fn add_custom_whitelist(entry: String) -> Result<Vec<String>, String> {
    require_session()?;
    crate::services::whitelist::add(&entry)
}

#[tauri::command]
pub async fn remove_custom_whitelist(entry: String) -> Result<Vec<String>, String> {
    require_session()?;
    crate::services::whitelist::remove(&entry)
}

// -------------------------------------------------------------------------
// Power management (Ultimate Performance + USB selective suspend)
// -------------------------------------------------------------------------

/// Runs a blocking system operation off the async runtime.
async fn blocking<T, F>(operation: F) -> Result<T, String>
where
    F: FnOnce() -> T + Send + 'static,
    T: Send + 'static,
{
    tauri::async_runtime::spawn_blocking(operation)
        .await
        .map_err(|e| format!("Operação de sistema falhou: {}", e))
}

#[tauri::command]
pub async fn get_power_status() -> Result<crate::services::power::PowerStatus, String> {
    blocking(crate::services::power::status).await
}

#[tauri::command]
pub async fn apply_ultimate_performance_plan() -> Result<String, String> {
    require_session()?;
    blocking(crate::services::power::enable_ultimate_performance).await?
}

#[tauri::command]
pub async fn disable_usb_selective_suspend() -> Result<String, String> {
    require_session()?;
    blocking(crate::services::power::disable_usb_selective_suspend).await?
}

#[tauri::command]
pub async fn restore_power_defaults() -> Result<String, String> {
    require_session()?;
    blocking(crate::services::power::restore_defaults).await?
}

// -------------------------------------------------------------------------
// Network monitor + DNS switcher
// -------------------------------------------------------------------------

#[tauri::command]
pub async fn test_network_latency(
) -> Result<Vec<crate::services::network::NetworkTargetResult>, String> {
    blocking(crate::services::network::test_all).await
}

#[tauri::command]
pub async fn set_dns_provider(provider: String) -> Result<String, String> {
    require_session()?;
    blocking(move || crate::services::network::set_dns(&provider)).await?
}

// -------------------------------------------------------------------------
// Safety: restore point + profile export/import
// -------------------------------------------------------------------------

#[tauri::command]
pub async fn create_restore_point() -> Result<String, String> {
    require_session()?;

    blocking(|| {
        let script = "Checkpoint-Computer -Description 'OTM Restore Point' -RestorePointType 'MODIFY_SETTINGS'";
        let output = crate::services::hidden_command("powershell")
            .args([
                "-NoProfile",
                "-NonInteractive",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .output()
            .map_err(|e| format!("Não foi possível executar o PowerShell: {}", e))?;

        if output.status.success() {
            return Ok("Ponto de restauro criado. Pode ser necessário ativar a Proteção do Sistema nas Propriedades do Sistema.".to_string());
        }

        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let detail = if stderr.is_empty() { stdout } else { stderr };

        Err(if detail.is_empty() {
            "O Windows recusou a criação do ponto de restauro. Ativa a Proteção do Sistema e executa o OTM como administrador.".to_string()
        } else {
            format!("Falha ao criar ponto de restauro: {}", detail)
        })
    })
    .await?
}

#[tauri::command]
pub async fn export_profile() -> Result<String, String> {
    require_session()?;

    let path = blocking(|| {
        let bundle = crate::services::backup::build_bundle();
        crate::services::backup::write_bundle(&bundle)
    })
    .await??;

    Ok(format!("Perfil exportado para {}", path.display()))
}

#[tauri::command]
pub async fn import_profile(
    state: State<'_, AppState>,
    json: String,
) -> Result<String, String> {
    require_session()?;

    let bundle = crate::services::backup::parse_bundle(&json)?;
    let current: HashMap<String, bool> = optimizations::catalog()
        .into_iter()
        .map(|info| (info.id, info.applied))
        .collect();
    let known: HashSet<String> = current.keys().cloned().collect();

    let mut applied = 0usize;
    let mut reverted = 0usize;
    let mut failed = 0usize;

    for (id, desired) in &bundle.optimizations {
        if !known.contains(id) {
            continue;
        }

        let is_applied = current.get(id).copied().unwrap_or(false);
        if *desired && !is_applied {
            match optimizations::apply(id) {
                Ok(_) => applied += 1,
                Err(_) => failed += 1,
            }
        } else if !*desired && is_applied {
            match optimizations::revert(id) {
                Ok(_) => reverted += 1,
                Err(_) => failed += 1,
            }
        }
    }

    crate::services::whitelist::save(&bundle.whitelist)?;
    bundle.booster.save()?;

    if let Ok(mut booster) = state.booster.lock() {
        booster.auto_purge = bundle.booster.auto_purge;
        booster.purge_threshold_mb = bundle.booster.purge_threshold_mb.clamp(
            crate::services::settings::MIN_PURGE_THRESHOLD_MB,
            32 * 1024,
        );
    }

    let failure_note = if failed > 0 {
        format!(", {} falharam (precisas de administrador?)", failed)
    } else {
        String::new()
    };

    Ok(format!(
        "Perfil importado: {} tweak(s) aplicados, {} revertidos{}.",
        applied, reverted, failure_note
    ))
}