import type { Snapshot, TabId } from '../types';
import { fmtBytes, pct } from './format';

export interface Deduction {
  points: number;
  reason: string;
  tab?: TabId;
  action?: string;
}

export interface HealthResult {
  score: number;
  deductions: Deduction[];
}

export function evaluateHealth(snap: Snapshot, cpuHistory: number[]): HealthResult {
  const deductions: Deduction[] = [];

  const ramPct = pct(snap.memUsed, snap.memTotal);
  if (ramPct > 70) {
    const points = Math.min(15, Math.max(1, Math.ceil((ramPct - 70) / 2)));
    deductions.push({
      points,
      reason: `RAM terpakai ${ramPct.toFixed(0)}% (${fmtBytes(snap.memUsed)} dari ${fmtBytes(snap.memTotal)}).`,
      tab: 3,
      action: 'Buka Valorant Boost',
    });
  }

  if (snap.ramModules.length === 1) {
    const m = snap.ramModules[0];
    deductions.push({
      points: 8,
      reason: `RAM single-channel: 1 keping ${fmtBytes(m.capacityBytes)}${m.speedMhz > 0 ? ` ${m.speedMhz} MHz` : ''}. Keping kedua sejenis untuk dual-channel adalah peningkatan terbesar.`,
    });
  }

  const sysDisk = snap.disks.find((d) => !d.removable && d.total > 0);
  if (sysDisk) {
    const freePct = pct(sysDisk.available, sysDisk.total);
    if (freePct < 15) {
      const points = Math.min(10, Math.max(1, Math.ceil(15 - freePct)));
      deductions.push({
        points,
        reason: `Ruang bebas ${sysDisk.mount} tinggal ${fmtBytes(sysDisk.available)} dari ${fmtBytes(sysDisk.total)} (${freePct.toFixed(0)}%).`,
        tab: 1,
        action: 'Buka Cleaner',
      });
    }
  }

  if (cpuHistory.length >= 10) {
    const avg = cpuHistory.reduce((a, b) => a + b, 0) / cpuHistory.length;
    if (avg > 80) {
      deductions.push({
        points: 10,
        reason: `CPU rata-rata ${avg.toFixed(0)}% belakangan ini (beban berat terus-menerus).`,
        tab: 2,
        action: 'Buka Startup',
      });
    }
  }

  if (snap.uptimeSecs > 7 * 24 * 3600) {
    deductions.push({
      points: 5,
      reason: `Menyala ${Math.floor(snap.uptimeSecs / (24 * 3600))} hari tanpa restart.`,
    });
  }

  const top = snap.topProcesses[0];
  if (top && top.memory > 3 * 1024 * 1024 * 1024) {
    deductions.push({
      points: 5,
      reason: `Aplikasi terberat ${top.name} memakai ${fmtBytes(top.memory)}.`,
      tab: 3,
      action: 'Buka Valorant Boost',
    });
  }

  const totalDeduction = deductions.reduce((sum, d) => sum + d.points, 0);
  return {
    score: Math.max(0, Math.min(100, 100 - totalDeduction)),
    deductions,
  };
}
