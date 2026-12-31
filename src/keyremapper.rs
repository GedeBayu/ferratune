//! KeyRemapper tab backend: global keyboard hook, simple/combo mappings,
//! Copilot -> Right Ctrl TAP latch, auto-pause while Valorant runs.
//! Logic ported from the user's KeyRemapper.

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct KeyMapping {
    pub from: String,
    pub to: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub struct RemapProfile {
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub copilot_to_ctrl: bool,
    #[serde(default = "default_true")]
    pub auto_pause_valorant: bool,
    #[serde(default)]
    pub simple_mappings: Vec<KeyMapping>,
    #[serde(default)]
    pub combo_mappings: Vec<KeyMapping>,
}

impl Default for RemapProfile {
    fn default() -> Self {
        Self {
            enabled: true,
            copilot_to_ctrl: true,
            auto_pause_valorant: true,
            simple_mappings: Vec::new(),
            combo_mappings: Vec::new(),
        }
    }
}

fn profile_path() -> Option<std::path::PathBuf> {
    dirs::data_local_dir().map(|d| d.join("FerraTune").join("keyremapper-profile.json"))
}

pub fn load_profile() -> RemapProfile {
    profile_path()
        .and_then(|p| std::fs::read_to_string(p).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

pub fn save_profile(profile: &RemapProfile) {
    if let Some(path) = profile_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(text) = serde_json::to_string_pretty(profile) {
            let _ = std::fs::write(path, text);
        }
    }
}

pub struct Engine {
    profile: RemapProfile,
    simple_map: HashMap<i32, i32>,
    simple_active: HashSet<i32>,
    combo_map: HashMap<i32, Vec<i32>>,
    combo_active: HashSet<i32>,
    #[cfg_attr(not(windows), allow(dead_code))]
    combo_last: HashMap<i32, u64>,
    win_pending: bool,
    shift_pending: bool,
    win_flushed: bool,
    copilot_active: bool,
    #[allow(dead_code)]
    f23_down_tick: u64,
    used_while_active: bool,
    ctrl_latched: bool,
    latched_key: i32,
    cancel_tap: bool,
}

impl Engine {
    fn new(profile: RemapProfile) -> Self {
        let mut engine = Self {
            profile: RemapProfile::default(),
            simple_map: HashMap::new(),
            simple_active: HashSet::new(),
            combo_map: HashMap::new(),
            combo_active: HashSet::new(),
            combo_last: HashMap::new(),
            win_pending: false,
            shift_pending: false,
            win_flushed: false,
            copilot_active: false,
            f23_down_tick: 0,
            used_while_active: false,
            ctrl_latched: false,
            latched_key: 0,
            cancel_tap: false,
        };
        engine.reload(profile);
        engine
    }

    fn reload(&mut self, profile: RemapProfile) {
        self.reset_copilot();
        self.simple_map.clear();
        self.simple_active.clear();
        for m in profile.simple_mappings.iter().filter(|m| m.enabled) {
            if let (Some(f), Some(t)) = (parse_vk(&m.from), parse_vk(&m.to)) {
                self.simple_map.insert(f, t);
            }
        }
        self.combo_map.clear();
        self.combo_active.clear();
        for m in profile.combo_mappings.iter().filter(|m| m.enabled) {
            if let (Some(f), Some(combo)) = (parse_vk(&m.from), parse_combo(&m.to)) {
                self.combo_map.insert(f, combo);
            }
        }
        self.profile = profile;
    }

    fn reset_copilot(&mut self) {
        #[cfg(windows)]
        if self.copilot_active || self.ctrl_latched {
            win::send_key(win::VK_RCTRL, false);
        }
        self.win_pending = false;
        self.shift_pending = false;
        self.win_flushed = false;
        self.copilot_active = false;
        self.ctrl_latched = false;
        self.cancel_tap = false;
        self.used_while_active = false;
        self.latched_key = 0;
    }
}

static ENGINE: OnceLock<Mutex<Engine>> = OnceLock::new();
static GAME_RUNNING: AtomicBool = AtomicBool::new(false);
static STARTED: AtomicBool = AtomicBool::new(false);

fn engine() -> &'static Mutex<Engine> {
    ENGINE.get_or_init(|| Mutex::new(Engine::new(load_profile())))
}

pub fn valorant_running() -> bool {
    GAME_RUNNING.load(Ordering::Relaxed)
}

pub fn apply_profile(profile: &RemapProfile) {
    save_profile(profile);
    engine().lock().unwrap().reload(profile.clone());
}

/// Start the hook thread and the Valorant watcher once.
pub fn start() {
    if STARTED.swap(true, Ordering::Relaxed) {
        #[cfg(windows)]
        return;
    }
    #[cfg(windows)]
    {
        std::thread::spawn(win::hook_thread);
        std::thread::spawn(|| loop {
            let running = crate::boost::valorant_running();
            GAME_RUNNING.store(running, Ordering::Relaxed);
            std::thread::sleep(std::time::Duration::from_secs(2));
        });
    }
}

pub fn parse_vk(raw: &str) -> Option<i32> {
    let s = raw.trim().to_ascii_uppercase();
    if s.is_empty() {
        return None;
    }
    if s.len() == 1 {
        let b = s.as_bytes()[0];
        if b.is_ascii_uppercase() || b.is_ascii_digit() {
            return Some(b as i32);
        }
    }
    if let Some(rest) = s.strip_prefix('F') {
        if let Ok(n) = rest.parse::<i32>() {
            if (1..=24).contains(&n) {
                return Some(0x70 + (n - 1));
            }
        }
    }
    if let Some(rest) = s.strip_prefix("NUMPAD") {
        if let Ok(n) = rest.parse::<i32>() {
            if (0..=9).contains(&n) {
                return Some(0x60 + n);
            }
        }
    }
    match s.as_str() {
        "LWIN" | "WIN" | "WINDOWS" | "META" | "SUPER" => Some(0x5B),
        "RWIN" => Some(0x5C),
        "LSHIFT" | "SHIFT" | "LEFTSHIFT" => Some(0xA0),
        "RSHIFT" | "RIGHTSHIFT" => Some(0xA1),
        "LCTRL" | "CTRL" | "CONTROL" | "LEFTCTRL" | "LEFTCONTROL" => Some(0xA2),
        "RCTRL" | "RIGHTCTRL" | "RIGHTCONTROL" => Some(0xA3),
        "LALT" | "ALT" | "LEFTALT" => Some(0xA4),
        "RALT" | "RIGHTALT" => Some(0xA5),
        "CAPSLOCK" | "CAPS" => Some(0x14),
        "ESC" | "ESCAPE" => Some(0x1B),
        "SPACE" => Some(0x20),
        "ENTER" => Some(0x0D),
        "TAB" => Some(0x09),
        "BACKSPACE" => Some(0x08),
        "LEFT" => Some(0x25),
        "UP" => Some(0x26),
        "RIGHT" => Some(0x27),
        "DOWN" => Some(0x28),
        "GRAVE" | "TILDE" | "OEM3" | "`" | "~" => Some(0xC0),
        "OEM1" | ";" | ":" => Some(0xBA),
        "OEM2" | "/" | "?" => Some(0xBF),
        "OEM4" | "[" | "{" => Some(0xDB),
        "OEM5" | "\\" | "|" => Some(0xDC),
        "OEM6" | "]" | "}" => Some(0xDD),
        "OEM7" | "'" | "\"" => Some(0xDE),
        "OEMMINUS" | "-" => Some(0xBD),
        "OEMPLUS" | "=" | "+" => Some(0xBB),
        "COMMA" | "," => Some(0xBC),
        "PERIOD" | "." => Some(0xBE),
        "PRINTSCREEN" | "PRTSC" => Some(0x2C),
        "PAUSE" => Some(0x13),
        "SCROLLLOCK" => Some(0x91),
        "NUMLOCK" => Some(0x90),
        "INSERT" => Some(0x2D),
        "DELETE" => Some(0x2E),
        "HOME" => Some(0x24),
        "END" => Some(0x23),
        "PAGEUP" => Some(0x21),
        "PAGEDOWN" => Some(0x22),
        "APPS" => Some(0x5D),
        _ => None,
    }
}

fn parse_combo(text: &str) -> Option<Vec<i32>> {
    let mut out = Vec::new();
    for part in text.split('+') {
        out.push(parse_vk(part)?);
    }
    if out.is_empty() {
        None
    } else {
        Some(out)
    }
}

#[cfg(windows)]
mod win {
    use super::{engine, valorant_running};
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::SystemInformation::GetTickCount64;
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
        KEYEVENTF_KEYUP,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CallNextHookEx, DispatchMessageW, GetMessageW, SetWindowsHookExW, TranslateMessage,
        KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP,
    };

    pub const VK_LWIN: i32 = 0x5B;
    pub const VK_RWIN: i32 = 0x5C;
    pub const VK_LSHIFT: i32 = 0xA0;
    pub const VK_RSHIFT: i32 = 0xA1;
    pub const VK_LCTRL: i32 = 0xA2;
    pub const VK_RCTRL: i32 = 0xA3;
    pub const VK_LALT: i32 = 0xA4;
    pub const VK_RALT: i32 = 0xA5;
    const VK_F23: i32 = 0x86;
    const MARKER: usize = 0x4B524D50; // "KRMP"

    fn is_modifier(vk: i32) -> bool {
        matches!(
            vk,
            VK_LWIN | VK_RWIN | VK_LSHIFT | VK_RSHIFT | VK_LCTRL | VK_RCTRL | VK_LALT | VK_RALT
        )
    }

    fn is_extended(vk: i32) -> bool {
        matches!(
            vk,
            VK_RCTRL | VK_RALT | 0x25 | 0x26 | 0x27 | 0x28 | 0x2D | 0x2E | 0x24 | 0x23
        )
    }

    pub fn send_key(vk: i32, down: bool) -> bool {
        unsafe {
            let mut flags = windows::Win32::UI::Input::KeyboardAndMouse::KEYBD_EVENT_FLAGS(0);
            if is_extended(vk) {
                flags |= KEYEVENTF_EXTENDEDKEY;
            }
            if !down {
                flags |= KEYEVENTF_KEYUP;
            }
            let input = INPUT {
                r#type: INPUT_KEYBOARD,
                Anonymous: INPUT_0 {
                    ki: KEYBDINPUT {
                        wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(vk as u16),
                        wScan: 0,
                        dwFlags: flags,
                        time: 0,
                        dwExtraInfo: MARKER,
                    },
                },
            };
            SendInput(&[input], std::mem::size_of::<INPUT>() as i32) == 1
        }
    }

    fn send_key_press(vk: i32) {
        send_key(vk, true);
        send_key(vk, false);
    }

    fn is_snip_combo(vks: &[i32]) -> bool {
        vks.len() == 3
            && vks.iter().any(|&v| v == VK_LWIN || v == VK_RWIN)
            && vks
                .iter()
                .any(|&v| v == VK_LSHIFT || v == VK_RSHIFT || v == 0x10)
            && vks.contains(&0x53) // S
    }

    fn send_combo(vks: &[i32]) {
        for &vk in vks {
            send_key(vk, true);
        }
        for &vk in vks.iter().rev() {
            send_key(vk, false);
        }
    }

    fn handle_copilot(st: &mut super::Engine, vk: i32, is_down: bool) -> bool {
        if vk == VK_F23 {
            if is_down {
                if st.ctrl_latched {
                    st.ctrl_latched = false;
                    st.latched_key = 0;
                    st.cancel_tap = true;
                    send_key(VK_RCTRL, false);
                    crate::config::log_line("KeyRemapper: latch Ctrl dibatalkan.");
                    return true;
                }
                if !st.copilot_active {
                    st.copilot_active = true;
                    st.used_while_active = false;
                    st.f23_down_tick = unsafe { GetTickCount64() };
                    st.win_pending = false;
                    st.shift_pending = false;
                    send_key(VK_RCTRL, true);
                }
            } else {
                if st.cancel_tap {
                    st.cancel_tap = false;
                    return true;
                }
                if st.copilot_active {
                    let dur = unsafe { GetTickCount64() }.saturating_sub(st.f23_down_tick);
                    if !st.used_while_active && dur < 400 {
                        st.copilot_active = false;
                        st.ctrl_latched = true;
                        st.latched_key = 0;
                        crate::config::log_line("KeyRemapper: mode latch Ctrl aktif.");
                    } else {
                        st.copilot_active = false;
                        send_key(VK_RCTRL, false);
                    }
                }
            }
            return true;
        }
        if vk == VK_LWIN {
            if is_down {
                if st.copilot_active || st.ctrl_latched {
                    return true;
                }
                st.win_pending = true;
                return true;
            }
            if st.copilot_active || st.ctrl_latched {
                st.win_pending = false;
                return true;
            }
            if st.win_flushed {
                st.win_flushed = false;
                st.win_pending = false;
                return false;
            }
            if st.win_pending {
                st.win_pending = false;
                if st.shift_pending {
                    st.shift_pending = false;
                    send_key_press(VK_LSHIFT);
                }
                send_key_press(VK_LWIN);
                return true;
            }
            return false;
        }
        if vk == VK_LSHIFT
            && (st.win_pending || st.shift_pending || st.copilot_active || st.ctrl_latched)
        {
            if is_down {
                st.shift_pending = true;
                return true;
            }
            if st.copilot_active || st.ctrl_latched {
                st.shift_pending = false;
                return true;
            }
            if st.shift_pending && !st.win_pending {
                st.shift_pending = false;
                send_key_press(VK_LSHIFT);
                return true;
            }
            st.shift_pending = false;
            return true;
        }
        if is_down {
            if st.copilot_active {
                st.used_while_active = true;
                return false;
            }
            if st.ctrl_latched {
                if !is_modifier(vk) && st.latched_key == 0 {
                    st.latched_key = vk;
                }
                return false;
            }
            if st.win_pending {
                send_key(VK_LWIN, true);
                if st.shift_pending {
                    send_key(VK_LSHIFT, true);
                    st.shift_pending = false;
                }
                st.win_pending = false;
                st.win_flushed = true;
                return false;
            }
        } else if st.ctrl_latched && st.latched_key != 0 && vk == st.latched_key {
            st.ctrl_latched = false;
            st.latched_key = 0;
            send_key(VK_RCTRL, false);
            return false;
        }
        false
    }

    unsafe extern "system" fn hook_proc(ncode: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if ncode >= 0 {
            let msg = wparam.0 as u32;
            let is_down = msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN;
            let is_up = msg == WM_KEYUP || msg == WM_SYSKEYUP;
            if is_down || is_up {
                let kb = *(lparam.0 as *const KBDLLHOOKSTRUCT);
                if kb.dwExtraInfo != MARKER {
                    let swallow = {
                        let mut st = engine().lock().unwrap();
                        if !st.profile.enabled
                            || (st.profile.auto_pause_valorant && valorant_running())
                        {
                            false
                        } else if st.profile.copilot_to_ctrl
                            && handle_copilot(&mut st, kb.vkCode as i32, is_down)
                        {
                            true
                        } else if let Some(combo) = st.combo_map.get(&(kb.vkCode as i32)).cloned() {
                            if is_down {
                                let now = unsafe { GetTickCount64() };
                                let debounced = st
                                    .combo_last
                                    .get(&(kb.vkCode as i32))
                                    .map(|t| now.saturating_sub(*t) < 350)
                                    .unwrap_or(false);
                                if !debounced && st.combo_active.insert(kb.vkCode as i32) {
                                    st.combo_last.insert(kb.vkCode as i32, now);
                                    crate::config::log_line(&format!(
                                        "KeyRemapper: kombinasi dari {:#x} dipicu",
                                        kb.vkCode
                                    ));
                                    let combo = combo.clone();
                                    std::thread::spawn(move || {
                                        std::thread::sleep(std::time::Duration::from_millis(60));
                                        if is_snip_combo(&combo) {
                                            // Injected Win+Shift+S is swallowed when the
                                            // foreground app owns a global keyboard hook;
                                            // the official protocol opens snipping anyway.
                                            if crate::platform::open_url("ms-screenclip:") {
                                                crate::config::log_line(
                                                    "KeyRemapper: snipping dibuka via ms-screenclip.",
                                                );
                                                return;
                                            }
                                            crate::config::log_line(
                                                "KeyRemapper: ms-screenclip gagal, kembali ke suntikan tombol.",
                                            );
                                        }
                                        send_combo(&combo);
                                    });
                                }
                            } else {
                                st.combo_active.remove(&(kb.vkCode as i32));
                            }
                            true
                        } else if let Some(&target) = st.simple_map.get(&(kb.vkCode as i32)) {
                            if is_down {
                                if st.simple_active.insert(kb.vkCode as i32) {
                                    send_key(target, true);
                                }
                            } else if st.simple_active.remove(&(kb.vkCode as i32)) {
                                send_key(target, false);
                            }
                            true
                        } else {
                            false
                        }
                    };
                    if swallow {
                        return LRESULT(1);
                    }
                }
            }
        }
        CallNextHookEx(None, ncode, wparam, lparam)
    }

    pub fn hook_thread() {
        unsafe {
            let module = GetModuleHandleW(None).unwrap_or_default();
            let hook = SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook_proc), Some(module.into()), 0);
            match hook {
                Ok(_) => crate::config::log_line("KeyRemapper: hook keyboard aktif."),
                Err(e) => {
                    crate::config::log_line(&format!("KeyRemapper: hook gagal: {e}"));
                    return;
                }
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_keys() {
        assert_eq!(parse_vk("CapsLock"), Some(0x14));
        assert_eq!(parse_vk("F9"), Some(0x78));
        assert_eq!(parse_vk("P"), Some(0x50));
        assert_eq!(parse_combo("Ctrl+Shift+P"), Some(vec![0xA2, 0xA0, 0x50]));
        assert_eq!(parse_vk("BukanTombol"), None);
    }
}
