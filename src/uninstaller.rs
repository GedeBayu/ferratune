//! Deep Uninstaller (from the user's RenClean): installed apps list,
//! official uninstaller, then remnant scan with preview. Remnant files
//! go to the Recycle Bin; registry keys are backed up before deletion.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InstalledApp {
    pub name: String,
    pub publisher: String,
    pub install_location: String,
    pub uninstall_string: String,
    pub size_kb: u64,
    pub hive: String,
    pub subkey: String,
}

impl InstalledApp {
    pub fn protected(&self) -> bool {
        let hay = format!("{} {}", self.name, self.publisher).to_lowercase();
        [
            "microsoft",
            "nvidia",
            "lenovo",
            "riot",
            "vanguard",
            "windows",
        ]
        .iter()
        .any(|k| hay.contains(k))
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Remnant {
    pub kind: String, // "folder" | "registry"
    pub label: String,
    pub size_bytes: u64,
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegDeleteTreeW, RegEnumKeyExW, RegOpenKeyExW, RegQueryValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY,
        KEY_WRITE, REG_SAM_FLAGS,
    };

    fn open(root: HKEY, path: &str, access: REG_SAM_FLAGS) -> Option<HKEY> {
        let mut key = HKEY::default();
        let hpath = HSTRING::from(path);
        let ok = unsafe {
            RegOpenKeyExW(root, PCWSTR(hpath.as_ptr()), None, access, &mut key) == ERROR_SUCCESS
        };
        ok.then_some(key)
    }

    fn read_string(key: HKEY, name: &str) -> String {
        let hname = HSTRING::from(name);
        let mut data = vec![0u8; 4096];
        let mut len = data.len() as u32;
        let ok = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(hname.as_ptr()),
                None,
                None,
                Some(data.as_mut_ptr()),
                Some(&mut len),
            ) == ERROR_SUCCESS
        };
        if !ok {
            return String::new();
        }
        let units: Vec<u16> = data[..len as usize]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .take_while(|u| *u != 0)
            .collect();
        String::from_utf16_lossy(&units)
    }

    fn read_dword(key: HKEY, name: &str) -> u32 {
        let hname = HSTRING::from(name);
        let mut value: u32 = 0;
        let mut len = 4u32;
        let ok = unsafe {
            RegQueryValueExW(
                key,
                PCWSTR(hname.as_ptr()),
                None,
                None,
                Some(&mut value as *mut u32 as *mut u8),
                Some(&mut len),
            ) == ERROR_SUCCESS
        };
        if ok {
            value
        } else {
            0
        }
    }

    pub fn list_apps() -> Vec<InstalledApp> {
        let hives: [(&str, HKEY, &str, REG_SAM_FLAGS); 3] = [
            (
                "HKLM",
                HKEY_LOCAL_MACHINE,
                "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                KEY_READ | KEY_WOW64_64KEY,
            ),
            (
                "HKLM",
                HKEY_LOCAL_MACHINE,
                "SOFTWARE\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                KEY_READ | KEY_WOW64_32KEY,
            ),
            (
                "HKCU",
                HKEY_CURRENT_USER,
                "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall",
                KEY_READ | KEY_WOW64_64KEY,
            ),
        ];
        let mut apps = Vec::new();
        let mut seen = std::collections::HashSet::new();
        for (hive_name, root, base, access) in hives {
            let Some(base_key) = open(root, base, access) else {
                continue;
            };
            let mut index = 0u32;
            loop {
                let mut name_buf = [0u16; 512];
                let mut name_len = name_buf.len() as u32;
                let status = unsafe {
                    RegEnumKeyExW(
                        base_key,
                        index,
                        Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                        &mut name_len,
                        None,
                        None,
                        None,
                        None,
                    )
                };
                if status != ERROR_SUCCESS {
                    break;
                }
                index += 1;
                let sub = String::from_utf16_lossy(&name_buf[..name_len as usize]);
                let full = format!("{base}\\{sub}");
                let Some(key) = open(root, &full, access) else {
                    continue;
                };
                let name = read_string(key, "DisplayName");
                let system_component = read_dword(key, "SystemComponent");
                if system_component != 1 && !name.is_empty() {
                    let dedup = format!("{}|{hive_name}", name.to_lowercase());
                    if seen.insert(dedup) {
                        let uninstall = {
                            let u = read_string(key, "UninstallString");
                            if u.is_empty() {
                                read_string(key, "QuietUninstallString")
                            } else {
                                u
                            }
                        };
                        apps.push(InstalledApp {
                            name,
                            publisher: read_string(key, "Publisher"),
                            install_location: read_string(key, "InstallLocation"),
                            uninstall_string: uninstall,
                            size_kb: read_dword(key, "EstimatedSize") as u64,
                            hive: hive_name.to_string(),
                            subkey: full,
                        });
                    }
                }
                unsafe {
                    let _ = RegCloseKey(key);
                }
            }
            unsafe {
                let _ = RegCloseKey(base_key);
            }
        }
        apps.sort_by_key(|a| a.name.to_lowercase());
        apps
    }

    pub fn reg_key_exists(hive: &str, subkey: &str) -> bool {
        let root = if hive == "HKCU" {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        };
        match open(root, subkey, KEY_READ) {
            Some(key) => {
                unsafe {
                    let _ = RegCloseKey(key);
                }
                true
            }
            None => false,
        }
    }

    pub fn delete_reg_key(hive: &str, subkey: &str) -> Result<(), String> {
        if !is_safe_reg_subkey(subkey) {
            return Err("subkey ditolak daftar aman".into());
        }
        // Backup first via reg.exe export.
        if let Some(dir) = dirs::data_local_dir().map(|d| d.join("FerraTune").join("RegBackups")) {
            let _ = std::fs::create_dir_all(&dir);
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let file = dir.join(format!("{stamp}.reg"));
            use std::os::windows::process::CommandExt;
            const CREATE_NO_WINDOW: u32 = 0x0800_0000;
            let _ = std::process::Command::new("reg.exe")
                .args([
                    "export",
                    &format!("{hive}\\{subkey}"),
                    &file.display().to_string(),
                    "/y",
                ])
                .creation_flags(CREATE_NO_WINDOW)
                .output();
        }
        let root = if hive == "HKCU" {
            HKEY_CURRENT_USER
        } else {
            HKEY_LOCAL_MACHINE
        };
        // Delete the leaf under its parent.
        let Some((parent, leaf)) = subkey.rsplit_once('\\') else {
            return Err("path registry tidak valid".into());
        };
        let Some(parent_key) = open(root, parent, KEY_WRITE) else {
            return Err("induk key tidak bisa dibuka (izin/tidak ada)".into());
        };
        let hleaf = HSTRING::from(leaf);
        let code = unsafe { RegDeleteTreeW(parent_key, PCWSTR(hleaf.as_ptr())) };
        unsafe {
            let _ = RegCloseKey(parent_key);
        }
        if code == ERROR_SUCCESS {
            Ok(())
        } else {
            Err(format!("RegDeleteTreeW gagal, kode {}", code.0))
        }
    }
}

#[allow(dead_code)]
pub fn is_safe_reg_subkey(subkey: &str) -> bool {
    let low = subkey.trim().trim_matches('\\').to_lowercase();
    if low.split('\\').count() < 2 {
        return false;
    }
    let blocked = [
        "software\\microsoft",
        "software\\microsoft\\windows",
        "software\\microsoft\\windows\\currentversion",
        "software\\microsoft\\windows\\currentversion\\uninstall",
        "software\\wow6432node",
        "software\\wow6432node\\microsoft",
        "software\\classes",
        "software\\policies",
    ];
    !blocked.contains(&low.as_str())
}

#[cfg(windows)]
pub fn list_apps() -> Vec<InstalledApp> {
    win::list_apps()
}

#[cfg(not(windows))]
pub fn list_apps() -> Vec<InstalledApp> {
    Vec::new()
}

fn dir_size(path: &std::path::Path) -> u64 {
    let mut total = 0;
    if let Ok(read) = std::fs::read_dir(path) {
        for entry in read.flatten() {
            let p = entry.path();
            if p.is_dir() {
                total += dir_size(&p);
            } else if let Ok(meta) = entry.metadata() {
                total += meta.len();
            }
        }
    }
    total
}

fn tokens(app: &InstalledApp) -> Vec<String> {
    let mut out = Vec::new();
    for word in format!("{} {}", app.name, app.publisher)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
    {
        if word.len() >= 4
            && !["the", "for", "windows", "microsoft", "edition", "version"].contains(&word)
            && !out.contains(&word.to_string())
        {
            out.push(word.to_string());
        }
    }
    out
}

pub fn scan_remnants(app: &InstalledApp) -> Vec<Remnant> {
    let mut remnants = Vec::new();
    let toks = tokens(app);
    if !app.install_location.is_empty() {
        let path = std::path::PathBuf::from(app.install_location.trim_matches('"'));
        if path.exists() {
            remnants.push(Remnant {
                kind: "folder".into(),
                label: path.display().to_string(),
                size_bytes: dir_size(&path),
            });
        }
    }
    let roots = [
        dirs::data_local_dir(),
        dirs::data_dir(),
        std::env::var_os("ProgramData").map(std::path::PathBuf::from),
    ];
    for root in roots.into_iter().flatten() {
        if let Ok(read) = std::fs::read_dir(&root) {
            for entry in read.flatten() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if toks.iter().any(|t| name.contains(t)) {
                    let path = entry.path();
                    if !remnants
                        .iter()
                        .any(|r| r.label == path.display().to_string())
                    {
                        remnants.push(Remnant {
                            kind: "folder".into(),
                            label: path.display().to_string(),
                            size_bytes: dir_size(&path),
                        });
                    }
                }
            }
        }
    }
    // Registry remnants: uninstall key itself + Software\<Publisher>\<Name-ish>
    #[cfg(windows)]
    {
        if win::reg_key_exists(&app.hive, &app.subkey) {
            remnants.push(Remnant {
                kind: "registry".into(),
                label: format!("{}\\{}", app.hive, app.subkey),
                size_bytes: 0,
            });
        }
        if !app.publisher.is_empty() {
            for hive in ["HKCU", "HKLM"] {
                let sub = format!("Software\\{}\\{}", app.publisher, app.name);
                if is_safe_reg_subkey(&sub) && win::reg_key_exists(hive, &sub) {
                    remnants.push(Remnant {
                        kind: "registry".into(),
                        label: format!("{hive}\\{sub}"),
                        size_bytes: 0,
                    });
                }
            }
        }
    }
    remnants
}

/// Run the official uninstaller and wait for it.
pub fn run_uninstaller(command: &str) -> bool {
    let command = command.trim();
    if command.is_empty() {
        return false;
    }
    let (exe, args) = if let Some(rest) = command.strip_prefix('"') {
        match rest.split_once('"') {
            Some((exe, args)) => (exe.to_string(), args.trim().to_string()),
            None => (command.to_string(), String::new()),
        }
    } else {
        match command.split_once(' ') {
            Some((exe, args)) => (exe.to_string(), args.trim().to_string()),
            None => (command.to_string(), String::new()),
        }
    };
    let arg_vec: Vec<String> = args
        .split_whitespace()
        .map(|a| a.trim_matches('"').to_string())
        .collect();
    match std::process::Command::new(&exe).args(&arg_vec).status() {
        Ok(status) => status.success() || status.code().is_some(),
        Err(_) => false,
    }
}

pub fn purge_remnants(selected: &[Remnant]) -> (usize, usize) {
    let mut done = 0;
    let mut failed = 0;
    for remnant in selected {
        let result: Result<(), String> = if remnant.kind == "folder" {
            if crate::platform::move_to_recycle_bin(std::path::Path::new(&remnant.label)) {
                Ok(())
            } else {
                Err("gagal pindah ke Recycle Bin".into())
            }
        } else if let Some((hive, subkey)) = remnant.label.split_once('\\') {
            #[cfg(windows)]
            {
                win::delete_reg_key(hive, subkey)
            }
            #[cfg(not(windows))]
            {
                let _ = (hive, subkey);
                Err("hanya Windows".into())
            }
        } else {
            Err("label tidak dikenal".into())
        };
        match &result {
            Ok(()) => done += 1,
            Err(_) => failed += 1,
        }
        crate::config::log_line(&format!(
            "DeepUninstaller remnant {}: {}",
            remnant.label,
            match &result {
                Ok(()) => "purged".to_string(),
                Err(e) => format!("failed ({e}) — needs_manual_check"),
            }
        ));
    }
    (done, failed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reg_safety() {
        assert!(!is_safe_reg_subkey("Software\\Microsoft"));
        assert!(!is_safe_reg_subkey("Software\\Classes"));
        assert!(is_safe_reg_subkey("Software\\Discord"));
        assert!(is_safe_reg_subkey(
            "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\Discord"
        ));
    }
}
