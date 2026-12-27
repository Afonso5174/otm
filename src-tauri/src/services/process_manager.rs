use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use sysinfo::{Pid, ProcessesToUpdate, System};

use super::whitelist;

#[cfg(windows)]
mod nt {
    use windows::Win32::Foundation::{HANDLE, NTSTATUS};

    // `NtSuspendProcess`/`NtResumeProcess` suspendem/retomam todas as threads
    // de um processo de uma só vez. Não fazem parte da metadata Win32, por isso
    // são declarados diretamente contra a ntdll.
    #[link(name = "ntdll", kind = "raw-dylib")]
    extern "system" {
        pub fn NtSuspendProcess(process_handle: HANDLE) -> NTSTATUS;
        pub fn NtResumeProcess(process_handle: HANDLE) -> NTSTATUS;
    }
}

/// Processos que nunca devem ser suspensos nem ter a RAM limpa.
/// A comparação é por substring (em minúsculas), protegendo variantes e processos filhos.
const PROTECTED_KEYWORDS: &[&str] = &[
    // Núcleo do Windows / sessão de serviços
    "system", "registry", "smss", "csrss", "wininit", "winlogon", "services",
    "lsass", "lsaiso", "svchost", "taskhost", "dwm", "fontdrvhost", "sihost",
    "ctfmon", "explorer", "shellhost", "shellexperiencehost", "startmenu",
    "searchhost", "searchapp", "searchui", "searchindexer", "securityhealth",
    "smartscreen", "audiodg", "audiosrv", "runtimebroker", "dllhost",
    "wudfhost", "wmiprvse", "spoolsv", "msmpeng", "nissrv", "mpdefender",
    "mssense", "conhost",
    // A própria app e a webview
    "otm", "webview", "node",
    // Browser e Reprodutores de Vídeo do Windows
    "chrome", "microsoft.media.player", "video.ui", "wmplayer", "moviesandtv",
    // Launchers Oficiais (incluindo executáveis auxiliares como Launcher.exe da Rockstar)
    "steam", "epicgameslauncher", "epicwebhelper", "battle.net", "battlenet",
    "agent.exe", "origin", "eadesktop", "ea desktop", "eabackgroundservice",
    "ealauncher", "ubisoft", "uplay", "upc.exe", "riotclient", "rockstar",
    "socialclub", "launcher.exe", "launcherpatcher", "galaxyclient",
    "xboxapp", "xboxpcapp", "playnite", "curseforge", "goggalaxy",
    // Anti-cheat / Overlays / Ferramentas de GPU
    "vgc", "vgtray", "easyanti", "battleye", "beservice", "bedaisy",
    "faceit", "anticheat", "punkbuster", "punkbstr", "ricochet",
    "rtss", "rtsshooks", "msiafterburner", "nahimic", "sonicstudio", "armoury",
    // Clientes de Mods e Jogos Populares
    "fivem", "redm", "cfx", "gta5", "gtav", "playgtav", "rdr2",
    "cs2", "csgo", "valorant", "fortnite", "r5apex", "cod.exe",
    "modernwarfare", "blackops", "rainbow6", "rainbowsix", "rocketleague",
    "eafc", "fifa", "league of legends", "leagueclient", "overwatch",
    "pubg", "tslgame", "escapefromtarkov", "rustclient", "rust.exe",
    "minecraft", "javaw", "roblox", "destiny2", "dota2", "deadbydaylight",
    "helldivers2", "cyberpunk2077", "witcher3", "eldenring", "bg3",
    "forzahorizon", "assettocorsa", "acc.exe", "iracing", "beamng",
    "eurotrucks2", "amtrucks",
    // Comunicação / Voz
    "discord", "ts3client", "teamspeak", "mumble", "guilded",
    // Gravação / Clipes / Streaming
    "obs64", "obs32", "obs-ffmpeg-mux", "streamlabs", "medal",
    "overwolf", "outplayed", "gamebar", "gamingservices",
    // Áudio e Microfone
    "voicemeeter", "equalizerapo", "fxsound", "wavelink", "sonar", "dolby",
    // Ventoinhas, RGB e Periféricos extra
    "fancontrol", "openrgb", "signalrgb", "nzxt", "lghub", "synapse",
    "ngenuity", "wooting", "ds4windows", "rewasd",
    // Plataformas Competitivas e Rede
    "esea", "gamersclub", "exitlag", "noping", "lagofast", "crosshairx",
    // Drivers/utilitários de hardware e periféricos
    "nvidia", "amd", "igfx", "razer", "icue", "corsair", "ghub", "logitech",
];

/// Limite de segurança para não congelar demasiadas aplicações de uma vez.
const MAX_SUSPENDED: usize = 100;

pub struct ProcessManager {
    /// PID -> nome do processo (necessário para persistir e diagnosticar).
    suspended: HashMap<u32, String>,
}

impl ProcessManager {
    pub fn new() -> Self {
        Self {
            suspended: HashMap::new(),
        }
    }

    /// Suspende todas as aplicações de utilizador em segundo plano.
    ///
    /// `protected` deve conter os executáveis dos jogos (nunca são suspensos,
    /// mesmo que não estejam em foco).
    pub fn suspend_background_processes(
        &mut self,
        protected: &HashSet<String>,
    ) -> Result<Vec<String>, String> {
        let mut sys = System::new();
        sys.refresh_processes(ProcessesToUpdate::All, true);

        let own_pid = sysinfo::get_current_pid().ok();
        let foreground = foreground_pid();
        let custom_whitelist = whitelist::load_set();
        let mut suspended = Vec::new();

        for (pid, process) in sys.processes() {
            if suspended.len() >= MAX_SUSPENDED {
                break;
            }

            let pid_u32 = pid.as_u32();
            let name = process.name().to_string_lossy().to_ascii_lowercase();

            if name.is_empty() || self.suspended.contains_key(&pid_u32) {
                continue;
            }
            if own_pid == Some(*pid) || foreground == Some(pid_u32) {
                continue;
            }
            if protected.contains(&name)
                || is_protected_name(&name)
                || whitelist::matches(&custom_whitelist, &name)
            {
                continue;
            }
            // A sessão 0 é a sessão dos serviços do Windows: nunca mexer.
            if process.session_id().map(|s| s.as_u32()) == Some(0) {
                continue;
            }
            // Sem caminho do executável não conseguimos garantir que é seguro.
            let Some(exe) = process.exe() else {
                continue;
            };
            if is_system_path(exe) || is_game_or_launcher_path(exe) {
                continue;
            }

            if suspend_process(pid_u32).is_ok() {
                self.suspended.insert(pid_u32, name.clone());
                suspended.push(name);
            }
        }

        self.persist();
        Ok(suspended)
    }

    pub fn resume_processes(&mut self) -> Result<Vec<String>, String> {
        let entries: Vec<(u32, String)> = self.suspended.drain().collect();
        let mut resumed = Vec::new();

        for (pid, name) in entries {
            if resume_process(pid).is_ok() {
                resumed.push(name);
            }
        }

        let _ = std::fs::remove_file(Self::state_file());
        Ok(resumed)
    }

    pub fn get_suspended_count(&self) -> usize {
        self.suspended.len()
    }

    pub fn get_suspended_processes(&self) -> Vec<String> {
        self.suspended.values().cloned().collect()
    }

    // -----------------------------------------------------------------------
    // Persistência (rede de segurança em caso de crash da app)
    // -----------------------------------------------------------------------

    fn state_file() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("OTM")
            .join("suspended.txt")
    }

    fn persist(&self) {
        let path = Self::state_file();

        if self.suspended.is_empty() {
            let _ = std::fs::remove_file(&path);
            return;
        }

        if let Some(dir) = path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }

        let mut content = String::new();
        for (pid, name) in &self.suspended {
            content.push_str(&format!("{}\t{}\n", pid, name));
        }
        let _ = std::fs::write(&path, content);
    }
}

/// Retoma processos que tenham ficado suspensos caso a app tenha terminado
/// de forma inesperada. Chamado no arranque.
pub fn recover_suspended_processes() {
    let path = ProcessManager::state_file();
    let Ok(content) = std::fs::read_to_string(&path) else {
        return;
    };

    if content.trim().is_empty() {
        let _ = std::fs::remove_file(&path);
        return;
    }

    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);

    for line in content.lines() {
        let Some((pid_str, expected_name)) = line.split_once('\t') else {
            continue;
        };
        let Ok(pid) = pid_str.trim().parse::<u32>() else {
            continue;
        };
        let Some(process) = sys.process(Pid::from_u32(pid)) else {
            continue;
        };
        // Confirma que o PID ainda pertence ao mesmo processo (evita matar
        // threads de um processo qualquer que tenha reutilizado o PID).
        if !process
            .name()
            .to_string_lossy()
            .eq_ignore_ascii_case(expected_name.trim())
        {
            continue;
        }
        let _ = resume_process(pid);
    }

    let _ = std::fs::remove_file(&path);
}

/// Resultado de uma limpeza de RAM.
pub struct MemoryFreed {
    pub bytes: u64,
    pub processes: usize,
}

/// Reduz o working set das aplicações de utilizador em segundo plano.
///
/// O Windows mantém páginas em memória física mesmo quando a app não está a
/// fazer nada. `EmptyWorkingSet` move essas páginas para a lista de standby,
/// libertando RAM física sem fechar nada. Nunca toca no jogo em foco, em
/// serviços do Windows nem em processos protegidos.
pub fn free_memory(protected: &HashSet<String>) -> Result<MemoryFreed, String> {
    let mut sys = System::new();
    sys.refresh_processes(ProcessesToUpdate::All, true);
    sys.refresh_memory();

    let before = sys.available_memory();
    let own_pid = sysinfo::get_current_pid().ok();
    let foreground = foreground_pid();
    let custom_whitelist = whitelist::load_set();
    let mut processes = 0usize;

    for (pid, process) in sys.processes() {
        let pid_u32 = pid.as_u32();
        let name = process.name().to_string_lossy().to_ascii_lowercase();

        if name.is_empty() || own_pid == Some(*pid) || foreground == Some(pid_u32) {
            continue;
        }
        if protected.contains(&name)
            || is_protected_name(&name)
            || whitelist::matches(&custom_whitelist, &name)
        {
            continue;
        }
        if process.session_id().map(|s| s.as_u32()) == Some(0) {
            continue;
        }
        let Some(exe) = process.exe() else {
            continue;
        };
        if is_system_path(exe) || is_game_or_launcher_path(exe) {
            continue;
        }
        // Processos muito pequenos: ganho irrisório e mais risco de stutter.
        if process.memory() < 24 * 1024 * 1024 {
            continue;
        }

        if empty_working_set(pid_u32).is_ok() {
            processes += 1;
        }
    }

    sys.refresh_memory();
    let after = sys.available_memory();

    Ok(MemoryFreed {
        bytes: after.saturating_sub(before),
        processes,
    })
}

fn is_protected_name(name: &str) -> bool {
    PROTECTED_KEYWORDS.iter().any(|keyword| name.contains(keyword))
}

fn is_system_path(exe: &Path) -> bool {
    let exe = exe.to_string_lossy().to_ascii_lowercase();
    let windows = std::env::var("WINDIR")
        .unwrap_or_else(|_| r"C:\Windows".to_string())
        .to_ascii_lowercase();

    exe.starts_with(&format!("{}\\", windows)) || exe.contains("\\windowsapps\\")
}

/// Protege qualquer executável instalado dentro das pastas oficiais de bibliotecas
/// e launchers de jogos (Steam, Rockstar Games, Epic Games, Riot Games, Ubisoft, EA, etc.).
pub(crate) fn is_game_or_launcher_path(exe: &Path) -> bool {
    let path = exe.to_string_lossy().to_ascii_lowercase();
    const PROTECTED_FOLDERS: &[&str] = &[
        "\\steamapps\\",
        "\\steam\\",
        "\\rockstar games\\",
        "\\epic games\\",
        "\\riot games\\",
        "\\ubisoft\\",
        "\\ea games\\",
        "\\electronic arts\\",
        "\\battle.net\\",
        "\\gog galaxy\\",
        "\\xboxgames\\",
        "\\fivem\\",
        "\\redm\\",
    ];
    PROTECTED_FOLDERS.iter().any(|folder| path.contains(folder))
}

/// Compara o nome de um processo com o executável de um Game Profile.
/// Aceita também variantes do processo principal (ex.: `FiveM.exe` ->
/// `FiveM_GTAProcess.exe`, `FortniteClient.exe` -> `FortniteClient-Win64-Shipping.exe`).
pub(crate) fn process_matches_profile(name: &str, profile: &str) -> bool {
    let name = name.trim().to_ascii_lowercase();
    let profile = profile.trim().to_ascii_lowercase();
    if profile.is_empty() {
        return false;
    }

    let name_stem = name.strip_suffix(".exe").unwrap_or(&name);
    let profile_stem = profile.strip_suffix(".exe").unwrap_or(&profile);
    if name_stem == profile_stem {
        return true;
    }

    match name_stem.strip_prefix(profile_stem) {
        Some(rest) => rest.starts_with('_') || rest.starts_with('-'),
        None => false,
    }
}

/// Lista leve de nomes de processos em execução (minúsculos) via ToolHelp.
/// Evita o scan completo do `sysinfo` no monitor de auto-boost, que corria a
/// cada 5 s mesmo durante o jogo.
#[cfg(windows)]
pub(crate) fn running_process_names() -> HashSet<String> {
    use std::mem::size_of;

    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Diagnostics::ToolHelp::{
        CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W,
        TH32CS_SNAPPROCESS,
    };

    let mut names = HashSet::new();

    unsafe {
        let Ok(snapshot) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return names;
        };

        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };

        if Process32FirstW(snapshot, &mut entry).is_ok() {
            loop {
                let len = entry
                    .szExeFile
                    .iter()
                    .position(|&c| c == 0)
                    .unwrap_or(entry.szExeFile.len());
                if len > 0 {
                    names.insert(
                        String::from_utf16_lossy(&entry.szExeFile[..len]).to_ascii_lowercase(),
                    );
                }
                if Process32NextW(snapshot, &mut entry).is_err() {
                    break;
                }
            }
        }

        let _ = CloseHandle(snapshot);
    }

    names
}

#[cfg(not(windows))]
pub(crate) fn running_process_names() -> HashSet<String> {
    HashSet::new()
}

#[cfg(windows)]
fn foreground_pid() -> Option<u32> {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    unsafe {
        let window = GetForegroundWindow();
        if window.0.is_null() {
            return None;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(window, Some(&mut pid as *mut u32));
        (pid != 0).then_some(pid)
    }
}

#[cfg(not(windows))]
fn foreground_pid() -> Option<u32> {
    None
}

#[cfg(windows)]
fn suspend_process(pid: u32) -> Result<(), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SUSPEND_RESUME};

    unsafe {
        let handle = OpenProcess(PROCESS_SUSPEND_RESUME, false, pid)
            .map_err(|e| format!("OpenProcess {}: {}", pid, e))?;

        let status = nt::NtSuspendProcess(handle);
        let _ = CloseHandle(handle);

        if status.0 < 0 {
            Err(format!("NtSuspendProcess {}: 0x{:08X}", pid, status.0 as u32))
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
fn suspend_process(_pid: u32) -> Result<(), String> {
    Err("Suspensão de processos só é suportada no Windows.".to_string())
}

#[cfg(windows)]
fn resume_process(pid: u32) -> Result<(), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_SUSPEND_RESUME};

    unsafe {
        let handle = OpenProcess(PROCESS_SUSPEND_RESUME, false, pid)
            .map_err(|e| format!("OpenProcess {}: {}", pid, e))?;

        let status = nt::NtResumeProcess(handle);
        let _ = CloseHandle(handle);

        if status.0 < 0 {
            Err(format!("NtResumeProcess {}: 0x{:08X}", pid, status.0 as u32))
        } else {
            Ok(())
        }
    }
}

#[cfg(not(windows))]
fn resume_process(_pid: u32) -> Result<(), String> {
    Err("Retoma de processos só é suportada no Windows.".to_string())
}

#[cfg(windows)]
fn empty_working_set(pid: u32) -> Result<(), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::EmptyWorkingSet;
    use windows::Win32::System::Threading::{
        OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SET_QUOTA,
    };

    unsafe {
        let handle = OpenProcess(
            PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SET_QUOTA,
            false,
            pid,
        )
        .map_err(|e| format!("OpenProcess {}: {}", pid, e))?;

        let result = EmptyWorkingSet(handle);
        let _ = CloseHandle(handle);

        result.map_err(|e| format!("EmptyWorkingSet {}: {}", pid, e))
    }
}

#[cfg(not(windows))]
fn empty_working_set(_pid: u32) -> Result<(), String> {
    Err("Limpeza de RAM só é suportada no Windows.".to_string())
}