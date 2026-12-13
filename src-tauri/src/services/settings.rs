// Booster preferences that survive restarts (auto-purge + RAM threshold).

use serde::{Deserialize, Serialize};

use super::storage;

const FILE_NAME: &str = "settings.json";
pub const MIN_PURGE_THRESHOLD_MB: u64 = 512;
pub const DEFAULT_PURGE_THRESHOLD_MB: u64 = 2048;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct BoosterSettings {
    /// Trim background working sets when free RAM drops below the threshold
    /// while Game Boost is active.
    pub auto_purge: bool,
    pub purge_threshold_mb: u64,
}

impl Default for BoosterSettings {
    fn default() -> Self {
        Self {
            auto_purge: true,
            purge_threshold_mb: DEFAULT_PURGE_THRESHOLD_MB,
        }
    }
}

impl BoosterSettings {
    pub fn load() -> Self {
        let settings: Self = storage::read_json(FILE_NAME).unwrap_or_default();
        Self {
            auto_purge: settings.auto_purge,
            purge_threshold_mb: settings
                .purge_threshold_mb
                .clamp(MIN_PURGE_THRESHOLD_MB, 32 * 1024),
        }
    }

    pub fn save(&self) -> Result<(), String> {
        storage::write_json(
            FILE_NAME,
            &Self {
                auto_purge: self.auto_purge,
                purge_threshold_mb: self
                    .purge_threshold_mb
                    .clamp(MIN_PURGE_THRESHOLD_MB, 32 * 1024),
            },
        )
    }
}
