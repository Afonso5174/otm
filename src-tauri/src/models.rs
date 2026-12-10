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

        Self {
            booster: Mutex::new(BoosterState {
                is_boosting: false,
                auto_boost: true,
                auto_boost_game: None,
                auto_paused_for: None,
                freed_memory_mb: 0,
                disabled_services: Vec::new(),
                suspended_processes: Vec::new(),
            }),
            sys: Mutex::new(sys),
            disks: Mutex::new(sysinfo::Disks::new_with_refreshed_list()),
            last_disk_refresh: Mutex::new(Instant::now()),
            game_profiles: vec![
                GameProfile { name: "FiveM".into(), process_name: "FiveM.exe".into(), category: "RP".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "GTA V".into(), process_name: "GTA5.exe".into(), category: "Open World".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Red Dead Redemption 2".into(), process_name: "RDR2.exe".into(), category: "Open World".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Valorant".into(), process_name: "VALORANT.exe".into(), category: "FPS".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "CS2".into(), process_name: "cs2.exe".into(), category: "FPS".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Fortnite".into(), process_name: "FortniteClient.exe".into(), category: "Battle Royale".into(), cpu_priority: 2, memory_limit: None },
                GameProfile { name: "Apex Legends".into(), process_name: "r5apex.exe".into(), category: "Battle Royale".into(), cpu_priority: 2, memory_limit: None },
                GameProfile { name: "League of Legends".into(), process_name: "LeagueClient.exe".into(), category: "MOBA".into(), cpu_priority: 2, memory_limit: None },
                GameProfile { name: "Dota 2".into(), process_name: "dota2.exe".into(), category: "MOBA".into(), cpu_priority: 2, memory_limit: None },
                GameProfile { name: "Overwatch 2".into(), process_name: "Overwatch.exe".into(), category: "FPS".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Call of Duty".into(), process_name: "ModernWarfare.exe".into(), category: "FPS".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Cyberpunk 2077".into(), process_name: "Cyberpunk2077.exe".into(), category: "Open World".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Elden Ring".into(), process_name: "eldenring.exe".into(), category: "Action RPG".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Rust".into(), process_name: "RustClient.exe".into(), category: "Survival".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Rainbow Six Siege".into(), process_name: "RainbowSix.exe".into(), category: "FPS".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "Destiny 2".into(), process_name: "destiny2.exe".into(), category: "FPS".into(), cpu_priority: 3, memory_limit: None },
                GameProfile { name: "PUBG".into(), process_name: "TslGame.exe".into(), category: "Battle Royale".into(), cpu_priority: 2, memory_limit: None },
                GameProfile { name: "World of Warcraft".into(), process_name: "WowClassic.exe".into(), category: "MMORPG".into(), cpu_priority: 1, memory_limit: Some(4096) },
                GameProfile { name: "Rocket League".into(), process_name: "RocketLeague.exe".into(), category: "Sports".into(), cpu_priority: 3, memory_limit: None },
            ],
        }
    }
}
