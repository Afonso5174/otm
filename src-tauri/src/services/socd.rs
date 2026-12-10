use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Mutex;
use std::thread;

use windows::Win32::Foundation::{HINSTANCE, LPARAM, LRESULT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    MapVirtualKeyW, SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_SCANCODE, MAPVK_VK_TO_VSC_EX, VIRTUAL_KEY,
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

const KEY_ESC_SCANCODE: u16 = 1;
const OTM_EXTRA_INFO: usize = 0x4F544D;

struct SocdRuntime {
    enabled: bool,
    binds: [u32; 4],      // [Left, Right, Up, Down]
    disable_bind: u32,     // Tecla que pausa enquanto premida (0 = desativada)
    esc_bind: u32,         // Tecla extra para ESC (0 = desativada)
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

unsafe fn send_scancode(scancode: u16, is_up: bool) {
    let mut flags = KEYEVENTF_SCANCODE;
    if is_up {
        flags |= KEYEVENTF_KEYUP;
    }

    let input = INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VIRTUAL_KEY(0),
                wScan: scancode,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: OTM_EXTRA_INFO,
            },
        },
    };

    SendInput(&[input], std::mem::size_of::<INPUT>() as i32);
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
            send_scancode(KEY_ESC_SCANCODE, is_up);
            return CallNextHookEx(HHOOK::default(), n_code, w_param, l_param);
        }

        // SOCD "Last Wins"
        if let Some(index) = rt.find_index(key) {
            let opp_index = SocdRuntime::opposing_index(index);
            let opp_vk = rt.binds[opp_index];
            let opp_scancode = MapVirtualKeyW(opp_vk, MAPVK_VK_TO_VSC_EX) as u16;

            if is_down {
                rt.real[index] = true;
                rt.virt[index] = true;
                if rt.real[opp_index] && rt.virt[opp_index] && !rt.disable_key_pressed {
                    send_scancode(opp_scancode, true);
                    rt.virt[opp_index] = false;
                }
            } else if is_up {
                rt.real[index] = false;
                rt.virt[index] = false;
                if rt.real[opp_index] && !rt.disable_key_pressed {
                    send_scancode(opp_scancode, false);
                    rt.virt[opp_index] = true;
                }
            }
        }
    }

    CallNextHookEx(HHOOK::default(), n_code, w_param, l_param)
}

pub fn set_socd(enabled: bool, binds: [u32; 4], disable_bind: u32, esc_bind: u32) {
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

fn start_hook_thread() {
    if THREAD_RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }

    thread::spawn(|| unsafe {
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