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

pub fn apply_manual(names: &[String]) -> String {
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
    if !changed.is_empty() {
        let path = backup_path();
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        let mut existing: Vec<String> = std::fs::read_to_string(&path)
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default();
        for name in &changed {
            if !existing.contains(name) {
                existing.push(name.clone());
            }
        }
        let _ = std::fs::write(
            &path,
            serde_json::to_string_pretty(&existing).unwrap_or_default(),
        );
    }
    crate::config::log_line(&format!(
        "Service optimizer: {} diubah ke Manual. {}",
        changed.len(),
        notes.join("; ")
    ));
    format!(
        "{} service diubah ke Manual.{}",
        changed.len(),
        if notes.is_empty() {
            String::new()
        } else {
            format!(" {}", notes.join("; "))
        }
    )
}

pub fn restore_services() -> String {
    let path = backup_path();
    let names: Vec<String> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    if names.is_empty() {
        return "Belum ada backup service.".to_string();
    }
    let mut restored = 0usize;
    for name in &names {
        let script = format!(
            "Set-Service -Name '{}' -StartupType Automatic -ErrorAction Stop",
            name.replace('\'', "''")
        );
        if run_ps(&script).is_ok() {
            restored += 1;
        }
    }
    let _ = std::fs::remove_file(&path);
    crate::config::log_line(&format!(
        "Service optimizer: {restored} service dipulihkan ke Automatic."
    ));
    format!("{restored} service dipulihkan ke Automatic.")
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
