use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::thread;

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_TIME_CRITICAL,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX, VIRTUAL_KEY,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, DispatchMessageW, GetMessageW, PostThreadMessageW, SetWindowsHookExW,
    TranslateMessage, UnhookWindowsHookEx, HHOOK, KBDLLHOOKSTRUCT, LLKHF_INJECTED, MSG,
    WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT, WM_SYSKEYDOWN, WM_SYSKEYUP,
};

const DIR_LEFT: usize = 0;
const DIR_RIGHT: usize = 1;
const DIR_UP: usize = 2;
const DIR_DOWN: usize = 3;

const KEY_ESC_VK: u16 = 0x1B;
const KEY_ESC_SCANCODE: u16 = 1;
const OTM_EXTRA_INFO: usize = 0x4F544D;

struct SocdRuntime {
    enabled: bool,
    binds: [u32; 4],  // [Left, Right, Up, Down]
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
            binds: [0x41, 0x44, 0x57, 0x53], // A, D, W, S
            disable_bind: 0x45,              // E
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
}

static STATE: Mutex<SocdRuntime> = Mutex::new(SocdRuntime::new());
static SOCD_ACTIVE: AtomicBool = AtomicBool::new(false);
static THREAD_RUNNING: AtomicBool = AtomicBool::new(false);
static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);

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
    let mut out_buf = [INPUT::default(); 2];
    let mut out_len = 0usize;
    let mut suppress_original = false;

    if let Ok(mut rt) = STATE.lock() {
        if !rt.enabled {
            return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
        }

        // Tecla de suspensão temporária (ex: 'E')
        if rt.disable_bind != 0 && key == rt.disable_bind {
            rt.disable_key_pressed = is_down;
            return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
        }

        // Remap de ESC
        if rt.esc_bind != 0 && key == rt.esc_bind {
            out_buf[0] = build_key_input(KEY_ESC_VK as u32, KEY_ESC_SCANCODE as u32, is_up);
            out_len = 1;
            suppress_original = true;
        } else if let Some(index) = rt.find_index(key) {
            let opp_index = SocdRuntime::opposing_index(index);
            let cur_vk = rt.binds[index];
            let opp_vk = rt.binds[opp_index];
            let cur_sc = MapVirtualKeyW(cur_vk, MAPVK_VK_TO_VSC_EX);
            let opp_sc = MapVirtualKeyW(opp_vk, MAPVK_VK_TO_VSC_EX);

            if is_down {
                // Ignorar auto-repeat do Windows quando a tecla já está fisicamente premida
                if rt.real[index] {
                    suppress_original = true;
                } else {
                    rt.real[index] = true;

                    if rt.disable_key_pressed {
                        rt.virt[index] = true;
                        out_buf[0] = build_key_input(cur_vk, cur_sc, false);
                        out_len = 1;
                        suppress_original = true;
                    } else {
                        // Last Wins atómico: solta a oposta (se ativa) e prime a nova no mesmo SendInput
                        if rt.real[opp_index] && rt.virt[opp_index] {
                            out_buf[out_len] = build_key_input(opp_vk, opp_sc, true);
                            out_len += 1;
                            rt.virt[opp_index] = false;
                        }
                        if !rt.virt[index] {
                            out_buf[out_len] = build_key_input(cur_vk, cur_sc, false);
                            out_len += 1;
                            rt.virt[index] = true;
                        }
                        suppress_original = true;
                    }
                }
            } else if is_up {
                rt.real[index] = false;

                if rt.virt[index] {
                    out_buf[out_len] = build_key_input(cur_vk, cur_sc, true);
                    out_len += 1;
                    rt.virt[index] = false;
                }

                // Se a oposta ainda estiver fisicamente segura, reativa-a imediatamente
                if rt.real[opp_index] && !rt.virt[opp_index] && !rt.disable_key_pressed {
                    out_buf[out_len] = build_key_input(opp_vk, opp_sc, false);
                    out_len += 1;
                    rt.virt[opp_index] = true;
                }

                suppress_original = true;
            }
        }
    }

    // Enviar fora do Mutex para libertar o lock antes da chamada Win32
    if out_len > 0 {
        send_inputs(&out_buf[..out_len]);
    }

    if suppress_original {
        LRESULT(1)
    } else {
        CallNextHookEx(HHOOK::default(), n_code, w_param, l_param)
    }
}

pub fn set_socd(enabled: bool, binds: [u32; 4], disable_bind: u32, esc_bind: u32) {
    // Antes de alterar estado ou desligar, liberta eventuais teclas virtuais presas
    release_stuck_virtual_keys();

    if let Ok(mut rt) = STATE.lock() {
        rt.enabled = enabled;
        rt.binds = binds;
        rt.disable_bind = disable_bind;
        rt.esc_bind = esc_bind;
        rt.reset_keys();
    }

    SOCD_ACTIVE.store(enabled, Ordering::SeqCst);

    if enabled {
        start_hook_thread();
    } else {
        stop_socd();
    }
}

fn release_stuck_virtual_keys() {
    let mut to_release = [INPUT::default(); 4];
    let mut count = 0usize;

    if let Ok(mut rt) = STATE.lock() {
        for i in 0..4 {
            if rt.virt[i] {
                let vk = rt.binds[i];
                let sc = unsafe { MapVirtualKeyW(vk, MAPVK_VK_TO_VSC_EX) };
                to_release[count] = build_key_input(vk, sc, true);
                count += 1;
                rt.virt[i] = false;
            }
        }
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
    });
}

pub fn stop_socd() {
    SOCD_ACTIVE.store(false, Ordering::SeqCst);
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