//! Valorant Boost: automatic preparation while the game runs.
//! Never touches the game process itself (no priority changes).

use crate::config::log_line;

pub const GAME_PROCESS: &str = "VALORANT-Win64-Shipping.exe";
pub const ULTIMATE_PLAN: &str = "01001011-0100-1111-0101-001188888883";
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
        #[cfg(windows)]
        notification.app_id(crate::platform::APP_USER_MODEL_ID);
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
    Some(String::from_utf8_lossy(&out.stdout).to_string())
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
    hidden_command("powercfg", &["/setactive", guid]).is_some()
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

#[cfg(not(windows))]
pub fn purge_standby() -> bool {
    false
}

/// Close selected background apps; returns display names actually closed.
pub fn close_apps(selected: &[String]) -> Vec<String> {
    let mut sys = sysinfo::System::new();
    sys.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
    let mut closed: Vec<String> = Vec::new();
    for proc_ in sys.processes().values() {
        let name = proc_.name().to_string_lossy().to_string();
        if selected.iter().any(|s| s.eq_ignore_ascii_case(&name)) && proc_.kill() {
            let display = KNOWN_APPS
                .iter()
                .find(|(exe, _)| exe.eq_ignore_ascii_case(&name))
                .map(|(_, d)| d.to_string())
                .unwrap_or(name);
            if !closed.contains(&display) {
                closed.push(display);
            }
        }
    }
    closed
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
