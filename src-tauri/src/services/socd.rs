use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Mutex, RwLock};
use std::thread;
use std::time::Duration;

use windows::core::{HSTRING, PWSTR};
use windows::Win32::Foundation::{CloseHandle, HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    AvRevertMmThreadCharacteristics, AvSetMmThreadCharacteristicsW, AvSetMmThreadPriority,
    GetCurrentThread, GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW,
    SetThreadInformation, SetThreadPriority, AVRT_PRIORITY_CRITICAL, PROCESS_NAME_WIN32,
    PROCESS_QUERY_LIMITED_INFORMATION, THREAD_POWER_THROTTLING_CURRENT_VERSION,
    THREAD_POWER_THROTTLING_EXECUTION_SPEED, THREAD_POWER_THROTTLING_STATE,
    THREAD_PRIORITY_TIME_CRITICAL, ThreadPowerThrottling,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetForegroundWindow, GetMessageW, GetWindowThreadProcessId,
    PostThreadMessageW, SetWindowsHookExW, TranslateMessage, UnhookWindowsHookEx, HHOOK,
    KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use super::process_manager;

const DIR_LEFT: usize = 0;
const DIR_RIGHT: usize = 1;
const DIR_UP: usize = 2;
const DIR_DOWN: usize = 3;

const KEY_ESC_VK: u16 = 0x1B;
const KEY_ESC_SCANCODE: u16 = 1;
const OTM_EXTRA_INFO: usize = 0x4F544D;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct KeyStroke {
    vk: u32,
    scancode_ex: u32,
    is_down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct EventOutcome {
    pass_original: bool,
    strokes: [Option<KeyStroke>; 2],
}

impl EventOutcome {
    const fn pass() -> Self {
        Self {
            pass_original: true,
            strokes: [None, None],
        }
    }

    const fn suppress() -> Self {
        Self {
            pass_original: false,
            strokes: [None, None],
        }
    }
}

struct SocdRuntime {
    enabled: bool,
    /// Só aplicar SOCD quando o jogo está em primeiro plano.
    game_only: bool,
    foreground_is_game: bool,
    binds: [u32; 4],   // [Left, Right, Up, Down]
    scans: [u32; 4],   // MAPVK_VK_TO_VSC_EX em cache (evita syscall no hook)
    disable_bind: u32, // Tecla que pausa enquanto premida (0 = desativada)
    esc_bind: u32,     // Tecla extra para ESC (0 = desativada)
    real: [bool; 4],
    virt: [bool; 4],
    disable_key_pressed: bool,
}

impl SocdRuntime {
    const fn new() -> Self {
        Self {
            enabled: false,
            game_only: true,
            foreground_is_game: false,
            binds: [0x41, 0x44, 0x57, 0x53], // A, D, W, S
            scans: [0; 4],
            disable_bind: 0x45, // E
            esc_bind: 0,
            real: [false; 4],
            virt: [false; 4],
            disable_key_pressed: false,
        }
    }

    fn reset_keys(&mut self) {
        self.real = [false; 4];
        self.virt = [false; 4];
        self.disable_key_pressed = false;
    }

    /// Limpa o estado e recolhe keyups para libertar teclas virtuais que o
    /// jogo/OS ainda pense estarem premidas. O envio é feito fora do lock.
    fn collect_releases_and_reset(&mut self, out: &mut [INPUT; 4]) -> usize {
        let mut count = 0usize;
        for i in 0..4 {
            if self.virt[i] {
                out[count] = build_key_input(self.binds[i], self.scans[i], true);
                count += 1;
            }
        }
        self.reset_keys();
        count
    }

    fn find_index(&self, vk: u32) -> Option<usize> {
        self.binds.iter().position(|&b| b == vk)
    }

    fn opposing_index(idx: usize) -> usize {
        match idx {
            DIR_LEFT => DIR_RIGHT,
            DIR_RIGHT => DIR_LEFT,
            DIR_UP => DIR_DOWN,
            DIR_DOWN => DIR_UP,
            _ => unreachable!(),
        }
    }

    fn key_stroke(&self, index: usize, is_down: bool) -> KeyStroke {
        KeyStroke {
            vk: self.binds[index],
            scancode_ex: self.scans[index],
            is_down,
        }
    }

    /// Decide o que fazer com uma tecla sem chamar Win32.
    ///
    /// Quando o evento original já produz o resultado certo (ex.: premir uma
    /// direção sem conflito, ou largá-la sem reativar a oposta), devolvemo-lo
    /// intacto (`pass_original`) para evitar a ida-e-volta pelo `SendInput`.
    /// Só há injeção quando o SOCD precisa mesmo de substituir/gerar eventos.
    fn process_event(&mut self, key: u32, is_down: bool) -> EventOutcome {
        if !self.enabled || (self.game_only && !self.foreground_is_game) {
            return EventOutcome::pass();
        }

        // Tecla de suspensão temporária (ex: 'E')
        if self.disable_bind != 0 && key == self.disable_bind {
            self.disable_key_pressed = is_down;
            return EventOutcome::pass();
        }

        // Remap de ESC
        if self.esc_bind != 0 && key == self.esc_bind {
            return EventOutcome {
                pass_original: false,
                strokes: [
                    Some(KeyStroke {
                        vk: KEY_ESC_VK as u32,
                        scancode_ex: KEY_ESC_SCANCODE as u32,
                        is_down,
                    }),
                    None,
                ],
            };
        }

        let Some(index) = self.find_index(key) else {
            return EventOutcome::pass();
        };
        let opp_index = Self::opposing_index(index);

        if is_down {
            // Ignorar auto-repeat do Windows quando a tecla já está fisicamente premida
            if self.real[index] {
                return EventOutcome::suppress();
            }

            self.real[index] = true;

            if self.disable_key_pressed {
                self.virt[index] = true;
                return EventOutcome::pass();
            }

            // Conflito: o evento físico original segue para o jogo (sem
            // supressão + re-injeção dupla) e injetamos apenas a libertação da
            // direção oposta. Menos eventos sintéticos = menos latência.
            if self.real[opp_index] && self.virt[opp_index] {
                self.virt[opp_index] = false;
                self.virt[index] = true;
                return EventOutcome {
                    pass_original: true,
                    strokes: [Some(self.key_stroke(opp_index, false)), None],
                };
            }

            self.virt[index] = true;
            // Sem conflito: o keydown original já serve.
            EventOutcome::pass()
        } else {
            self.real[index] = false;

            let had_virt = self.virt[index];
            let reactivate_opp = self.real[opp_index]
                && !self.virt[opp_index]
                && !self.disable_key_pressed;

            if !had_virt && !reactivate_opp {
                return EventOutcome::suppress();
            }

            if had_virt {
                self.virt[index] = false;
            }

            if reactivate_opp {
                self.virt[opp_index] = true;
                // Injeta apenas o keydown da direção oposta. Se a tecla que
                // estamos a largar estava ativa, o keyup físico original serve.
                return EventOutcome {
                    pass_original: had_virt,
                    strokes: [Some(self.key_stroke(opp_index, true)), None],
                };
            }

            // Só precisamos de largar a tecla atual: o keyup original já serve.
            EventOutcome::pass()
        }
    }
}

static STATE: Mutex<SocdRuntime> = Mutex::new(SocdRuntime::new());
static SOCD_ACTIVE: AtomicBool = AtomicBool::new(false);
static GAME_ONLY: AtomicBool = AtomicBool::new(true);
static FOREGROUND_IS_GAME: AtomicBool = AtomicBool::new(false);
static THREAD_RUNNING: AtomicBool = AtomicBool::new(false);
static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static GAME_PROFILES: RwLock<Vec<String>> = RwLock::new(Vec::new());
static MONITOR_STARTED: AtomicBool = AtomicBool::new(false);

/// Teclas que o hook precisa de tratar: [Left, Right, Up, Down, disable, esc].
/// Qualquer outra tecla sai imediatamente sem lock nem lógica SOCD.
static WATCHED_KEYS: [AtomicU32; 6] = [
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
    AtomicU32::new(0),
];

fn is_watched_key(key: u32) -> bool {
    WATCHED_KEYS
        .iter()
        .any(|slot| slot.load(Ordering::Relaxed) == key)
}

/// Launchers/overlays que não devem contar como "jogo em foco" quando o
/// fallback por pasta de instalação é usado.
const LAUNCHER_NAMES: &[&str] = &[
    "steam.exe",
    "steamwebhelper.exe",
    "epicgameslauncher.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "battle.net.exe",
    "eadesktop.exe",
    "origin.exe",
    "ubisoftconnect.exe",
    "upc.exe",
    "galaxyclient.exe",
    "rockstargameslauncher.exe",
    "socialclubhelper.exe",
    "xboxapp.exe",
    "gamingservices.exe",
    "gamingservicesnet.exe",
];

fn classify_foreground_is_game(profiles: &[String]) -> bool {
    unsafe {
        let window = GetForegroundWindow();
        if window.0.is_null() {
            return false;
        }

        let mut pid = 0u32;
        GetWindowThreadProcessId(window, Some(&mut pid));
        if pid == 0 {
            return false;
        }

        let mut name = String::new();
        let mut path: Option<String> = None;

        if let Ok(handle) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) {
            let mut buf = [0u16; 1024];
            let mut len = buf.len() as u32;
            if QueryFullProcessImageNameW(
                handle,
                PROCESS_NAME_WIN32,
                PWSTR(buf.as_mut_ptr()),
                &mut len,
            )
            .is_ok()
            {
                if let Ok(full) = String::from_utf16(&buf[..len as usize]) {
                    let lower = full.to_ascii_lowercase();
                    name = lower
                        .rsplit(['\\', '/'])
                        .next()
                        .unwrap_or("")
                        .to_string();
                    path = Some(lower);
                }
            }
            let _ = CloseHandle(handle);
        }

        // Fallback se o processo estiver protegido e não permitir abrir handle.
        if name.is_empty() {
            let mut sys = sysinfo::System::new();
            let sys_pid = sysinfo::Pid::from_u32(pid);
            sys.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[sys_pid]), false);
            if let Some(process) = sys.process(sys_pid) {
                name = process.name().to_string_lossy().to_ascii_lowercase();
            }
        }

        if name.is_empty() {
            return false;
        }

        if profiles
            .iter()
            .any(|profile| process_manager::process_matches_profile(&name, profile))
        {
            return true;
        }

        if LAUNCHER_NAMES.contains(&name.as_str()) {
            return false;
        }

        path.as_deref()
            .map(|full| process_manager::is_game_or_launcher_path(Path::new(full)))
            .unwrap_or(false)
    }
}

fn update_foreground_game_state(in_game: bool) {
    let mut to_release = [INPUT::default(); 4];
    let mut count = 0usize;

    if let Ok(mut rt) = STATE.lock() {
        FOREGROUND_IS_GAME.store(in_game, Ordering::SeqCst);
        if rt.foreground_is_game == in_game {
            return;
        }
        rt.foreground_is_game = in_game;
        // Ao trocar de foco, libertar teclas virtuais e recomeçar do zero para
        // não deixar teclas presas nem estado Last-Wins antigo.
        count = rt.collect_releases_and_reset(&mut to_release);
    }

    if count > 0 {
        unsafe {
            send_inputs(&to_release[..count]);
        }
    }
}

fn start_foreground_monitor() {
    if MONITOR_STARTED.swap(true, Ordering::SeqCst) {
        return;
    }

    thread::spawn(|| {
        let mut last_window = usize::MAX;

        loop {
            if !SOCD_ACTIVE.load(Ordering::Relaxed) || !GAME_ONLY.load(Ordering::Relaxed) {
                last_window = usize::MAX;
                thread::sleep(Duration::from_millis(150));
                continue;
            }

            let window = unsafe { GetForegroundWindow().0 as usize };
            if window != last_window {
                last_window = window;
                let profiles = GAME_PROFILES
                    .read()
                    .map(|list| list.clone())
                    .unwrap_or_default();
                let in_game = classify_foreground_is_game(&profiles);
                update_foreground_game_state(in_game);
            }

            thread::sleep(Duration::from_millis(50));
        }
    });
}

fn build_key_input(vk: u32, scancode_ex: u32, is_up: bool) -> INPUT {
    let mut flags = KEYEVENTF_SCANCODE;
    if is_up {
        flags |= KEYEVENTF_KEYUP;
    }
    // Teclas estendidas (setas, Insert, Delete, Home, End, PageUp/Down, R-Ctrl/R-Alt)
    // devolvem prefixo 0xE0 ou 0xE1 em MAPVK_VK_TO_VSC_EX.
    if (scancode_ex & 0xFF00) == 0xE000 || (scancode_ex & 0xFF00) == 0xE100 {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }

    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(vk as u16),
                wScan: (scancode_ex & 0xFF) as u16,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OTM_EXTRA_INFO,
            },
        },
    }
}

unsafe fn send_inputs(inputs: &[INPUT]) {
    if !inputs.is_empty() {
        SendInput(inputs, std::mem::size_of::<INPUT>() as i32);
    }
}

unsafe extern "system" fn low_level_keyboard_proc(
    n_code: i32,
    w_param: WPARAM,
    l_param: LPARAM,
) -> LRESULT {
    if n_code < 0 || !SOCD_ACTIVE.load(Ordering::Relaxed) {
        return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
    }

    // Fora do jogo em foco: sair sem lock nem qualquer trabalho (só atomics).
    if GAME_ONLY.load(Ordering::Relaxed) && !FOREGROUND_IS_GAME.load(Ordering::Relaxed) {
        return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
    }

    let kb = &*(l_param.0 as *const KBDLLHOOKSTRUCT);

    // Ignorar eventos injetados por nós próprios ou por outro software
    if (kb.flags.0 & LLKHF_INJECTED.0) != 0 || kb.dwExtraInfo == OTM_EXTRA_INFO {
        return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
    }

    let msg = w_param.0 as u32;
    let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
    let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;

    if !is_down && !is_up {
        return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
    }

    let key = kb.vkCode;
    // Teclas não configuradas passam intactas sem tocar no Mutex.
    if !is_watched_key(key) {
        return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
    }

    let outcome = match STATE.lock() {
        Ok(mut rt) => rt.process_event(key, is_down),
        Err(_) => EventOutcome::pass(),
    };

    let mut out_buf = [INPUT::default(); 2];
    let mut out_len = 0usize;
    for stroke in outcome.strokes.iter().flatten() {
        out_buf[out_len] = build_key_input(stroke.vk, stroke.scancode_ex, !stroke.is_down);
        out_len += 1;
    }

    // Enviar fora do Mutex para libertar o lock antes da chamada Win32
    if out_len > 0 {
        send_inputs(&out_buf[..out_len]);
    }

    if outcome.pass_original {
        CallNextHookEx(HHOOK::default(), n_code, w_param, l_param)
    } else {
        LRESULT(1)
    }
}

pub fn set_socd(
    enabled: bool,
    binds: [u32; 4],
    disable_bind: u32,
    esc_bind: u32,
    game_only: bool,
    game_profiles: Vec<String>,
) {
    // Antes de alterar estado ou desligar, liberta eventuais teclas virtuais presas
    release_stuck_virtual_keys();

    // Resolver scan codes uma única vez fora do hook (sem syscalls no caminho de input)
    let scans = binds.map(|vk| unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC_EX) });

    if let Ok(mut profiles) = GAME_PROFILES.write() {
        *profiles = game_profiles;
    }
    GAME_ONLY.store(game_only, Ordering::SeqCst);

    let watched = [
        binds[0], binds[1], binds[2], binds[3], disable_bind, esc_bind,
    ];
    for (slot, vk) in WATCHED_KEYS.iter().zip(watched) {
        slot.store(vk, Ordering::Release);
    }

    let foreground_is_game = if enabled && game_only {
        let profiles = GAME_PROFILES
            .read()
            .map(|list| list.clone())
            .unwrap_or_default();
        classify_foreground_is_game(&profiles)
    } else {
        false
    };

    if let Ok(mut rt) = STATE.lock() {
        rt.enabled = enabled;
        rt.game_only = game_only;
        rt.foreground_is_game = foreground_is_game;
        rt.binds = binds;
        rt.scans = scans;
        rt.disable_bind = disable_bind;
        rt.esc_bind = esc_bind;
        rt.reset_keys();
    }

    FOREGROUND_IS_GAME.store(foreground_is_game, Ordering::SeqCst);
    SOCD_ACTIVE.store(enabled, Ordering::SeqCst);

    if enabled {
        if game_only {
            start_foreground_monitor();
        }
        start_hook_thread();
    } else {
        stop_socd();
    }
}

fn release_stuck_virtual_keys() {
    let mut to_release = [INPUT::default(); 4];
    let mut count = 0usize;

    if let Ok(mut rt) = STATE.lock() {
        count = rt.collect_releases_and_reset(&mut to_release);
    }

    if count > 0 {
        unsafe {
            send_inputs(&to_release[..count]);
        }
    }
}

fn start_hook_thread() {
    if THREAD_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }

    thread::spawn(|| unsafe {
        // Agendar como tarefa "Games" do MMCSS e desativar power throttling:
        // reduz o tempo de wake do hook quando o jogo está a saturar a CPU.
        let task_name = HSTRING::from("Games");
        let mut task_index = 0u32;
        let mmcss = AvSetMmThreadCharacteristicsW(&task_name, &mut task_index).ok();
        if let Some(handle) = mmcss {
            let _ = AvSetMmThreadPriority(handle, AVRT_PRIORITY_CRITICAL);
        }

        let throttle = THREAD_POWER_THROTTLING_STATE {
            Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
            ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: 0,
        };
        let _ = SetThreadInformation(
            GetCurrentThread(),
            ThreadPowerThrottling,
            &throttle as *const _ as *const core::ffi::c_void,
            std::mem::size_of::<THREAD_POWER_THROTTLING_STATE>() as u32,
        );

        // Prioridade máxima para evitar qualquer atraso de input durante o jogo
        let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);

        let tid = GetCurrentThreadId();
        HOOK_THREAD_ID.store(tid, Ordering::SeqCst);

        let hmod: HINSTANCE = GetModuleHandleW(None)
            .map(HINSTANCE::from)
            .unwrap_or_default();

        let Ok(hook) = SetWindowsHookExW(WH_KEYBOARD_LL, Some(low_level_keyboard_proc), hmod, 0)
        else {
            HOOK_THREAD_ID.store(0, Ordering::SeqCst);
            THREAD_RUNNING.store(false, Ordering::SeqCst);
            SOCD_ACTIVE.store(false, Ordering::SeqCst);
            return;
        };

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        let _ = UnhookWindowsHookEx(hook);
        HOOK_THREAD_ID.store(0, Ordering::SeqCst);
        THREAD_RUNNING.store(false, Ordering::SeqCst);

        if let Some(handle) = mmcss {
            let _ = AvRevertMmThreadCharacteristics(handle);
        }
    });
}

pub fn stop_socd() {
    SOCD_ACTIVE.store(false, Ordering::SeqCst);
    FOREGROUND_IS_GAME.store(false, Ordering::SeqCst);
    if let Ok(mut rt) = STATE.lock() {
        rt.foreground_is_game = false;
    }
    release_stuck_virtual_keys();
    if let Ok(mut rt) = STATE.lock() {
        rt.enabled = false;
        rt.reset_keys();
    }
    let tid = HOOK_THREAD_ID.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    }
}

pub fn is_socd_active() -> bool {
    SOCD_ACTIVE.load(Ordering::SeqCst)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VK_A: u32 = 0x41;
    const VK_D: u32 = 0x44;
    const VK_E: u32 = 0x45;
    const VK_P: u32 = 0x50;

    fn runtime() -> SocdRuntime {
        let mut rt = SocdRuntime::new();
        rt.enabled = true;
        rt.game_only = false;
        rt.foreground_is_game = true;
        rt.scans = [0x1E, 0x20, 0x11, 0x1F];
        rt
    }

    fn down(rt: &mut SocdRuntime, vk: u32) -> EventOutcome {
        rt.process_event(vk, true)
    }

    fn up(rt: &mut SocdRuntime, vk: u32) -> EventOutcome {
        rt.process_event(vk, false)
    }

    fn stroke(vk: u32, is_down: bool) -> Option<KeyStroke> {
        let scan = match vk {
            VK_A => 0x1E,
            VK_D => 0x20,
            _ => 0,
        };
        Some(KeyStroke {
            vk,
            scancode_ex: scan,
            is_down,
        })
    }

    #[test]
    fn single_direction_passes_through_without_injection() {
        let mut rt = runtime();

        let press = down(&mut rt, VK_A);
        assert!(press.pass_original);
        assert_eq!(press.strokes, [None, None]);

        let release = up(&mut rt, VK_A);
        assert!(release.pass_original);
        assert_eq!(release.strokes, [None, None]);
        assert_eq!(rt.real, [false; 4]);
        assert_eq!(rt.virt, [false; 4]);
    }

    #[test]
    fn last_wins_passes_original_and_injects_only_opposite() {
        let mut rt = runtime();
        assert!(down(&mut rt, VK_A).pass_original);

        let press_d = down(&mut rt, VK_D);
        assert!(press_d.pass_original);
        assert_eq!(press_d.strokes, [stroke(VK_A, false), None]);
        assert!(rt.real[DIR_LEFT] && !rt.virt[DIR_LEFT]);
        assert!(rt.real[DIR_RIGHT] && rt.virt[DIR_RIGHT]);

        let release_d = up(&mut rt, VK_D);
        assert!(release_d.pass_original);
        assert_eq!(release_d.strokes, [stroke(VK_A, true), None]);
        assert!(rt.real[DIR_LEFT] && rt.virt[DIR_LEFT]);
        assert!(!rt.real[DIR_RIGHT] && !rt.virt[DIR_RIGHT]);

        let release_a = up(&mut rt, VK_A);
        assert!(release_a.pass_original);
        assert_eq!(rt.virt, [false; 4]);
    }

    #[test]
    fn releasing_suppressed_key_is_swallowed() {
        let mut rt = runtime();
        down(&mut rt, VK_A);
        down(&mut rt, VK_D);

        let release_a = up(&mut rt, VK_A);
        assert!(!release_a.pass_original);
        assert_eq!(release_a.strokes, [None, None]);
        assert!(!rt.real[DIR_LEFT] && !rt.virt[DIR_LEFT]);
        assert!(rt.real[DIR_RIGHT] && rt.virt[DIR_RIGHT]);

        let release_d = up(&mut rt, VK_D);
        assert!(release_d.pass_original);
        assert_eq!(rt.virt, [false; 4]);
    }

    #[test]
    fn auto_repeat_is_suppressed() {
        let mut rt = runtime();
        assert!(down(&mut rt, VK_A).pass_original);

        let repeat = down(&mut rt, VK_A);
        assert!(!repeat.pass_original);
        assert_eq!(repeat.strokes, [None, None]);
    }

    #[test]
    fn disable_key_pauses_socd_without_injection() {
        let mut rt = runtime();

        assert!(down(&mut rt, VK_E).pass_original);
        assert!(rt.disable_key_pressed);

        let a = down(&mut rt, VK_A);
        let d = down(&mut rt, VK_D);
        assert!(a.pass_original && a.strokes == [None, None]);
        assert!(d.pass_original && d.strokes == [None, None]);
        assert!(rt.virt[DIR_LEFT] && rt.virt[DIR_RIGHT]);

        assert!(up(&mut rt, VK_E).pass_original);
        assert!(!rt.disable_key_pressed);
        assert!(up(&mut rt, VK_A).pass_original);
        assert_eq!(rt.virt, [false, true, false, false]);
        assert!(up(&mut rt, VK_D).pass_original);
        assert_eq!(rt.virt, [false; 4]);
    }

    #[test]
    fn esc_bind_is_remapped() {
        let mut rt = runtime();
        rt.esc_bind = VK_P;

        let press = down(&mut rt, VK_P);
        assert!(!press.pass_original);
        assert_eq!(
            press.strokes[0],
            Some(KeyStroke {
                vk: KEY_ESC_VK as u32,
                scancode_ex: KEY_ESC_SCANCODE as u32,
                is_down: true,
            })
        );

        let release = up(&mut rt, VK_P);
        assert_eq!(
            release.strokes[0],
            Some(KeyStroke {
                vk: KEY_ESC_VK as u32,
                scancode_ex: KEY_ESC_SCANCODE as u32,
                is_down: false,
            })
        );
    }

    #[test]
    fn unrelated_key_passes_through() {
        let mut rt = runtime();
        let out = down(&mut rt, 0x20);
        assert!(out.pass_original);
        assert_eq!(out.strokes, [None, None]);
    }

    #[test]
    fn game_only_ignores_events_outside_game() {
        let mut rt = runtime();
        rt.game_only = true;
        rt.foreground_is_game = false;

        let out = down(&mut rt, VK_A);
        assert!(out.pass_original);
        assert_eq!(out.strokes, [None, None]);
        assert!(!rt.real[DIR_LEFT]);
        assert!(!rt.virt[DIR_LEFT]);

        rt.foreground_is_game = true;
        let out = down(&mut rt, VK_A);
        assert!(out.pass_original);
        assert!(rt.real[DIR_LEFT]);
        assert!(rt.virt[DIR_LEFT]);
    }

    #[test]
    fn profile_matching_handles_launcher_variants() {
        assert!(process_manager::process_matches_profile(
            "fivem.exe",
            "FiveM.exe"
        ));
        assert!(process_manager::process_matches_profile(
            "fivem_gtaprocess.exe",
            "FiveM.exe"
        ));
        assert!(process_manager::process_matches_profile(
            "fortniteclient-win64-shipping.exe",
            "FortniteClient.exe"
        ));
        assert!(!process_manager::process_matches_profile(
            "steam.exe",
            "FiveM.exe"
        ));
    }
}