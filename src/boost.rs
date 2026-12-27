//! Valorant Boost: automatic preparation while the game runs.
//! Never touches the game process itself (no priority changes).

use crate::config::log_line;

pub const GAME_PROCESS: &str = "VALORANT-Win64-Shipping.exe";

#[allow(dead_code)]
pub fn valorant_running() -> bool {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    sys.processes().values().any(|p| {
        p.name()
            .to_string_lossy()
            .eq_ignore_ascii_case(GAME_PROCESS)
    })
}
/// Standard Windows Ultimate Performance scheme GUID.
pub const ULTIMATE_PLAN: &str = "e9a42b02-d5df-448d-aa00-03f14749eb61";
pub const HIGH_PLAN: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";

/// Known background apps offered for auto-close, detected live.
pub const KNOWN_APPS: [(&str, &str); 14] = [
    ("chrome.exe", "Google Chrome"),
    ("msedge.exe", "Microsoft Edge"),
    ("firefox.exe", "Firefox"),
    ("brave.exe", "Brave"),
    ("Discord.exe", "Discord"),
    ("Spotify.exe", "Spotify"),
    ("Code.exe", "VS Code"),
    ("Telegram.exe", "Telegram"),
    ("WhatsApp.exe", "WhatsApp"),
    ("steam.exe", "Steam"),
    ("EpicGamesLauncher.exe", "Epic Games"),
    ("Medal.exe", "Medal"),
    ("obs64.exe", "OBS Studio"),
    ("tailscale-ipn.exe", "Tailscale"),
];

pub fn notify(enabled: bool, title: &str, body: &str) {
    log_line(&format!("Boost: {title} — {body}"));
    if !enabled {
        return;
    }
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        let mut notification = notify_rust::Notification::new();
        notification
            .appname("FerraTune")
            .summary(&title)
            .body(&body);
        let _ = notification.show();
    });
}

#[cfg(windows)]
fn hidden_command(program: &str, args: &[&str]) -> Option<String> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let out = std::process::Command::new(program)
        .args(args)
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if out.status.success() {
        Some(String::from_utf8_lossy(&out.stdout).to_string())
    } else {
        None
    }
}

#[cfg(windows)]
pub fn current_power_plan() -> Option<String> {
    let out = hidden_command("powercfg", &["/getactivescheme"])?;
    // "Power Scheme GUID: xxxxxxxx-....  (Name)"
    out.split_whitespace()
        .find(|w| w.len() == 36 && w.matches('-').count() == 4)
        .map(|w| w.to_string())
}

#[cfg(not(windows))]
pub fn current_power_plan() -> Option<String> {
    None
}

#[cfg(windows)]
pub fn set_power_plan(guid: &str) -> bool {
    if hidden_command("powercfg", &["/setactive", guid]).is_none() {
        return false;
    }
    // Honest check: the active scheme must actually be the requested one.
    current_power_plan()
        .map(|active| active.eq_ignore_ascii_case(guid))
        .unwrap_or(false)
}

#[cfg(not(windows))]
pub fn set_power_plan(_guid: &str) -> bool {
    false
}

#[cfg(windows)]
pub fn set_timer_resolution(on: bool) {
    unsafe {
        if on {
            windows::Win32::Media::timeBeginPeriod(1);
        } else {
            windows::Win32::Media::timeEndPeriod(1);
        }
    }
}

#[cfg(not(windows))]
pub fn set_timer_resolution(_on: bool) {}

/// Purge the standby list (same action as the user's ValoBoost).
#[cfg(windows)]
pub fn purge_standby() -> bool {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSetSystemInformation(class: u32, info: *mut std::ffi::c_void, len: u32) -> i32;
    }
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .is_err()
        {
            return false;
        }
        let name = HSTRING::from("SeProfileSingleProcessPrivilege");
        let mut luid = LUID::default();
        let ok = LookupPrivilegeValueW(None, &name, &mut luid).is_ok();
        if ok {
            let mut tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                ..Default::default()
            };
            tp.Privileges[0].Luid = luid;
            tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let _ = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        }
        let _ = CloseHandle(token);
        if !ok {
            return false;
        }
        // SystemMemoryListInformation = 80, MemoryPurgeStandbyList = 4.
        let mut command: u32 = 4;
        NtSetSystemInformation(80, &mut command as *mut u32 as *mut _, 4) == 0
    }
}

/// Full RAM clean: trim working sets (2), flush modified list (3),
/// purge low-priority standby (5), purge standby (4).
#[cfg(windows)]
pub fn full_ram_clean() -> bool {
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
    use windows::Win32::Security::{
        AdjustTokenPrivileges, LookupPrivilegeValueW, SE_PRIVILEGE_ENABLED,
        TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY,
    };
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

    #[link(name = "ntdll")]
    extern "system" {
        fn NtSetSystemInformation(class: u32, info: *mut std::ffi::c_void, len: u32) -> i32;
    }
    unsafe {
        let mut token = HANDLE::default();
        if OpenProcessToken(
            GetCurrentProcess(),
            TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY,
            &mut token,
        )
        .is_err()
        {
            return false;
        }
        let name = HSTRING::from("SeProfileSingleProcessPrivilege");
        let mut luid = LUID::default();
        let ok = LookupPrivilegeValueW(None, &name, &mut luid).is_ok();
        if ok {
            let mut tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                ..Default::default()
            };
            tp.Privileges[0].Luid = luid;
            tp.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
            let _ = AdjustTokenPrivileges(token, false, Some(&tp), 0, None, None);
        }
        let _ = CloseHandle(token);
        if !ok {
            return false;
        }
        let mut all_ok = true;
        for cmd in [2u32, 3, 5, 4] {
            let mut command = cmd;
            if NtSetSystemInformation(80, &mut command as *mut u32 as *mut _, 4) != 0 {
                all_ok = false;
            }
        }
        all_ok
    }
}

#[cfg(not(windows))]
pub fn purge_standby() -> bool {
    false
}

#[cfg(not(windows))]
pub fn full_ram_clean() -> bool {
    false
}

pub struct CloseOutcome {
    pub closed: Vec<String>,
    pub refused: Vec<String>,
}

fn display_name(exe: &str) -> String {
    KNOWN_APPS
        .iter()
        .find(|(known, _)| known.eq_ignore_ascii_case(exe))
        .map(|(_, display)| display.to_string())
        .unwrap_or_else(|| exe.to_string())
}

/// Gracefully close selected background apps by asking their windows to
/// close (like clicking the X button). Apps that refuse or keep running
/// in the background are left alone and reported, never force-killed,
/// so unsaved work is not lost.
#[cfg(windows)]
pub fn close_apps(selected: &[String]) -> CloseOutcome {
    use std::collections::HashMap;
    use windows::core::BOOL;
    use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetWindowThreadProcessId, IsWindowVisible, PostMessageW, WM_CLOSE,
    };

    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    // pid -> display name for every selected process currently running.
    let mut targets: HashMap<u32, String> = HashMap::new();
    for proc_ in sys.processes().values() {
        let name = proc_.name().to_string_lossy().to_string();
        if selected.iter().any(|s| s.eq_ignore_ascii_case(&name)) {
            targets.insert(proc_.pid().as_u32(), display_name(&name));
        }
    }
    if targets.is_empty() {
        return CloseOutcome {
            closed: Vec::new(),
            refused: Vec::new(),
        };
    }

    struct EnumState {
        pids: Vec<u32>,
    }
    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let state = &*(lparam.0 as *const EnumState);
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if state.pids.contains(&pid) && IsWindowVisible(hwnd).as_bool() {
            let _ = PostMessageW(Some(hwnd), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
        BOOL(1)
    }
    let state = EnumState {
        pids: targets.keys().copied().collect(),
    };
    unsafe {
        let _ = EnumWindows(Some(enum_proc), LPARAM(&state as *const _ as isize));
    }

    // Give apps up to 5 seconds to close on their own terms.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
    loop {
        sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let remaining: Vec<u32> = targets
            .keys()
            .copied()
            .filter(|pid| sys.process(sysinfo::Pid::from_u32(*pid)).is_some())
            .collect();
        if remaining.is_empty() || std::time::Instant::now() >= deadline {
            let mut closed: Vec<String> = Vec::new();
            let mut refused: Vec<String> = Vec::new();
            for (pid, display) in &targets {
                let list = if remaining.contains(pid) {
                    &mut refused
                } else {
                    &mut closed
                };
                if !list.contains(display) {
                    list.push(display.clone());
                }
            }
            // An app with any process left counts as refused, not closed.
            closed.retain(|display| !refused.contains(display));
            return CloseOutcome { closed, refused };
        }
        std::thread::sleep(std::time::Duration::from_millis(250));
    }
}

#[cfg(not(windows))]
pub fn close_apps(selected: &[String]) -> CloseOutcome {
    CloseOutcome {
        closed: Vec::new(),
        refused: selected.iter().map(|exe| display_name(exe)).collect(),
    }
}

/// Delete Valorant webcache (and optionally shader cache via cleaner).
/// Returns (files, bytes).
pub fn clean_caches(include_shader: bool) -> (usize, u64) {
    let mut files = 0usize;
    let mut bytes = 0u64;
    if let Some(local) = dirs::data_local_dir() {
        let saved = local.join("VALORANT").join("Saved");
        for sub in ["webcache", "webcache_443"] {
            let dir = saved.join(sub);
            let (f, b) = delete_contents(&dir);
            files += f;
            bytes += b;
        }
    }
    if include_shader {
        let cancel = std::sync::atomic::AtomicBool::new(false);
        let mut scans = std::collections::HashMap::new();
        for cat in crate::cleaner::categories_with_options(true) {
            if cat.id == "shader_cache" {
                let result = crate::cleaner::scan_category(&cat, &cancel);
                scans.insert(cat.id.to_string(), result);
            }
        }
        let report =
            crate::cleaner::clean_categories(&["shader_cache".to_string()], &scans, &cancel);
        files += report.deleted_files;
        bytes += report.freed_bytes;
    }
    (files, bytes)
}

fn delete_contents(dir: &std::path::Path) -> (usize, u64) {
    let mut files = 0;
    let mut bytes = 0;
    let Ok(read) = std::fs::read_dir(dir) else {
        return (0, 0);
    };
    for entry in read.flatten() {
        let path = entry.path();
        if path.is_dir() {
            let (f, b) = delete_contents(&path);
            files += f;
            bytes += b;
            let _ = std::fs::remove_dir(&path);
        } else if let Ok(meta) = entry.metadata() {
            if std::fs::remove_file(&path).is_ok() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    (files, bytes)
}

pub static BOOST_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// Active scenario profile: 0 none, 1 Valorant, 2 Kuliah.
pub static PROFILE_ACTIVE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
/// Manual profile request from the UI: 0 none, 1 Valorant, 2 Kuliah, 3 Santai.
static PROFILE_REQUEST: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

pub fn request_profile(profile: u8) {
    PROFILE_REQUEST.store(profile, std::sync::atomic::Ordering::Relaxed);
}

pub const KULIAH_PROCESSES: [&str; 2] = ["Revit.exe", "SketchUp.exe"];
static QUIT_REQUESTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[allow(dead_code)]
pub fn request_quit() {
    QUIT_REQUESTED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Background watcher: runs independently of the UI loop so Boost works
/// while the window is hidden in the tray.
pub fn spawn_watcher() {
    std::thread::Builder::new()
        .name("ferratune-boost-watcher".into())
        .spawn(|| {
            // 0 none, 1 Valorant, 2 Kuliah.
            let mut profile: u8 = 0;
            let mut manual = false;
            let mut prev_plan: Option<String> = None;
            let mut last_standby: Option<std::time::Instant> = None;
            loop {
                std::thread::sleep(std::time::Duration::from_secs(2));
                let config = crate::config::Config::load();
                if QUIT_REQUESTED.load(std::sync::atomic::Ordering::Relaxed) {
                    if profile != 0 {
                        if let Some(plan) = prev_plan.take() {
                            set_power_plan(&plan);
                        }
                        set_timer_resolution(false);
                    }
                    std::process::exit(0);
                }
                let mut sys = sysinfo::System::new();
                sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
                sys.refresh_memory();
                let running = |name: &str| {
                    sys.processes()
                        .values()
                        .any(|p| p.name().to_string_lossy().eq_ignore_ascii_case(name))
                };
                let game = running(GAME_PROCESS);
                let kuliah = KULIAH_PROCESSES.iter().any(|n| running(n));

                // Desired profile: manual request wins this cycle, then
                // automatic triggers (Valorant beats Kuliah).
                let request = PROFILE_REQUEST.swap(0, std::sync::atomic::Ordering::Relaxed);
                let mut desired = profile;
                let mut desired_manual = manual;
                if request == 3 {
                    desired = 0;
                    desired_manual = false;
                } else if request == 1 || request == 2 {
                    desired = request;
                    desired_manual = true;
                } else if !manual {
                    if game && config.auto_boost && config.profiles_auto {
                        desired = 1;
                    } else if kuliah && config.profiles_auto {
                        desired = 2;
                    } else {
                        desired = 0;
                    }
                }

                if desired != profile {
                    // Leave the old profile first.
                    if profile != 0 {
                        if let Some(plan) = prev_plan.take() {
                            set_power_plan(&plan);
                        }
                        set_timer_resolution(false);
                        if profile == 1 {
                            let store = crate::renaccel::load_store();
                            if store.auto_switch {
                                let (ok, msg) =
                                    crate::renaccel::apply_profile(&store.desktop_profile.clone());
                                crate::config::log_line(&format!("RenAccel auto: {msg} ({ok})"));
                            }
                        }
                        notify(
                            config.boost_notify,
                            if profile == 1 {
                                "Boost selesai"
                            } else {
                                "Mode Kuliah selesai"
                            },
                            "Pengaturan dikembalikan.",
                        );
                    }
                    profile = desired;
                    manual = desired_manual && profile != 0;
                    PROFILE_ACTIVE.store(profile, std::sync::atomic::Ordering::Relaxed);
                    BOOST_ACTIVE.store(profile == 1, std::sync::atomic::Ordering::Relaxed);
                    if profile != 0 {
                        prev_plan = current_power_plan();
                        if !set_power_plan(ULTIMATE_PLAN) {
                            set_power_plan(HIGH_PLAN);
                        }
                        set_timer_resolution(true);
                        if profile == 1 {
                            let store = crate::renaccel::load_store();
                            if store.auto_switch {
                                let (ok, msg) =
                                    crate::renaccel::apply_profile(&store.game_profile.clone());
                                crate::config::log_line(&format!("RenAccel auto: {msg} ({ok})"));
                            }
                        }
                        notify(
                            config.boost_notify,
                            if profile == 1 {
                                "Mode Valorant aktif"
                            } else {
                                "Mode Kuliah aktif"
                            },
                            "Power plan performa dan timer 1 ms diterapkan.",
                        );
                        let close_list = if profile == 1 {
                            &config.boost_close_apps
                        } else {
                            &config.kuliah_close_apps
                        };
                        let outcome = close_apps(close_list);
                        if !outcome.closed.is_empty() {
                            notify(
                                config.boost_notify,
                                "Aplikasi latar ditutup",
                                &format!("Ditutup: {}", outcome.closed.join(", ")),
                            );
                        }
                        if !outcome.refused.is_empty() {
                            notify(
                                config.boost_notify,
                                "Aplikasi tidak ditutup",
                                &format!(
                                    "Masih berjalan (tidak dipaksa): {}",
                                    outcome.refused.join(", ")
                                ),
                            );
                        }
                        if profile == 1
                            && (config.boost_clean_webcache || config.boost_clean_shader)
                        {
                            let (files, bytes) = clean_caches(config.boost_clean_shader);
                            notify(
                                config.boost_notify,
                                "Cache Cleaner Selesai",
                                &format!(
                                    "{files} file dihapus ({} dibebaskan).",
                                    crate::system_info::fmt_bytes(bytes)
                                ),
                            );
                        }
                    }
                } else if profile == 1 && game && config.boost_auto_standby {
                    let total = sys.total_memory();
                    let pct = (sys.used_memory() * 100).checked_div(total).unwrap_or(0);
                    let cooled = last_standby
                        .map(|t| t.elapsed().as_secs() >= 600)
                        .unwrap_or(true);
                    if pct >= 88 && cooled {
                        last_standby = Some(std::time::Instant::now());
                        if purge_standby() {
                            notify(
                                config.boost_notify,
                                "Standby RAM Dibersihkan",
                                &format!(
                                    "RAM terpakai {pct}% | Tersedia: {} MB.",
                                    sys.available_memory() / 1_048_576
                                ),
                            );
                        }
                    }
                }
            }
        })
        .expect("spawn boost watcher");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ultimate_plan_is_standard_windows_guid() {
        assert_eq!(ULTIMATE_PLAN, "e9a42b02-d5df-448d-aa00-03f14749eb61");
        assert_eq!(HIGH_PLAN, "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c");
    }

    #[test]
    fn display_names_resolve_known_apps() {
        assert_eq!(display_name("chrome.exe"), "Google Chrome");
        assert_eq!(display_name("Code.exe"), "VS Code");
        assert_eq!(display_name("unknown.exe"), "unknown.exe");
    }
}
