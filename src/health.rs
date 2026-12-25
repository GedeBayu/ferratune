//! Skor Kesehatan: transparent 0-100 score. Starts at 100 and only
//! subtracts for real, explainable conditions. Every deduction is
//! listed so the number can always be justified to the owner.

use crate::system_info::{fmt_bytes, Snapshot};
use std::collections::VecDeque;

pub struct Deduction {
    pub points: i32,
    pub reason: String,
    /// Module tab the recommendation button opens, if any.
    pub tab: Option<usize>,
    pub action: Option<&'static str>,
}

pub struct Health {
    pub score: i32,
    pub deductions: Vec<Deduction>,
}

fn pct(part: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        part as f32 * 100.0 / total as f32
    }
}

pub fn evaluate(snap: &Snapshot, cpu_history: &VecDeque<f32>) -> Health {
    let mut deductions = Vec::new();

    // RAM pressure: free below 70%, then -1 per 2% up to -15.
    let ram_pct = pct(snap.mem_used, snap.mem_total);
    if ram_pct > 70.0 {
        let points = (((ram_pct - 70.0) / 2.0).ceil() as i32).clamp(1, 15);
        deductions.push(Deduction {
            points,
            reason: format!(
                "RAM terpakai {ram_pct:.0}% ({} dari {}).",
                fmt_bytes(snap.mem_used),
                fmt_bytes(snap.mem_total)
            ),
            tab: Some(3),
            action: Some("Buka Valorant Boost"),
        });
    }

    // Single-channel RAM is the biggest hardware bottleneck here.
    if snap.ram_modules.len() == 1 {
        let m = &snap.ram_modules[0];
        deductions.push(Deduction {
            points: 8,
            reason: format!(
                "RAM single-channel: 1 keping {}{}. Keping kedua sejenis untuk dual-channel adalah peningkatan terbesar.",
                fmt_bytes(m.capacity_bytes),
                if m.speed_mhz > 0 {
                    format!(" {} MHz", m.speed_mhz)
                } else {
                    String::new()
                }
            ),
            tab: None,
            action: None,
        });
    }

    // System disk free space below 15%: -1 per 1% down to -10.
    if let Some(d) = snap.disks.iter().find(|d| !d.removable && d.total > 0) {
        let free_pct = pct(d.available, d.total);
        if free_pct < 15.0 {
            let points = ((15.0 - free_pct).ceil() as i32).clamp(1, 10);
            deductions.push(Deduction {
                points,
                reason: format!(
                    "Ruang bebas {} tinggal {} dari {} ({free_pct:.0}%).",
                    d.mount,
                    fmt_bytes(d.available),
                    fmt_bytes(d.total)
                ),
                tab: Some(1),
                action: Some("Buka Cleaner"),
            });
        }
    }

    // Sustained CPU load over the recent history window.
    if cpu_history.len() >= 10 {
        let avg = cpu_history.iter().sum::<f32>() / cpu_history.len() as f32;
        if avg > 80.0 {
            deductions.push(Deduction {
                points: 10,
                reason: format!(
                    "CPU rata-rata {avg:.0}% belakangan ini (beban berat terus-menerus)."
                ),
                tab: Some(2),
                action: Some("Buka Startup"),
            });
        }
    }

    // Long uptime without restart.
    if snap.uptime_secs > 7 * 24 * 3600 {
        deductions.push(Deduction {
            points: 5,
            reason: format!(
                "Menyala {} hari tanpa restart.",
                snap.uptime_secs / (24 * 3600)
            ),
            tab: None,
            action: None,
        });
    }

    // One very heavy app.
    if let Some(top) = snap.top_processes.first() {
        if top.memory > 3 * 1024 * 1024 * 1024 {
            deductions.push(Deduction {
                points: 5,
                reason: format!(
                    "Aplikasi terberat {} memakai {}.",
                    top.name,
                    fmt_bytes(top.memory)
                ),
                tab: Some(3),
                action: Some("Buka Valorant Boost"),
            });
        }
    }

    let total: i32 = deductions.iter().map(|d| d.points).sum();
    Health {
        score: (100 - total).clamp(0, 100),
        deductions,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::platform::RamModule;
    use crate::system_info::{DiskInfo, ProcessInfo};

    fn base() -> Snapshot {
        Snapshot {
            mem_used: 4 * 1024 * 1024 * 1024,
            mem_total: 12 * 1024 * 1024 * 1024,
            disks: vec![DiskInfo {
                mount: "C:\\".into(),
                total: 500 * 1024 * 1024 * 1024,
                available: 300 * 1024 * 1024 * 1024,
                removable: false,
            }],
            ram_modules: vec![
                RamModule {
                    capacity_bytes: 8 * 1024 * 1024 * 1024,
                    speed_mhz: 5600,
                },
                RamModule {
                    capacity_bytes: 8 * 1024 * 1024 * 1024,
                    speed_mhz: 5600,
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn healthy_machine_scores_100() {
        let h = evaluate(&base(), &VecDeque::new());
        assert_eq!(h.score, 100);
        assert!(h.deductions.is_empty());
    }

    #[test]
    fn single_channel_costs_eight() {
        let mut s = base();
        s.ram_modules.truncate(1);
        let h = evaluate(&s, &VecDeque::new());
        assert_eq!(h.score, 92);
    }

    #[test]
    fn deductions_stack_and_clamp() {
        let mut s = base();
        s.ram_modules.truncate(1);
        s.mem_used = s.mem_total; // 100% RAM
        s.disks[0].available = 0;
        s.uptime_secs = 30 * 24 * 3600;
        s.top_processes = vec![ProcessInfo {
            name: "chrome.exe".into(),
            memory: 4 * 1024 * 1024 * 1024,
            cpu: 0.0,
        }];
        let cpu: VecDeque<f32> = vec![95.0; 20].into();
        let h = evaluate(&s, &cpu);
        // 8 + 15 + 10 + 5 + 5 + 10 = 53
        assert_eq!(h.score, 47);
        assert_eq!(h.deductions.len(), 6);
    }
}
