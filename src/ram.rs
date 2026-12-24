//! RAM full clean + third-party service optimizer, ported from the
//! user's ram_optimizer.ps1 (ValoSuite).

use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct ServiceCandidate {
    #[serde(rename = "Name")]
    pub name: String,
    #[serde(rename = "DisplayName")]
    pub display_name: String,
    #[serde(rename = "State")]
    pub state: String,
    #[serde(rename = "RamMB")]
    pub ram_mb: f64,
    #[serde(rename = "AutoSafe")]
    pub auto_safe: bool,
}

const PROTECTED: &[&str] = &[
    "vgc",
    "vgk",
    "vanguard",
    "riot",
    "easyanticheat",
    "battleye",
    "faceit",
    "rawaccel",
    "nvidia",
    "nvdisplay",
    "nvcontainer",
    "amd",
    "radeon",
    "realtek",
    "intel",
    "nahimic",
    "dolby",
    "voicemeeter",
    "vb-audio",
    "lenovo",
    "legion",
    "vantage",
    "fnhotkey",
    "synaptics",
    "elan",
    "logitech",
    "razer",
    "corsair",
    "steelseries",
    "defender",
    "antivirus",
    "kaspersky",
    "bitdefender",
    "malwarebytes",
    "wireguard",
    "openvpn",
    "tailscale",
    "cloudflare",
    "warp",
    "autodesk",
    "adsk",
    "flexnet",
    "flexera",
    "fnplicensing",
    "clicktorun",
    "osppsvc",
    "valoboost",
    "renaccel",
    "keyremapper",
    "voicemixer",
    "valosuite",
    "ferratune",
    "wsl",
    "docker",
    "hyper-v",
];

const AUTO_SAFE: &[&str] = &[
    "update",
    "updater",
    "telemetry",
    "notif",
    "notifier",
    "helper",
    "monitor",
    "companion",
    "crash",
    "report",
    "chaos",
    "cosmos",
    "mumu",
    "epson",
    "canon",
    "stardesk",
    "anydesk",
    "teamviewer",
    "adobe",
    "google",
    "edgeupdate",
    "brave",
    "mozilla",
    "medal",
    "discord",
    "steam",
    "epic",
    "asus",
    "armoury",
    "rgb",
];

fn run_ps(script: &str) -> Result<String, String> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let output = std::process::Command::new("powershell.exe")
            .args([
                "-NoProfile",
                "-ExecutionPolicy",
                "Bypass",
                "-Command",
                script,
            ])
            .creation_flags(0x0800_0000)
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(String::from_utf8_lossy(&output.stdout).to_string())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().to_string())
        }
    }
    #[cfg(not(windows))]
    {
        let _ = script;
        Err("Hanya tersedia di Windows.".to_string())
    }
}

pub fn list_candidates() -> Result<Vec<ServiceCandidate>, String> {
    let script = r#"
$winDir = $env:SystemRoot.TrimEnd('\').ToLower()
Get-CimInstance Win32_Service -Filter "StartMode='Auto'" | ForEach-Object {
  $p = $_.PathName
  if ([string]::IsNullOrWhiteSpace($p)) { return }
  $p = $p.Trim()
  if ($p.StartsWith('"')) { $e = $p.IndexOf('"',1); if ($e -gt 1) { $p = $p.Substring(1,$e-1) } }
  else { $i = $p.ToLower().IndexOf('.exe'); if ($i -gt 0) { $p = $p.Substring(0,$i+4) } }
  $exe = [Environment]::ExpandEnvironmentVariables($p)
  $low = $exe.ToLower()
  if ($low.StartsWith($winDir) -or $low -like '*\svchost.exe') { return }
  $ram = 0.0
  if ($_.ProcessId -gt 0) { $pr = Get-Process -Id $_.ProcessId -ErrorAction SilentlyContinue; if ($pr) { $ram = [math]::Round($pr.WorkingSet64/1MB,1) } }
  [PSCustomObject]@{ Name=$_.Name; DisplayName=$_.DisplayName; State=$_.State; RamMB=$ram; ExePath=$exe }
} | ConvertTo-Json -Compress
"#;
    let out = run_ps(script)?;
    let trimmed = out.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    #[derive(Deserialize)]
    struct Raw {
        #[serde(rename = "Name")]
        name: String,
        #[serde(rename = "DisplayName")]
        display_name: String,
        #[serde(rename = "State")]
        state: String,
        #[serde(rename = "RamMB")]
        ram_mb: f64,
        #[serde(rename = "ExePath")]
        exe_path: String,
    }
    let raws: Vec<Raw> = if trimmed.starts_with('[') {
        serde_json::from_str(trimmed).map_err(|e| e.to_string())?
    } else {
        vec![serde_json::from_str(trimmed).map_err(|e| e.to_string())?]
    };
    let mut result: Vec<ServiceCandidate> = raws
        .into_iter()
        .filter_map(|raw| {
            let check =
                format!("{} {} {}", raw.name, raw.display_name, raw.exe_path).to_lowercase();
            if PROTECTED.iter().any(|p| check.contains(p)) {
                return None;
            }
            Some(ServiceCandidate {
                auto_safe: AUTO_SAFE.iter().any(|p| check.contains(p)),
                name: raw.name,
                display_name: raw.display_name,
                state: raw.state,
                ram_mb: raw.ram_mb,
            })
        })
        .collect();
    result.sort_by(|a, b| {
        b.ram_mb
            .partial_cmp(&a.ram_mb)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    Ok(result)
}

fn backup_path() -> std::path::PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(std::env::temp_dir);
    base.join("FerraTune").join("service-backup.json")
}

fn load_backup() -> Vec<String> {
    std::fs::read_to_string(backup_path())
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// Persist the backup list. An empty list removes the backup file.
fn save_backup(names: &[String]) -> Result<(), String> {
    let path = backup_path();
    if names.is_empty() {
        return match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        };
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let text = serde_json::to_string_pretty(names).map_err(|e| e.to_string())?;
    std::fs::write(&path, text).map_err(|e| e.to_string())
}

/// Existing backup plus new names, without duplicates, order preserved.
fn merged_backup(existing: &[String], names: &[String]) -> Vec<String> {
    let mut out = existing.to_vec();
    for name in names {
        if !out.contains(name) {
            out.push(name.clone());
        }
    }
    out
}

/// Backup entries that still need restoring after a restore attempt:
/// everything except the services that were successfully restored.
fn remaining_backup(names: &[String], restored: &[String]) -> Vec<String> {
    names
        .iter()
        .filter(|n| !restored.contains(n))
        .cloned()
        .collect()
}

pub fn apply_manual(names: &[String]) -> String {
    if names.is_empty() {
        return "Tidak ada service terpilih.".to_string();
    }
    // Backup first, before changing anything: if the backup cannot be
    // written, no service is touched, so every change stays reversible
    // even if the app dies mid-way.
    let existing = load_backup();
    if let Err(e) = save_backup(&merged_backup(&existing, names)) {
        crate::config::log_line(&format!(
            "Service optimizer: backup gagal ditulis ({e}); tidak ada service diubah."
        ));
        return format!("Backup service gagal ditulis ({e}); tidak ada service yang diubah.");
    }
    let mut changed: Vec<String> = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for name in names {
        let script = format!(
            "Set-Service -Name '{}' -StartupType Manual -ErrorAction Stop; Stop-Service -Name '{}' -Force -ErrorAction SilentlyContinue",
            name.replace('\'', "''"),
            name.replace('\'', "''")
        );
        match run_ps(&script) {
            Ok(_) => changed.push(name.clone()),
            Err(e) => notes.push(format!("{name} dilewati: {e}")),
        }
    }
    // Prune the pre-written backup down to what actually changed (plus
    // whatever was already backed up before). If this write fails, the
    // broader pre-change backup stays, which is still safe to restore.
    let mut backup_note = String::new();
    if let Err(e) = save_backup(&merged_backup(&existing, &changed)) {
        backup_note = format!(" Backup akhir gagal diperbarui ({e}); backup awal tetap ada.");
    }
    crate::config::log_line(&format!(
        "Service optimizer: {} diubah ke Manual. {}{}",
        changed.len(),
        notes.join("; "),
        backup_note
    ));
    format!(
        "{} service diubah ke Manual.{}{}",
        changed.len(),
        if notes.is_empty() {
            String::new()
        } else {
            format!(" {}", notes.join("; "))
        },
        backup_note
    )
}

pub fn restore_services() -> String {
    let names = load_backup();
    if names.is_empty() {
        return "Belum ada backup service.".to_string();
    }
    let mut restored: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for name in &names {
        let script = format!(
            "Set-Service -Name '{}' -StartupType Automatic -ErrorAction Stop",
            name.replace('\'', "''")
        );
        match run_ps(&script) {
            Ok(_) => restored.push(name.clone()),
            Err(e) => failed.push(format!("{name} ({e})")),
        }
    }
    // Keep the backup for everything that did not restore; only a full
    // success clears it.
    let remaining = remaining_backup(&names, &restored);
    let mut backup_note = String::new();
    if let Err(e) = save_backup(&remaining) {
        backup_note = format!(" Backup gagal diperbarui ({e}).");
    }
    crate::config::log_line(&format!(
        "Service optimizer: {} service dipulihkan ke Automatic, {} gagal. {}{}",
        restored.len(),
        failed.len(),
        failed.join("; "),
        backup_note
    ));
    if failed.is_empty() {
        format!(
            "{} service dipulihkan ke Automatic.{}",
            restored.len(),
            backup_note
        )
    } else {
        format!(
            "{} service dipulihkan ke Automatic, {} gagal: {}. Backup dipertahankan untuk yang gagal.{}",
            restored.len(),
            failed.len(),
            failed.join("; "),
            backup_note
        )
    }
}

pub fn memory_compression() -> String {
    match run_ps("(Get-MMAgent).MemoryCompression") {
        Ok(out) => match out.trim() {
            "True" => "Aktif".to_string(),
            "False" => "Mati".to_string(),
            other => other.to_string(),
        },
        Err(e) => format!("Tidak diketahui ({e})"),
    }
}

pub fn enable_memory_compression() -> String {
    match run_ps("Enable-MMAgent -MemoryCompression -ErrorAction Stop") {
        Ok(_) => "Memory Compression diaktifkan.".to_string(),
        Err(e) => format!("Gagal mengaktifkan (perlu administrator): {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn backup_merge_dedupes_and_keeps_order() {
        let existing = names(&["AlphaSvc", "BetaSvc"]);
        let planned = names(&["BetaSvc", "GammaSvc"]);
        assert_eq!(
            merged_backup(&existing, &planned),
            names(&["AlphaSvc", "BetaSvc", "GammaSvc"])
        );
        // Pruning after apply keeps prior backup plus actual changes.
        assert_eq!(
            merged_backup(&existing, &names(&["GammaSvc"])),
            names(&["AlphaSvc", "BetaSvc", "GammaSvc"])
        );
        assert_eq!(merged_backup(&[], &[]), Vec::<String>::new());
    }

    #[test]
    fn restore_keeps_backup_for_failures() {
        let backup = names(&["AlphaSvc", "BetaSvc", "GammaSvc"]);
        // Partial restore: only the restored name leaves the backup.
        assert_eq!(
            remaining_backup(&backup, &names(&["BetaSvc"])),
            names(&["AlphaSvc", "GammaSvc"])
        );
        // Nothing restored: backup stays whole.
        assert_eq!(remaining_backup(&backup, &[]), backup);
        // Full restore: backup clears.
        assert_eq!(remaining_backup(&backup, &backup), Vec::<String>::new());
    }
}
