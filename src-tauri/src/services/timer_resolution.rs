// Windows timer resolution control.
//
// While Game Boost is active OTM requests a 0.5 ms system timer through
// `ntdll!NtSetTimerResolution`. A higher-resolution timer reduces scheduling
// granularity (smoother frame pacing) for games that rely on `Sleep`/timers.
// The previous resolution is restored as soon as the boost stops or the app
// exits, keeping the change reversible.

use std::sync::Mutex;

/// Resolution requested from Windows, in 100 ns units (5000 = 0.5000 ms).
const TARGET_RESOLUTION_100NS: u32 = 5_000;
const RESOLUTION_ACTIVE_MS: f64 = TARGET_RESOLUTION_100NS as f64 / 10_000.0;

/// Original resolution captured before the first request. `None` means OTM is
/// not currently holding a request.
static ORIGINAL_RESOLUTION: Mutex<Option<u32>> = Mutex::new(None);

#[cfg(windows)]
mod nt {
    use windows::Win32::Foundation::NTSTATUS;

    // Not part of the Win32 metadata; declared directly against ntdll.
    #[link(name = "ntdll", kind = "raw-dylib")]
    extern "system" {
        pub fn NtQueryTimerResolution(
            minimum: *mut u32,
            maximum: *mut u32,
            current: *mut u32,
        ) -> NTSTATUS;
        pub fn NtSetTimerResolution(
            desired: u32,
            set_resolution: u8,
            current: *mut u32,
        ) -> NTSTATUS;
    }
}

/// Requests a 0.5 ms timer resolution. Returns the resolution reported by
/// Windows, in milliseconds.
#[cfg(windows)]
pub fn enable() -> Result<f64, String> {
    unsafe {
        let mut minimum = 0u32;
        let mut maximum = 0u32;
        let mut current = 0u32;

        let query = nt::NtQueryTimerResolution(&mut minimum, &mut maximum, &mut current);
        if query.0 < 0 {
            return Err(format!(
                "NtQueryTimerResolution falhou (0x{:08X}).",
                query.0 as u32
            ));
        }

        if let Ok(mut slot) = ORIGINAL_RESOLUTION.lock() {
            if slot.is_none() {
                *slot = Some(current);
            }
        }

        let mut actual = 0u32;
        let status = nt::NtSetTimerResolution(TARGET_RESOLUTION_100NS, 1, &mut actual);
        if status.0 < 0 {
            return Err(format!(
                "NtSetTimerResolution falhou (0x{:08X}).",
                status.0 as u32
            ));
        }

        Ok(actual as f64 / 10_000.0)
    }
}

/// Releases OTM's timer request and restores the original resolution.
pub fn restore() {
    let Some(original) = ORIGINAL_RESOLUTION
        .lock()
        .ok()
        .and_then(|mut slot| slot.take())
    else {
        return;
    };

    #[cfg(windows)]
    unsafe {
        let mut actual = 0u32;
        let _ = nt::NtSetTimerResolution(original, 1, &mut actual);
    }
}

/// `(active, current_resolution_ms)` for the UI.
pub fn status() -> (bool, f64) {
    let active = ORIGINAL_RESOLUTION
        .lock()
        .map(|slot| slot.is_some())
        .unwrap_or(false);

    #[cfg(windows)]
    unsafe {
        let mut minimum = 0u32;
        let mut maximum = 0u32;
        let mut current = 0u32;
        let query = nt::NtQueryTimerResolution(&mut minimum, &mut maximum, &mut current);
        if query.0 >= 0 {
            return (active, current as f64 / 10_000.0);
        }
    }

    (active, if active { RESOLUTION_ACTIVE_MS } else { 0.0 })
}
