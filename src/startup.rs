//! Startup Manager: list autostart entries and toggle them through the
//! same StartupApproved mechanism Task Manager uses, so changes are
//! reversible and stay in sync with Windows. Entries are never deleted.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Source {
    RunUser,
    RunMachine,
    RunMachine32,
    FolderUser,
    FolderCommon,
}

impl Source {
    pub fn label(&self) -> &'static str {
        match self {
            Source::RunUser => "Registry pengguna",
            Source::RunMachine | Source::RunMachine32 => "Registry sistem",
            Source::FolderUser => "Folder Startup pengguna",
            Source::FolderCommon => "Folder Startup bersama",
        }
    }
    pub fn admin(&self) -> bool {
        matches!(
            self,
            Source::RunMachine | Source::RunMachine32 | Source::FolderCommon
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Category {
    Keep,
    DisableOk,
    Choice,
}

impl Category {
    pub fn title(&self) -> &'static str {
        match self {
            Category::Keep => "Sebaiknya tetap aktif",
            Category::DisableOk => "Boleh dimatikan",
            Category::Choice => "Pilihanmu",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StartupEntry {
    pub name: String,
    pub command: String,
    pub source: Source,
    pub enabled: bool,
}

impl StartupEntry {
    pub fn category(&self) -> Category {
        categorize(&self.name, &self.command)
    }
    pub fn key(&self) -> String {
        format!("{:?}:{}", self.source, self.name)
    }
}

/// Automatic categorization by known publisher/product keywords.
pub fn categorize(name: &str, command: &str) -> Category {
    let hay = format!("{} {}", name, command).to_lowercase();
    const KEEP: [&str; 17] = [
        "nvidia",
        "nvcontainer",
        "lenovo",
        "legion",
        "riot",
        "vanguard",
        "realtek",
        "audio",
        "intel",
        "amd",
        "defender",
        "securityhealth",
        "ctfmon",
        "synaptics",
        "elan",
        "dolby",
        "nahimic",
    ];
    const DISABLE_OK: [&str; 18] = [
        "internet download manager",
        "idman",
        "officeclicktorun",
        "autodesk",
        "adobe",
        "googleupdate",
        "microsoftedgeupdate",
        "javaupdate",
        "jusched",
        "ccleaner",
        "itunes",
        "quicktime",
        "skype",
        "teams",
        "zoom",
        "webex",
        "supportassist",
        "dell",
    ];
    if KEEP.iter().any(|k| hay.contains(k)) {
        Category::Keep
    } else if DISABLE_OK.iter().any(|k| hay.contains(k)) {
        Category::DisableOk
    } else {
        Category::Choice
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToggleRequest {
    pub source: Source,
    pub name: String,
    pub enable: bool,
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::{HSTRING, PCWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegEnumValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
        HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE, REG_BINARY,
        REG_OPTION_NON_VOLATILE, REG_SAM_FLAGS,
    };

    const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    const RUN32: &str = "Software\\WOW6432Node\\Microsoft\\Windows\\CurrentVersion\\Run";
    const APPROVED: &str =
        "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved";

    fn open(root: HKEY, path: &str, write: bool) -> Option<HKEY> {
        let access: REG_SAM_FLAGS = if write {
            KEY_READ | KEY_WRITE
        } else {
            KEY_READ
        };
        let mut key = HKEY::default();
        let hpath = HSTRING::from(path);
        let ok = unsafe {
            RegOpenKeyExW(root, PCWSTR(hpath.as_ptr()), None, access, &mut key) == ERROR_SUCCESS
        };
        ok.then_some(key)
    }

    fn read_values(root: HKEY, path: &str) -> Vec<(String, String)> {
        let Some(key) = open(root, path, false) else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let mut index = 0u32;
        loop {
            let mut name_buf = [0u16; 512];
            let mut name_len = name_buf.len() as u32;
            let mut data = vec![0u8; 4096];
            let mut data_len = data.len() as u32;
            let mut ty: u32 = 0;
            let status = unsafe {
                RegEnumValueW(
                    key,
                    index,
                    Some(windows::core::PWSTR(name_buf.as_mut_ptr())),
                    &mut name_len,
                    None,
                    Some(&mut ty),
                    Some(data.as_mut_ptr()),
                    Some(&mut data_len),
                )
            };
            if status != ERROR_SUCCESS {
                break;
            }
            index += 1;
            let name = String::from_utf16_lossy(&name_buf[..name_len as usize]);
            let value = if ty == REG_BINARY.0 {
                // StartupApproved: first byte 2 = enabled, 3 = disabled.
                match data.first() {
                    Some(3) => "disabled".to_string(),
                    _ => "enabled".to_string(),
                }
            } else {
                let units: Vec<u16> = data[..data_len as usize]
                    .as_chunks::<2>()
                    .0
                    .iter()
                    .map(|c| u16::from_le_bytes(*c))
                    .take_while(|u| *u != 0)
                    .collect();
                String::from_utf16_lossy(&units)
            };
            if !name.is_empty() {
                out.push((name, value));
            }
        }
        unsafe {
            let _ = RegCloseKey(key);
        }
        out
    }

    fn approved_map(root: HKEY, sub: &str) -> std::collections::HashMap<String, bool> {
        read_values(root, &format!("{APPROVED}\\{sub}"))
            .into_iter()
            .map(|(n, v)| (n, v != "disabled"))
            .collect()
    }

    pub fn list_entries() -> Vec<StartupEntry> {
        let mut entries = Vec::new();
        let specs = [
            (HKEY_CURRENT_USER, RUN, "Run", Source::RunUser),
            (HKEY_LOCAL_MACHINE, RUN, "Run", Source::RunMachine),
            (HKEY_LOCAL_MACHINE, RUN32, "Run32", Source::RunMachine32),
        ];
        for (root, run_path, approved_sub, source) in specs {
            let approved = approved_map(root, approved_sub);
            for (name, command) in read_values(root, run_path) {
                let enabled = approved.get(&name).copied().unwrap_or(true);
                entries.push(StartupEntry {
                    name,
                    command,
                    source,
                    enabled,
                });
            }
        }
        // Startup folders (.lnk files).
        let folders = [
            (
                std::env::var_os("APPDATA").map(|v| {
                    std::path::PathBuf::from(v)
                        .join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")
                }),
                HKEY_CURRENT_USER,
                Source::FolderUser,
            ),
            (
                std::env::var_os("ProgramData").map(|v| {
                    std::path::PathBuf::from(v)
                        .join("Microsoft\\Windows\\Start Menu\\Programs\\Startup")
                }),
                HKEY_LOCAL_MACHINE,
                Source::FolderCommon,
            ),
        ];
        for (dir, root, source) in folders {
            let Some(dir) = dir else { continue };
            let approved = approved_map(root, "StartupFolder");
            if let Ok(read) = std::fs::read_dir(&dir) {
                for entry in read.flatten() {
                    let path = entry.path();
                    let file_name = entry.file_name().to_string_lossy().to_string();
                    if file_name.eq_ignore_ascii_case("desktop.ini") {
                        continue;
                    }
                    let name = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().to_string())
                        .unwrap_or_else(|| file_name.clone());
                    let enabled = approved.get(&file_name).copied().unwrap_or(true);
                    entries.push(StartupEntry {
                        name,
                        command: path.display().to_string(),
                        source,
                        enabled,
                    });
                }
            }
        }
        entries.sort_by_key(|e| e.name.to_lowercase());
        entries
    }

    fn write_approved(root: HKEY, sub: &str, value_name: &str, enable: bool) -> bool {
        let path = HSTRING::from(format!("{APPROVED}\\{sub}"));
        let mut key = HKEY::default();
        let created = unsafe {
            RegCreateKeyExW(
                root,
                PCWSTR(path.as_ptr()),
                None,
                PCWSTR::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                None,
                &mut key,
                None,
            ) == ERROR_SUCCESS
        };
        if !created {
            return false;
        }
        // 12-byte StartupApproved value; first byte 2/3, rest zero
        // (Task Manager stores a timestamp in the tail when disabling).
        let mut data = [0u8; 12];
        data[0] = if enable { 2 } else { 3 };
        let name = HSTRING::from(value_name);
        let ok = unsafe {
            RegSetValueExW(key, PCWSTR(name.as_ptr()), None, REG_BINARY, Some(&data))
                == ERROR_SUCCESS
        };
        unsafe {
            let _ = RegCloseKey(key);
        }
        ok
    }

    pub fn apply_toggle(req: &ToggleRequest) -> bool {
        match req.source {
            Source::RunUser => write_approved(HKEY_CURRENT_USER, "Run", &req.name, req.enable),
            Source::RunMachine => write_approved(HKEY_LOCAL_MACHINE, "Run", &req.name, req.enable),
            Source::RunMachine32 => {
                write_approved(HKEY_LOCAL_MACHINE, "Run32", &req.name, req.enable)
            }
            Source::FolderUser => write_approved(
                HKEY_CURRENT_USER,
                "StartupFolder",
                &format!("{}.lnk", req.name),
                req.enable,
            ),
            Source::FolderCommon => write_approved(
                HKEY_LOCAL_MACHINE,
                "StartupFolder",
                &format!("{}.lnk", req.name),
                req.enable,
            ),
        }
    }
}

#[cfg(windows)]
pub fn list_entries() -> Vec<StartupEntry> {
    win::list_entries()
}

#[cfg(not(windows))]
pub fn list_entries() -> Vec<StartupEntry> {
    Vec::new()
}

#[cfg(windows)]
pub fn apply_toggle(req: &ToggleRequest) -> bool {
    win::apply_toggle(req)
}

#[cfg(not(windows))]
pub fn apply_toggle(_req: &ToggleRequest) -> bool {
    false
}

/// Save the original state once, before the first change.
pub fn backup_once(entries: &[StartupEntry]) {
    if let Some(dir) = dirs::data_local_dir().map(|d| d.join("FerraTune")) {
        let path = dir.join("startup-backup.json");
        if !path.exists() {
            let _ = std::fs::create_dir_all(&dir);
            if let Ok(json) = serde_json::to_string_pretty(entries) {
                let _ = std::fs::write(path, json);
            }
        }
    }
}

/// Elevated helper: `--helper-startup` reads the request from
/// FerraTune's own fixed data path, never a caller-supplied path.
pub fn helper_main(args: &[String]) -> Option<i32> {
    args.iter().position(|a| a == "--helper-startup")?;
    let path = crate::config::helper_startup_request_path()?;
    let json = std::fs::read_to_string(path).ok()?;
    let requests: Vec<ToggleRequest> = serde_json::from_str(&json).ok()?;
    // Only machine-scope entries may be toggled through the helper.
    let mut ok = true;
    for req in requests.iter().filter(|r| r.source.admin()) {
        ok &= apply_toggle(req);
    }
    Some(if ok { 0 } else { 1 })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categorization() {
        assert_eq!(
            categorize("IDMan", "C:\\IDM\\IDMan.exe"),
            Category::DisableOk
        );
        assert_eq!(
            categorize("OfficeClickToRun", "OfficeClickToRun.exe"),
            Category::DisableOk
        );
        assert_eq!(categorize("NvContainer", "nvcontainer.exe"), Category::Keep);
        assert_eq!(
            categorize("RiotClient", "RiotClientServices.exe"),
            Category::Keep
        );
        assert_eq!(categorize("Discord", "Discord.exe"), Category::Choice);
    }
}
