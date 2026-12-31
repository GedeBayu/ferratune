//! In-app updater backed by GitHub Releases.
//!
//! Checks the public repo's releases (including prereleases while
//! FerraTune is in milestone builds), downloads the `FerraTune.exe`
//! asset, verifies its SHA-256 against the release's `.sha256` asset,
//! then swaps the running executable and restarts. Nothing is
//! downloaded or installed without the user pressing the button.

use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::cmp::Ordering;
use std::io::Read;
use std::path::PathBuf;

/// Version of this build. Bump together with each GitHub Release tag
/// (see docs/RELEASING.md).
pub const CURRENT_VERSION: &str = "0.2.0-alpha.12";

const RELEASES_API: &str = "https://api.github.com/repos/GedeBayu/ferratune/releases?per_page=10";

#[derive(Debug, Clone, Deserialize)]
pub struct Asset {
    pub name: String,
    pub browser_download_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Release {
    pub tag_name: String,
    // Part of the GitHub API payload; not shown in the UI.
    #[allow(dead_code)]
    pub name: String,
    pub body: Option<String>,
    pub assets: Vec<Asset>,
}

impl Release {
    pub fn version(&self) -> &str {
        self.tag_name.trim_start_matches('v')
    }
    pub fn exe_asset(&self) -> Option<&Asset> {
        self.assets.iter().find(|a| a.name == "FerraTune.exe")
    }
    pub fn sha_asset(&self) -> Option<&Asset> {
        self.assets
            .iter()
            .find(|a| a.name == "FerraTune.exe.sha256")
    }
}

/// Compare "0.1.0-milestone.48" style versions: numeric core first, a
/// plain release beats a prerelease of the same core, prerelease
/// segments compare numerically where possible.
pub fn compare_versions(a: &str, b: &str) -> Ordering {
    let (core_a, pre_a) = split_version(a);
    let (core_b, pre_b) = split_version(b);
    for i in 0..3 {
        match core_a[i].cmp(&core_b[i]) {
            Ordering::Equal => {}
            other => return other,
        }
    }
    match (pre_a.is_empty(), pre_b.is_empty()) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Greater,
        (false, true) => Ordering::Less,
        (false, false) => {
            for i in 0..pre_a.len().max(pre_b.len()) {
                let x = pre_a.get(i).map(|s| s.as_str()).unwrap_or("");
                let y = pre_b.get(i).map(|s| s.as_str()).unwrap_or("");
                let ord = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(n), Ok(m)) => n.cmp(&m),
                    _ => x.cmp(y),
                };
                if ord != Ordering::Equal {
                    return ord;
                }
            }
            Ordering::Equal
        }
    }
}

fn split_version(v: &str) -> ([u64; 3], Vec<String>) {
    let v = v.trim().trim_start_matches('v');
    let (core, pre) = match v.split_once('-') {
        Some((c, p)) => (c, p),
        None => (v, ""),
    };
    let mut nums = [0u64; 3];
    for (i, part) in core.split('.').take(3).enumerate() {
        nums[i] = part.parse().unwrap_or(0);
    }
    let pre_parts = if pre.is_empty() {
        Vec::new()
    } else {
        pre.split('.').map(|s| s.to_string()).collect()
    };
    (nums, pre_parts)
}

fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    // Ring provider: cross-compiles cleanly to Windows MSVC.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    ureq::get(url)
        .header("User-Agent", "FerraTune")
        .header("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| e.to_string())
}

/// Newest release newer than this build, if any.
pub fn check_for_update() -> Result<Option<Release>, String> {
    match check_via_api() {
        Ok(found) => Ok(found),
        Err(_) => check_via_atom(),
    }
}

fn check_via_atom() -> Result<Option<Release>, String> {
    // The releases Atom feed is not subject to the unauthenticated
    // API rate limit (60/hour) that milestone testing easily hits.
    let bytes = download("https://github.com/GedeBayu/ferratune/releases.atom")?;
    let text = String::from_utf8_lossy(&bytes);
    let mut newest: Option<Release> = None;
    for part in text.split("/releases/tag/").skip(1) {
        let tag: String = part
            .chars()
            .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_'))
            .collect();
        if tag.is_empty() {
            continue;
        }
        let base = format!("https://github.com/GedeBayu/ferratune/releases/download/{tag}");
        let release = Release {
            name: format!("FerraTune {tag}"),
            body: None,
            assets: vec![
                Asset {
                    name: "FerraTune.exe".to_string(),
                    browser_download_url: format!("{base}/FerraTune.exe"),
                },
                Asset {
                    name: "FerraTune.exe.sha256".to_string(),
                    browser_download_url: format!("{base}/FerraTune.exe.sha256"),
                },
            ],
            tag_name: tag,
        };
        if newest
            .as_ref()
            .is_none_or(|n| compare_versions(release.version(), n.version()) == Ordering::Greater)
        {
            newest = Some(release);
        }
    }
    Ok(newest.filter(|r| compare_versions(r.version(), CURRENT_VERSION) == Ordering::Greater))
}

fn check_via_api() -> Result<Option<Release>, String> {
    let bytes = download(RELEASES_API)?;
    let releases: Vec<Release> = serde_json::from_slice(&bytes).map_err(|e| e.to_string())?;
    let newest = releases
        .into_iter()
        .filter(|r| r.exe_asset().is_some() && r.sha_asset().is_some())
        .max_by(|a, b| compare_versions(a.version(), b.version()));
    Ok(newest.filter(|r| compare_versions(r.version(), CURRENT_VERSION) == Ordering::Greater))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let mut resp = get(url)?;
    let mut buf = Vec::new();
    resp.body_mut()
        .as_reader()
        .read_to_end(&mut buf)
        .map_err(|e| e.to_string())?;
    Ok(buf)
}

/// Download, verify SHA-256, swap the executable, and relaunch.
/// On success this process should exit immediately.
pub fn download_and_install(release: &Release) -> Result<(), String> {
    let exe_asset = release
        .exe_asset()
        .ok_or("Aset FerraTune.exe tidak ada di rilis.")?;
    let sha_asset = release
        .sha_asset()
        .ok_or("Aset SHA-256 tidak ada di rilis.")?;
    let expected = String::from_utf8_lossy(&download(&sha_asset.browser_download_url)?)
        .split_whitespace()
        .next()
        .unwrap_or("")
        .to_lowercase();
    let bytes = download(&exe_asset.browser_download_url)?;
    let actual = format!("{:x}", Sha256::digest(&bytes));
    if actual != expected {
        return Err("Verifikasi SHA-256 gagal; pemasangan dibatalkan.".into());
    }

    let current = std::env::current_exe().map_err(|e| e.to_string())?;
    let staging: PathBuf = std::env::temp_dir().join("FerraTune-update.exe");
    std::fs::write(&staging, &bytes).map_err(|e| e.to_string())?;

    let old = current.with_extension("exe.old");
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&current, &old).map_err(|e| e.to_string())?;
    if let Err(e) = std::fs::copy(&staging, &current) {
        let _ = std::fs::rename(&old, &current); // roll back
        return Err(e.to_string());
    }
    std::process::Command::new(&current)
        .spawn()
        .map_err(|e| e.to_string())?;
    Ok(())
}

/// Remove the previous executable left behind by an update.
pub fn cleanup_old_exe() {
    if let Ok(current) = std::env::current_exe() {
        let _ = std::fs::remove_file(current.with_extension("exe.old"));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_ordering() {
        assert_eq!(
            compare_versions("0.1.0-milestone.2", "0.1.0-milestone.1"),
            Ordering::Greater
        );
        assert_eq!(
            compare_versions("0.1.0-milestone.48", "0.1.0-milestone.2"),
            Ordering::Greater
        );
        assert_eq!(
            compare_versions("0.1.0", "0.1.0-milestone.48"),
            Ordering::Greater
        );
        assert_eq!(compare_versions("v0.2.0", "0.1.9"), Ordering::Greater);
        assert_eq!(
            compare_versions("0.1.0-milestone.48", "0.1.0-milestone.48"),
            Ordering::Equal
        );
    }
}
