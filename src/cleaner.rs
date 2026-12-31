//! Disk & Windows Cleaner.
//!
//! Safety model: every category is a fixed allowlist entry (official
//! Windows folder roots, optional filename patterns, minimum age).
//! The program never accepts arbitrary paths from the UI. Deletion
//! re-validates that each file still lives under its category root,
//! never follows symlinks/junctions, and skips locked files.
//! Admin categories run through an elevated helper (same exe) that
//! only accepts category IDs from this allowlist.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CategoryKind {
    Files,
    RecycleBin,
}

#[derive(Debug, Clone)]
pub struct Category {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub admin: bool,
    pub default_checked: bool,
    pub kind: CategoryKind,
    pub roots: Vec<PathBuf>,
    /// Exact files (not folders) belonging to this category.
    pub files: Vec<PathBuf>,
    /// Filename prefix/suffix filter, e.g. ("thumbcache_", ".db").
    pub pattern: Option<(&'static str, &'static str)>,
    pub min_age: Duration,
}

fn env_path(var: &str, rest: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|v| PathBuf::from(v).join(rest))
}

fn browser_cache_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    for browser in [
        "Google\\Chrome",
        "Microsoft\\Edge",
        "BraveSoftware\\Brave-Browser",
    ] {
        if let Some(user_data) = env_path("LOCALAPPDATA", &format!("{browser}\\User Data")) {
            if let Ok(entries) = std::fs::read_dir(&user_data) {
                for entry in entries.flatten() {
                    let profile = entry.path();
                    if profile.is_dir() {
                        roots.push(profile.join("Cache\\Cache_Data"));
                        roots.push(profile.join("Code Cache"));
                    }
                }
            }
        }
    }
    roots
}

pub fn categories() -> Vec<Category> {
    categories_with_options(false)
}

pub fn categories_with_options(include_recent_temp: bool) -> Vec<Category> {
    let h24 = Duration::from_secs(24 * 3600);
    let zero = Duration::ZERO;
    let mut cats = vec![
        Category {
            id: "user_temp",
            name: "Berkas sementara pengguna",
            description: "Berkas sementara aplikasi yang berumur lebih dari 24 jam.",
            admin: false,
            default_checked: true,
            kind: CategoryKind::Files,
            roots: std::env::var_os("TEMP").map(PathBuf::from).into_iter().collect(),
            files: vec![],
            pattern: None,
            min_age: h24,
        },
        Category {
            id: "thumbnail_cache",
            name: "Cache thumbnail",
            description: "Pratinjau gambar/folder; Windows membuatnya lagi bila perlu.",
            admin: false,
            default_checked: true,
            kind: CategoryKind::Files,
            roots: env_path("LOCALAPPDATA", "Microsoft\\Windows\\Explorer")
                .into_iter()
                .collect(),
            files: vec![],
            pattern: Some(("thumbcache_", ".db")),
            min_age: zero,
        },
        Category {
            id: "shader_cache",
            name: "Cache shader DirectX",
            description: "Cache shader game/aplikasi; dibuat lagi saat bermain, mungkin ada kompilasi ulang sesaat.",
            admin: false,
            // Unchecked by default: clearing it causes shader
            // recompilation stutter on the next play session.
            default_checked: false,
            kind: CategoryKind::Files,
            roots: [
                env_path("LOCALAPPDATA", "D3DSCache"),
                env_path("LOCALAPPDATA", "NVIDIA\\DXCache"),
                env_path("LOCALAPPDATA", "NVIDIA\\GLCache"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            files: vec![],
            pattern: None,
            min_age: zero,
        },
        Category {
            id: "user_crash",
            name: "Laporan error & crash dump pengguna",
            description: "Laporan kegagalan aplikasi lama yang sudah tidak dibutuhkan.",
            admin: false,
            default_checked: true,
            kind: CategoryKind::Files,
            roots: [
                env_path("LOCALAPPDATA", "CrashDumps"),
                env_path("LOCALAPPDATA", "Microsoft\\Windows\\WER\\ReportArchive"),
                env_path("LOCALAPPDATA", "Microsoft\\Windows\\WER\\ReportQueue"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            files: vec![],
            pattern: None,
            min_age: zero,
        },
        Category {
            id: "recycle_bin",
            name: "Recycle Bin",
            description: "Mengosongkan Recycle Bin bersifat permanen. Centang hanya bila yakin.",
            admin: false,
            default_checked: false,
            kind: CategoryKind::RecycleBin,
            roots: vec![],
            files: vec![],
            pattern: None,
            min_age: zero,
        },
        Category {
            id: "browser_cache",
            name: "Cache browser (Chrome/Edge/Brave)",
            description: "Hanya cache; cookie, riwayat, dan kata sandi tidak disentuh. Tutup browser dulu.",
            admin: false,
            default_checked: false,
            kind: CategoryKind::Files,
            roots: browser_cache_roots(),
            files: vec![],
            pattern: None,
            min_age: zero,
        },
        Category {
            id: "app_cache",
            name: "Cache aplikasi (Discord & VS Code)",
            description: "Hanya cache gambar/media; login dan pengaturan tidak disentuh. Tutup aplikasinya dulu.",
            admin: false,
            default_checked: false,
            kind: CategoryKind::Files,
            roots: [
                env_path("APPDATA", "discord\\Cache"),
                env_path("APPDATA", "discord\\Code Cache"),
                env_path("APPDATA", "discord\\GPUCache"),
                env_path("APPDATA", "Code\\Cache"),
                env_path("APPDATA", "Code\\CachedData"),
                env_path("APPDATA", "Code\\Code Cache"),
                env_path("APPDATA", "Code\\GPUCache"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            files: vec![],
            pattern: None,
            min_age: zero,
        },
        Category {
            id: "windows_temp",
            name: "Berkas sementara Windows",
            description: "Folder Temp sistem yang berumur lebih dari 24 jam. Butuh administrator.",
            admin: true,
            default_checked: true,
            kind: CategoryKind::Files,
            roots: env_path("WINDIR", "Temp").into_iter().collect(),
            files: vec![],
            pattern: None,
            min_age: h24,
        },
        Category {
            id: "windows_update_cache",
            name: "Cache Windows Update",
            description: "Unduhan update yang sudah terpasang. Butuh administrator.",
            admin: true,
            default_checked: true,
            kind: CategoryKind::Files,
            roots: [
                env_path("WINDIR", "SoftwareDistribution\\Download"),
                env_path(
                    "WINDIR",
                    "ServiceProfiles\\NetworkService\\AppData\\Local\\Microsoft\\Windows\\DeliveryOptimization\\Cache",
                ),
            ]
            .into_iter()
            .flatten()
            .collect(),
            files: vec![],
            pattern: None,
            min_age: h24,
        },
        Category {
            id: "system_crash",
            name: "Crash dump sistem",
            description: "Dump memori dan laporan error sistem lama. Butuh administrator.",
            admin: true,
            default_checked: false,
            kind: CategoryKind::Files,
            roots: [
                env_path("WINDIR", "Minidump"),
                env_path("ProgramData", "Microsoft\\Windows\\WER\\ReportArchive"),
                env_path("ProgramData", "Microsoft\\Windows\\WER\\ReportQueue"),
            ]
            .into_iter()
            .flatten()
            .collect(),
            files: env_path("WINDIR", "MEMORY.DMP").into_iter().collect(),
            pattern: None,
            min_age: zero,
        },
    ];
    if include_recent_temp {
        for cat in &mut cats {
            if cat.id == "user_temp" || cat.id == "windows_temp" {
                cat.min_age = Duration::ZERO;
            }
        }
    }
    cats
}

#[derive(Debug, Clone, Default)]
pub struct ScanResult {
    pub category_id: String,
    pub total_bytes: u64,
    pub file_count: usize,
    /// (path, size) for every file found; UI shows a sample.
    pub files: Vec<(PathBuf, u64)>,
}

pub enum ScanEvent {
    Category(Box<ScanResult>),
    Done,
}

fn file_matches(cat: &Category, path: &Path, modified: SystemTime) -> bool {
    if let Some((prefix, suffix)) = cat.pattern {
        let name = path.file_name().map(|n| n.to_string_lossy().to_lowercase());
        match name {
            Some(n) if n.starts_with(prefix) && n.ends_with(suffix) => {}
            _ => return false,
        }
    }
    if cat.min_age > Duration::ZERO {
        match modified.elapsed() {
            Ok(age) if age >= cat.min_age => {}
            _ => return false,
        }
    }
    true
}

fn scan_dir(cat: &Category, dir: &Path, cancel: &AtomicBool, out: &mut Vec<(PathBuf, u64)>) {
    if cancel.load(Ordering::Relaxed) {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let Ok(file_type) = entry.file_type() else {
            continue;
        };
        if file_type.is_symlink() {
            continue; // never follow links out of the allowlisted root
        }
        let path = entry.path();
        if file_type.is_dir() {
            scan_dir(cat, &path, cancel, out);
        } else if file_type.is_file() {
            if let Ok(meta) = entry.metadata() {
                let modified = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                if file_matches(cat, &path, modified) {
                    out.push((path, meta.len()));
                }
            }
        }
    }
}

pub fn scan_category(cat: &Category, cancel: &AtomicBool) -> ScanResult {
    let mut files = Vec::new();
    match cat.kind {
        CategoryKind::RecycleBin => {
            let (bytes, count) = crate::platform::recycle_bin_size();
            return ScanResult {
                category_id: cat.id.to_string(),
                total_bytes: bytes,
                file_count: count,
                files,
            };
        }
        CategoryKind::Files => {
            for root in &cat.roots {
                scan_dir(cat, root, cancel, &mut files);
            }
            for file in &cat.files {
                if let Ok(meta) = std::fs::metadata(file) {
                    if meta.is_file() {
                        files.push((file.clone(), meta.len()));
                    }
                }
            }
        }
    }
    ScanResult {
        category_id: cat.id.to_string(),
        total_bytes: files.iter().map(|(_, s)| s).sum(),
        file_count: files.len(),
        files,
    }
}

pub fn spawn_scan(
    cancel: std::sync::Arc<AtomicBool>,
    tx: Sender<ScanEvent>,
    include_recent_temp: bool,
) {
    std::thread::Builder::new()
        .name("ferratune-scan".into())
        .spawn(move || {
            for cat in categories_with_options(include_recent_temp) {
                if cancel.load(Ordering::Relaxed) {
                    break;
                }
                let result = scan_category(&cat, &cancel);
                if tx.send(ScanEvent::Category(Box::new(result))).is_err() {
                    return;
                }
            }
            let _ = tx.send(ScanEvent::Done);
        })
        .expect("spawn scan thread");
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CleanReport {
    pub freed_bytes: u64,
    pub deleted_files: usize,
    pub skipped_files: usize,
    pub notes: Vec<String>,
}

impl CleanReport {
    pub fn merge(&mut self, other: CleanReport) {
        self.freed_bytes += other.freed_bytes;
        self.deleted_files += other.deleted_files;
        self.skipped_files += other.skipped_files;
        self.notes.extend(other.notes);
    }
}

/// True when `path` (canonicalized) stays inside `root` (canonicalized).
pub fn path_inside_root(root: &Path, path: &Path) -> bool {
    let (Ok(root), Ok(path)) = (root.canonicalize(), path.canonicalize()) else {
        return false;
    };
    path.starts_with(&root) && path != root
}

fn delete_files(cat: &Category, files: &[(PathBuf, u64)], cancel: &AtomicBool) -> CleanReport {
    let mut report = CleanReport::default();
    let mut dirs: Vec<PathBuf> = Vec::new();
    for (path, size) in files {
        if cancel.load(Ordering::Relaxed) {
            report.notes.push("Dibatalkan pengguna.".into());
            break;
        }
        let allowed = cat.files.iter().any(|f| f == path)
            || cat.roots.iter().any(|r| path_inside_root(r, path));
        if !allowed {
            report.skipped_files += 1;
            continue;
        }
        match std::fs::remove_file(path) {
            Ok(()) => {
                report.freed_bytes += size;
                report.deleted_files += 1;
                if let Some(parent) = path.parent() {
                    dirs.push(parent.to_path_buf());
                }
            }
            Err(_) => report.skipped_files += 1, // locked / in use: skip, never force
        }
    }
    // Remove now-empty subdirectories, deepest first, never the roots.
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    dirs.dedup();
    for dir in dirs {
        if cat.roots.iter().any(|r| path_inside_root(r, &dir)) {
            let _ = std::fs::remove_dir(&dir);
        }
    }
    report
}

/// Clean the given categories. Admin categories are handled by the
/// caller (elevated helper) unless this process is already elevated.
pub fn clean_categories(
    selected: &[String],
    scans: &std::collections::HashMap<String, ScanResult>,
    cancel: &AtomicBool,
) -> CleanReport {
    let mut report = CleanReport::default();
    for cat in categories_with_options(true) {
        if !selected.iter().any(|id| id == cat.id) {
            continue;
        }
        match cat.kind {
            CategoryKind::RecycleBin => {
                let (bytes, count) = crate::platform::recycle_bin_size();
                if crate::platform::empty_recycle_bin() {
                    report.freed_bytes += bytes;
                    report.deleted_files += count;
                } else {
                    report.notes.push("Recycle Bin gagal dikosongkan.".into());
                }
            }
            CategoryKind::Files => {
                if let Some(scan) = scans.get(cat.id) {
                    report.merge(delete_files(&cat, &scan.files, cancel));
                }
            }
        }
    }
    report
}

/// Elevated helper entry point: `--helper-clean id1,id2 [--include-recent]`.
/// Only admin allowlist IDs are accepted; anything else is ignored. The
/// report is written to FerraTune's own fixed data path, never to a
/// caller-supplied path. Returns Some(exit_code) in helper mode.
pub fn helper_main(args: &[String]) -> Option<i32> {
    let pos = args.iter().position(|a| a == "--helper-clean")?;
    let ids: Vec<String> = args
        .get(pos + 1)
        .map(|s| s.split(',').map(|x| x.to_string()).collect())
        .unwrap_or_default();
    let include_recent = args.iter().any(|a| a == "--include-recent");

    let cancel = AtomicBool::new(false);
    let mut report = CleanReport::default();
    for cat in categories_with_options(include_recent)
        .into_iter()
        .filter(|c| c.admin && ids.iter().any(|id| id == c.id))
    {
        let scan = scan_category(&cat, &cancel);
        report.merge(delete_files(&cat, &scan.files, &cancel));
    }
    if let Some(path) = crate::config::helper_clean_result_path() {
        if let Some(parent) = path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(json) = serde_json::to_string(&report) {
            let _ = std::fs::write(path, json);
        }
    }
    Some(0)
}

/// Folders never entered when scanning a whole drive.
const SKIP_DIRS: [&str; 6] = [
    "$recycle.bin",
    "system volume information",
    "windows",
    "program files",
    "program files (x86)",
    "programdata",
];

fn walk_drive(root: &Path, cancel: &AtomicBool, on_file: &mut dyn FnMut(&Path, u64)) {
    fn inner(dir: &Path, cancel: &AtomicBool, on_file: &mut dyn FnMut(&Path, u64)) {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            if cancel.load(Ordering::Relaxed) {
                return;
            }
            let Ok(file_type) = entry.file_type() else {
                continue;
            };
            if file_type.is_symlink() {
                continue;
            }
            let path = entry.path();
            if file_type.is_dir() {
                let name = entry.file_name().to_string_lossy().to_lowercase();
                if SKIP_DIRS.contains(&name.as_str()) {
                    continue;
                }
                inner(&path, cancel, on_file);
            } else if file_type.is_file() {
                if let Ok(meta) = entry.metadata() {
                    on_file(&path, meta.len());
                }
            }
        }
    }
    inner(root, cancel, on_file);
}

/// Junk on a non-system drive: Thumbs.db and *.tmp older than 7 days.
pub fn scan_drive_junk(root: &Path, cancel: &AtomicBool) -> Vec<(PathBuf, u64)> {
    let mut out = Vec::new();
    walk_drive(root, cancel, &mut |path, size| {
        if out.len() >= 5000 {
            return;
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().to_lowercase())
            .unwrap_or_default();
        let is_thumbs = name == "thumbs.db";
        let is_old_tmp = name.ends_with(".tmp")
            && std::fs::metadata(path)
                .and_then(|m| m.modified())
                .map(|t| {
                    t.elapsed()
                        .map(|a| a > Duration::from_secs(7 * 24 * 3600))
                        .unwrap_or(false)
                })
                .unwrap_or(false);
        if is_thumbs || is_old_tmp {
            out.push((path.to_path_buf(), size));
        }
    });
    out
}

pub fn delete_drive_junk(root: &Path, files: &[(PathBuf, u64)]) -> CleanReport {
    let mut report = CleanReport::default();
    for (path, size) in files {
        if !path_inside_root(root, path) {
            report.skipped_files += 1;
            continue;
        }
        match std::fs::remove_file(path) {
            Ok(()) => {
                report.freed_bytes += size;
                report.deleted_files += 1;
            }
            Err(_) => report.skipped_files += 1,
        }
    }
    report
}

#[derive(Debug, Clone, Default)]
pub struct DiskAnalysis {
    pub root: String,
    pub total_bytes: u64,
    pub file_count: usize,
    /// (top-level folder or "(berkas di akar)", bytes, files), largest first.
    pub top_folders: Vec<(String, u64, usize)>,
    /// Largest files, largest first (max 50).
    pub largest_files: Vec<(PathBuf, u64)>,
}

pub fn analyze_drive(root: &Path, cancel: &AtomicBool) -> DiskAnalysis {
    let mut folders: std::collections::HashMap<String, (u64, usize)> = Default::default();
    let mut largest: Vec<(PathBuf, u64)> = Vec::new();
    let mut total = 0u64;
    let mut count = 0usize;
    walk_drive(root, cancel, &mut |path, size| {
        total += size;
        count += 1;
        let top = path
            .strip_prefix(root)
            .ok()
            .and_then(|rel| rel.components().next())
            .map(|c| c.as_os_str().to_string_lossy().to_string())
            .unwrap_or_else(|| "(lainnya)".into());
        let key = if path.parent() == Some(root) {
            "(berkas di akar drive)".to_string()
        } else {
            top
        };
        let e = folders.entry(key).or_default();
        e.0 += size;
        e.1 += 1;
        if largest.len() < 50 || size > largest.last().map(|(_, s)| *s).unwrap_or(0) {
            largest.push((path.to_path_buf(), size));
            largest.sort_by_key(|(_, s)| std::cmp::Reverse(*s));
            largest.truncate(50);
        }
    });
    let mut top_folders: Vec<(String, u64, usize)> =
        folders.into_iter().map(|(k, (b, n))| (k, b, n)).collect();
    top_folders.sort_by_key(|(_, b, _)| std::cmp::Reverse(*b));
    top_folders.truncate(20);
    DiskAnalysis {
        root: root.display().to_string(),
        total_bytes: total,
        file_count: count,
        top_folders,
        largest_files: largest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ferratune-test-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub")).unwrap();
        std::fs::write(dir.join("a.tmp"), b"12345").unwrap();
        std::fs::write(dir.join("sub/b.tmp"), b"123").unwrap();
        dir
    }

    #[test]
    fn path_safety() {
        let dir = fixture("path");
        assert!(path_inside_root(&dir, &dir.join("a.tmp")));
        assert!(!path_inside_root(&dir, &dir));
        assert!(!path_inside_root(&dir, Path::new("/etc/hosts")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn scan_and_delete_fixture() {
        let dir = fixture("scan");
        let cat = Category {
            id: "test",
            name: "test",
            description: "",
            admin: false,
            default_checked: true,
            kind: CategoryKind::Files,
            roots: vec![dir.clone()],
            files: vec![],
            pattern: None,
            min_age: Duration::ZERO,
        };
        let cancel = AtomicBool::new(false);
        let scan = scan_category(&cat, &cancel);
        assert_eq!(scan.file_count, 2);
        assert_eq!(scan.total_bytes, 8);
        let report = delete_files(&cat, &scan.files, &cancel);
        assert_eq!(report.deleted_files, 2);
        assert_eq!(report.freed_bytes, 8);
        assert!(dir.exists(), "root itself must survive");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
