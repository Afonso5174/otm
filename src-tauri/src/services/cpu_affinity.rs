// CPU affinity helpers for Game Profiles.
//
// Supports three modes:
//   * `all`      – every logical processor (Windows default)
//   * `physical` – one logical processor per physical core (disables SMT/HT)
//   * `custom`   – explicit list of logical processor indexes
//
// The original affinity mask is stored per PID so reverting a profile restores
// exactly what the game had before OTM touched it.

use std::collections::HashMap;
use std::sync::Mutex;

use lazy_static::lazy_static;
use serde::Serialize;

lazy_static! {
    static ref ORIGINAL_MASKS: Mutex<HashMap<u32, usize>> = Mutex::new(HashMap::new());
}

#[derive(Debug, Clone, Serialize)]
pub struct CpuTopology {
    pub logical_processors: u32,
    pub physical_cores: u32,
    pub logical_mask: u64,
    pub physical_mask: u64,
}

#[cfg(windows)]
fn system_info() -> (u32, usize) {
    use windows::Win32::System::SystemInformation::{GetSystemInfo, SYSTEM_INFO};

    unsafe {
        let mut info = SYSTEM_INFO::default();
        GetSystemInfo(&mut info);
        (
            info.dwNumberOfProcessors.max(1),
            info.dwActiveProcessorMask as usize,
        )
    }
}

#[cfg(windows)]
fn physical_core_masks() -> Vec<usize> {
    use windows::Win32::System::SystemInformation::{
        GetLogicalProcessorInformation, RelationProcessorCore,
        SYSTEM_LOGICAL_PROCESSOR_INFORMATION,
    };

    unsafe {
        let mut length = 0u32;
        let _ = GetLogicalProcessorInformation(None, &mut length);
        if length == 0 {
            return Vec::new();
        }

        let entry_size = std::mem::size_of::<SYSTEM_LOGICAL_PROCESSOR_INFORMATION>();
        let capacity = length as usize / entry_size;
        if capacity == 0 {
            return Vec::new();
        }

        let mut buffer = vec![SYSTEM_LOGICAL_PROCESSOR_INFORMATION::default(); capacity];
        if GetLogicalProcessorInformation(Some(buffer.as_mut_ptr()), &mut length).is_err() {
            return Vec::new();
        }

        let used = (length as usize / entry_size).min(buffer.len());
        buffer
            .iter()
            .take(used)
            .filter(|entry| entry.Relationship == RelationProcessorCore)
            .map(|entry| entry.ProcessorMask as usize)
            .filter(|mask| *mask != 0)
            .collect()
    }
}

pub fn topology() -> CpuTopology {
    #[cfg(windows)]
    {
        let (logical_processors, logical_mask) = system_info();
        let cores = physical_core_masks();

        let physical_cores = if cores.is_empty() {
            logical_processors
        } else {
            cores.len() as u32
        };

        // Keep only the first logical processor of every physical core.
        let physical_mask = if cores.is_empty() {
            logical_mask as u64
        } else {
            cores
                .iter()
                .fold(0usize, |acc, mask| acc | (mask & mask.wrapping_neg())) as u64
        };

        return CpuTopology {
            logical_processors,
            physical_cores,
            logical_mask: logical_mask as u64,
            physical_mask,
        };
    }

    #[cfg(not(windows))]
    {
        CpuTopology {
            logical_processors: 1,
            physical_cores: 1,
            logical_mask: 1,
            physical_mask: 1,
        }
    }
}

fn mask_for(mode: &str, cores: &[u32], topology: &CpuTopology) -> usize {
    match mode {
        "physical" => topology.physical_mask as usize,
        "custom" => {
            let mut mask = 0u64;
            for core in cores {
                if *core < 64 {
                    mask |= 1u64 << core;
                }
            }
            if mask == 0 {
                topology.logical_mask as usize
            } else {
                mask as usize
            }
        }
        _ => topology.logical_mask as usize,
    }
}

fn describe(mode: &str, mask: usize, topology: &CpuTopology) -> String {
    let count = mask.count_ones();
    match mode {
        "physical" => format!(
            "Affinity: {} physical core(s) (SMT/HT desativado).",
            count
        ),
        "custom" => format!("Affinity: {} núcleo(s) selecionado(s).", count),
        _ => format!(
            "Affinity: todos os {} processadores lógicos.",
            topology.logical_processors
        ),
    }
}

/// Applies an affinity mode to `pid`, remembering the previous mask.
#[cfg(windows)]
pub fn apply(pid: u32, mode: &str, cores: &[u32]) -> Result<String, String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{
        GetProcessAffinityMask, OpenProcess, SetProcessAffinityMask, PROCESS_QUERY_LIMITED_INFORMATION,
        PROCESS_SET_INFORMATION,
    };

    let topology = topology();
    unsafe {
        let handle = OpenProcess(
            PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION,
            false,
            pid,
        )
        .map_err(|e| format!("OpenProcess {}: {}", pid, e))?;

        let mut current_mask = 0usize;
        let mut system_mask = 0usize;
        let _ = GetProcessAffinityMask(handle, &mut current_mask, &mut system_mask);

        let target = mask_for(mode, cores, &topology);
        let result = SetProcessAffinityMask(handle, target);
        let _ = CloseHandle(handle);

        result.map_err(|e| format!("SetProcessAffinityMask {}: {}", pid, e))?;

        if current_mask != 0 {
            if let Ok(mut masks) = ORIGINAL_MASKS.lock() {
                masks.insert(pid, current_mask);
            }
        }

        Ok(describe(mode, target, &topology))
    }
}

/// Restores the affinity captured by [`apply`]. Falls back to all processors
/// when the original mask is unknown (e.g. the game restarted).
pub fn revert(pid: u32) -> String {
    #[cfg(windows)]
    {
        use windows::Win32::Foundation::CloseHandle;
        use windows::Win32::System::Threading::{
            OpenProcess, SetProcessAffinityMask, PROCESS_SET_INFORMATION,
        };

        let topology = topology();
        let stored = ORIGINAL_MASKS
            .lock()
            .ok()
            .and_then(|mut masks| masks.remove(&pid));

        let mask = stored.unwrap_or(topology.logical_mask as usize);

        unsafe {
            if let Ok(handle) = OpenProcess(PROCESS_SET_INFORMATION, false, pid) {
                let _ = SetProcessAffinityMask(handle, mask);
                let _ = CloseHandle(handle);
                return "Affinity original restaurada.".to_string();
            }
        }

        return "Não foi possível restaurar a affinity (processo já terminou).".to_string();
    }

    #[cfg(not(windows))]
    {
        let _ = pid;
        "CPU affinity só é suportada no Windows.".to_string()
    }
}

/// Forgets a PID without touching the process (used when a game exits).
pub fn forget(pid: u32) {
    if let Ok(mut masks) = ORIGINAL_MASKS.lock() {
        masks.remove(&pid);
    }
}
