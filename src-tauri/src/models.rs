use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::time::Instant;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemStatus {
    pub cpu_usage: f32,
    pub memory_usage: u64,
    pub memory_total: u64,
    pub disk_usage: String,
    pub uptime: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameProfile {
    pub name: String,
    pub process_name: String,
    pub category: String,
    pub cpu_priority: i32,
    pub memory_limit: Option<u64>,
    /// `all` | `physical` | `custom` (see `services::cpu_affinity`).
    #[serde(default = "default_affinity_mode")]
    pub affinity_mode: String,
    /// Logical processor indexes used when `affinity_mode == "custom"`.
    #[serde(default)]
    pub affinity_cores: Vec<u32>,
}

fn default_affinity_mode() -> String {
    "all".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BoosterState {
    pub is_boosting: bool,
    /// Ativa o booster automaticamente quando um jogo conhecido arranca.
    pub auto_boost: bool,
    /// Nome do jogo que disparou o boost automático (None se foi manual).
    pub auto_boost_game: Option<String>,
    /// Jogo que o utilizador desativou manualmente; não volta a ativar
    /// automaticamente enquanto esse jogo estiver em execução.
    pub auto_paused_for: Option<String>,
    /// RAM física libertada na última limpeza (MB).
    pub freed_memory_mb: u64,
    /// Limpa working sets automaticamente quando a RAM livre cai abaixo do limite.
    pub auto_purge: bool,
    /// Limite de RAM livre (MB) que dispara o Auto-Purge.
    pub purge_threshold_mb: u64,
    pub disabled_services: Vec<String>,
    pub suspended_processes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServiceStatus {
    pub name: String,
    pub display_name: String,
    pub is_disabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GameDetectionResult {
    pub games: Vec<String>,
    pub overlays: Vec<String>,
    pub processes: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OptimizationInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub category: String,
    pub risk: String,
    pub requires_restart: bool,
    pub applied: bool,
    pub supported: bool,
}

pub struct AppState {
    pub booster: Mutex<BoosterState>,
    pub game_profiles: Vec<GameProfile>,
    pub sys: Mutex<sysinfo::System>,
    /// Lista de discos em cache. Enumerar discos a cada segundo é caro,
    /// por isso só é atualizada periodicamente.
    pub disks: Mutex<sysinfo::Disks>,
    pub last_disk_refresh: Mutex<Instant>,
}

impl Default for AppState {
    fn default() -> Self {
        // `new_all()` enumera processos, discos e redes desnecessariamente.
        // Só precisamos de CPU e memória para o dashboard.
        let mut sys = sysinfo::System::new_with_specifics(
            sysinfo::RefreshKind::nothing()
                .with_cpu(sysinfo::CpuRefreshKind::everything())
                .with_memory(sysinfo::MemoryRefreshKind::everything()),
        );
        sys.refresh_cpu_usage();
        sys.refresh_memory();

        let prefs = crate::services::settings::BoosterSettings::load();
        let profile = |name: &str,
                       process_name: &str,
                       category: &str,
                       cpu_priority: i32,
                       memory_limit: Option<u64>| GameProfile {
            name: name.to_string(),
            process_name: process_name.to_string(),
            category: category.to_string(),
            cpu_priority,
            memory_limit,
            affinity_mode: "all".to_string(),
            affinity_cores: Vec::new(),
        };

        Self {
            booster: Mutex::new(BoosterState {
                is_boosting: false,
                auto_boost: true,
                auto_boost_game: None,
                auto_paused_for: None,
                freed_memory_mb: 0,
                auto_purge: prefs.auto_purge,
                purge_threshold_mb: prefs.purge_threshold_mb,
                disabled_services: Vec::new(),
                suspended_processes: Vec::new(),
            }),
            sys: Mutex::new(sys),
            disks: Mutex::new(sysinfo::Disks::new_with_refreshed_list()),
            last_disk_refresh: Mutex::new(Instant::now()),
            game_profiles: vec![
                profile("FiveM", "FiveM.exe", "RP", 3, None),
                profile("GTA V", "GTA5.exe", "Open World", 3, None),
                profile("Red Dead Redemption 2", "RDR2.exe", "Open World", 3, None),
                profile("Valorant", "VALORANT.exe", "FPS", 3, None),
                profile("CS2", "cs2.exe", "FPS", 3, None),
                profile("Fortnite", "FortniteClient.exe", "Battle Royale", 2, None),
                profile("Apex Legends", "r5apex.exe", "Battle Royale", 2, None),
                profile("League of Legends", "LeagueClient.exe", "MOBA", 2, None),
                profile("Dota 2", "dota2.exe", "MOBA", 2, None),
                profile("Overwatch 2", "Overwatch.exe", "FPS", 3, None),
                profile("Call of Duty", "ModernWarfare.exe", "FPS", 3, None),
                profile("Cyberpunk 2077", "Cyberpunk2077.exe", "Open World", 3, None),
                profile("Elden Ring", "eldenring.exe", "Action RPG", 3, None),
                profile("Rust", "RustClient.exe", "Survival", 3, None),
                profile("Rainbow Six Siege", "RainbowSix.exe", "FPS", 3, None),
                profile("Destiny 2", "destiny2.exe", "FPS", 3, None),
                profile("PUBG", "TslGame.exe", "Battle Royale", 2, None),
                profile("World of Warcraft", "WowClassic.exe", "MMORPG", 1, Some(4096)),
                profile("Rocket League", "RocketLeague.exe", "Sports", 3, None),
            ],
        }
    }
}
