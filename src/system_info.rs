//! Background collector: refreshes system data off the UI thread and
//! sends snapshots over a channel about once per second.

use crate::platform::{self, GpuInfo, RamModule};
use std::collections::HashMap;
use std::sync::mpsc::{Receiver, Sender};
use std::time::Duration;
use sysinfo::{Disks, ProcessesToUpdate, System};

#[derive(Debug, Clone, Default)]
pub struct DiskInfo {
    pub mount: String,
    pub total: u64,
    pub available: u64,
    pub removable: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ProcessInfo {
    pub name: String,
    pub memory: u64,
    pub cpu: f32,
}

#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    pub cpu_usage: f32,
    pub cpu_brand: String,
    pub cpu_cores: usize,
    pub cpu_threads: usize,
    pub mem_used: u64,
    pub mem_total: u64,
    pub mem_available: u64,
    pub disks: Vec<DiskInfo>,
    pub top_processes: Vec<ProcessInfo>,
    pub os_name: String,
    pub uptime_secs: u64,
    pub gpu: Option<GpuInfo>,
    pub ram_modules: Vec<RamModule>,
    pub elevated: bool,
}

pub fn spawn_collector() -> Receiver<Snapshot> {
    let (tx, rx): (Sender<Snapshot>, Receiver<Snapshot>) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("ferratune-collector".into())
        .spawn(move || {
            let mut sys = System::new_all();
            let mut disks = Disks::new_with_refreshed_list();
            let gpu = platform::gpu_info();
            let ram_modules = platform::ram_modules();
            let elevated = platform::is_elevated();
            let os_name = System::long_os_version().unwrap_or_else(|| "Windows".into());
            let cpu_brand = sys
                .cpus()
                .first()
                .map(|c| c.brand().trim().to_string())
                .unwrap_or_default();
            let cpu_threads = sys.cpus().len();
            let cpu_cores = System::physical_core_count().unwrap_or(cpu_threads);
            // First CPU reading needs a warm-up interval.
            std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL);
            let mut tick: u64 = 0;
            loop {
                sys.refresh_cpu_usage();
                sys.refresh_memory();
                if tick.is_multiple_of(2) {
                    sys.refresh_processes(ProcessesToUpdate::All, true);
                    disks.refresh(true);
                }
                tick += 1;

                let mut by_name: HashMap<String, ProcessInfo> = HashMap::new();
                for proc_ in sys.processes().values() {
                    let name = proc_.name().to_string_lossy().to_string();
                    let entry = by_name.entry(name.clone()).or_insert(ProcessInfo {
                        name,
                        memory: 0,
                        cpu: 0.0,
                    });
                    entry.memory += proc_.memory();
                    entry.cpu += proc_.cpu_usage();
                }
                let mut top: Vec<ProcessInfo> = by_name.into_values().collect();
                top.sort_by_key(|p| std::cmp::Reverse(p.memory));
                top.truncate(10);

                let mut disk_infos: Vec<DiskInfo> = disks
                    .iter()
                    .filter(|d| {
                        let m = d.mount_point().to_string_lossy();
                        d.total_space() > 0 && (m == "/" || m.chars().nth(1) == Some(':'))
                    })
                    .map(|d| DiskInfo {
                        mount: d.mount_point().to_string_lossy().to_string(),
                        total: d.total_space(),
                        available: d.available_space(),
                        removable: d.is_removable(),
                    })
                    .collect();
                disk_infos.sort_by(|a, b| a.mount.cmp(&b.mount));
                disk_infos.dedup_by(|a, b| a.mount == b.mount);

                let snap = Snapshot {
                    cpu_usage: sys.global_cpu_usage(),
                    cpu_brand: cpu_brand.clone(),
                    cpu_cores,
                    cpu_threads,
                    mem_used: sys.used_memory(),
                    mem_total: sys.total_memory(),
                    mem_available: sys.available_memory(),
                    disks: disk_infos,
                    top_processes: top,
                    os_name: os_name.clone(),
                    uptime_secs: System::uptime(),
                    gpu: gpu.clone(),
                    ram_modules: ram_modules.clone(),
                    elevated,
                };
                if tx.send(snap).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_secs(1));
            }
        })
        .expect("spawn collector thread");
    rx
}

pub fn fmt_bytes(bytes: u64) -> String {
    const GB: f64 = 1_073_741_824.0;
    const MB: f64 = 1_048_576.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.0} MB", b / MB)
    } else {
        format!("{:.0} KB", b / 1024.0)
    }
}

pub fn fmt_uptime(secs: u64) -> String {
    let h = secs / 3600;
    let m = (secs % 3600) / 60;
    if h >= 24 {
        format!("{} hari {} jam", h / 24, h % 24)
    } else {
        format!("{h} jam {m} menit")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formats_bytes() {
        assert_eq!(fmt_bytes(12 * 1_073_741_824), "12.0 GB");
        assert_eq!(fmt_bytes(512 * 1_048_576), "512 MB");
    }

    #[test]
    fn formats_uptime() {
        assert_eq!(fmt_uptime(3600 + 30 * 60), "1 jam 30 menit");
        assert_eq!(fmt_uptime(26 * 3600), "1 hari 2 jam");
    }
}
