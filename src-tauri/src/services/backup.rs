// Export / import of the OTM tweak profile.
//
// The bundle records which optimizations are active, the booster settings and
// the custom whitelist. Importing it re-applies exactly that state, so a user
// can rebuild a machine (or share a known-good profile) in one click.

use std::collections::HashMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::{optimizations, settings, storage, whitelist};

pub const BUNDLE_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct ProfileBundle {
    pub version: u32,
    pub created_at: u64,
    pub optimizations: HashMap<String, bool>,
    pub booster: settings::BoosterSettings,
    pub whitelist: Vec<String>,
}

impl Default for ProfileBundle {
    fn default() -> Self {
        Self {
            version: BUNDLE_VERSION,
            created_at: 0,
            optimizations: HashMap::new(),
            booster: settings::BoosterSettings::default(),
            whitelist: Vec::new(),
        }
    }
}

pub fn build_bundle() -> ProfileBundle {
    let optimizations = optimizations::catalog()
        .into_iter()
        .map(|info| (info.id, info.applied))
        .collect();

    ProfileBundle {
        version: BUNDLE_VERSION,
        created_at: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|elapsed| elapsed.as_secs())
            .unwrap_or(0),
        optimizations,
        booster: settings::BoosterSettings::load(),
        whitelist: whitelist::load(),
    }
}

fn downloads_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(PathBuf::from)
        .map(|home| home.join("Downloads"))
        .filter(|dir| dir.exists())
        .unwrap_or_else(storage::otm_dir)
}

/// Writes the bundle to `Downloads\OTM\otm-profile-<timestamp>.json` and
/// returns the full path.
pub fn write_bundle(bundle: &ProfileBundle) -> Result<PathBuf, String> {
    let directory = downloads_dir().join("OTM");
    std::fs::create_dir_all(&directory)
        .map_err(|e| format!("Não foi possível criar a pasta de exportação: {}", e))?;

    let path = directory.join(format!("otm-profile-{}.json", bundle.created_at));
    let contents = serde_json::to_string_pretty(bundle)
        .map_err(|e| format!("Não foi possível serializar o perfil: {}", e))?;
    std::fs::write(&path, contents)
        .map_err(|e| format!("Não foi possível escrever o perfil: {}", e))?;

    Ok(path)
}

pub fn parse_bundle(json: &str) -> Result<ProfileBundle, String> {
    let bundle: ProfileBundle = serde_json::from_str(json)
        .map_err(|e| format!("Ficheiro de perfil inválido: {}", e))?;

    if bundle.version != BUNDLE_VERSION {
        return Err(format!(
            "Versão de perfil não suportada ({}). Esta versão do OTM espera a versão {}.",
            bundle.version, BUNDLE_VERSION
        ));
    }

    Ok(bundle)
}
