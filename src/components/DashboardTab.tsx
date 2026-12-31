import { memo, useMemo } from 'react';
import type { AppConfig, ScenarioProfileId, Snapshot, TabId } from '../types';
import { fmtBytes, fmtUptime, pct } from '../utils/format';
import { evaluateHealth } from '../utils/health';
import { ArcReactorCore, AreaGlowChart, SnowflakeIcon } from './YukinoIcons';

interface DashboardTabProps {
  snapshot: Snapshot | null;
  cpuHistory: number[];
  ramHistory: number[];
  config: AppConfig;
  updateConfig: (patch: Partial<AppConfig>) => void;
  boostActive: boolean;
  activeProfile: ScenarioProfileId;
  onSelectProfile: (id: ScenarioProfileId) => void;
  scoreExpanded: boolean;
  onToggleScoreExpanded: () => void;
  onSelectTab: (tab: TabId) => void;
}

export const DashboardTab = memo(function DashboardTab({
  snapshot,
  cpuHistory,
  ramHistory,
  config,
  updateConfig,
  boostActive,
  activeProfile,
  onSelectProfile,
  scoreExpanded,
  onToggleScoreExpanded,
  onSelectTab,
}: DashboardTabProps) {
  const health = useMemo(
    () => (snapshot ? evaluateHealth(snapshot, cpuHistory) : null),
    [snapshot, cpuHistory]
  );

  if (!snapshot || !health) {
    return (
      <div className="stack-v">
        <div className="tab-header">
          <h1 className="tab-title">Dashboard</h1>
          <SnowflakeIcon size={18} />
        </div>
        <div className="dim-text">Membaca kondisi perangkat…</div>
      </div>
    );
  }

  const ramPct = pct(snapshot.memUsed, snapshot.memTotal);

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">Dashboard</h1>
          <SnowflakeIcon size={18} />
        </div>
        <p className="subtitle">
          {snapshot.platform} • menyala {fmtUptime(snapshot.uptimeSecs)}
        </p>
      </div>

      {/* Skor Kesehatan */}
      <section className="glass-card stack-v" style={{ alignItems: 'center' }}>
        <ArcReactorCore score={health.score} onClick={onToggleScoreExpanded} />
        <div className="section-label">SKOR KESEHATAN</div>
        <button
          type="button"
          className={`ft-btn${boostActive ? ' active' : ''}`}
          style={{ minWidth: 150, height: 36, borderRadius: 18, fontWeight: 600 }}
          onClick={() => onSelectTab(3)}
        >
          {boostActive ? 'BOOST AKTIF' : 'BOOST'}
        </button>
        <div className="dim-text small-text">
          RAM {ramPct.toFixed(0)}% · {health.deductions.length} rekomendasi menunggu
        </div>

        {scoreExpanded && (
          <div className="stack-v" style={{ width: '100%', marginTop: 8 }}>
            {health.deductions.length === 0 ? (
              <div className="accent-text">Tidak ada pengurang. Sistem optimal.</div>
            ) : (
              health.deductions.map((d, idx) => (
                <div key={idx} className="row-wrap">
                  <strong className="warn-text">-{d.points}</strong>
                  <span>{d.reason}</span>
                  {d.tab !== undefined && d.action && (
                    <button
                      type="button"
                      className="ft-btn"
                      style={{ padding: '3px 10px', fontSize: 12.5 }}
                      onClick={() => onSelectTab(d.tab!)}
                    >
                      {d.action}
                    </button>
                  )}
                </div>
              ))
            )}
          </div>
        )}
      </section>

      {/* Profil Skenario */}
      <section className="glass-card stack-v">
        <div className="row-between">
          <span className="section-label">PROFIL SKENARIO</span>
          <label className="ft-checkbox-label">
            <input
              type="checkbox"
              checked={config.profilesAuto}
              onChange={(e) => updateConfig({ profilesAuto: e.target.checked })}
            />
            <span>Profil Otomatis</span>
          </label>
        </div>

        <div className="row-wrap">
          {(
            [
              { id: 1 as const, label: 'Mode Valorant' },
              { id: 2 as const, label: 'Mode Kuliah' },
              { id: 3 as const, label: 'Mode Santai' },
            ]
          ).map((item) => {
            const isActive = activeProfile === item.id;
            return (
              <button
                key={item.id}
                type="button"
                className={`ft-btn${isActive ? ' active' : ''}`}
                style={{ minWidth: 140, height: 36, borderRadius: 18 }}
                onClick={() => onSelectProfile(item.id)}
              >
                {item.label}
              </button>
            );
          })}
        </div>

        <div className="dim-text small-text">
          {activeProfile === 1
            ? 'Aktif: Mode Valorant. Power plan performa diterapkan.'
            : activeProfile === 2
            ? 'Aktif: Mode Kuliah. Power plan performa diterapkan.'
            : 'Aktif: Mode Santai. Valorant, Revit, atau SketchUp terbuka akan menyalakan profilnya bila Profil Otomatis menyala.'}
        </div>
      </section>

      {/* 2x2 Hardware Cards */}
      <div className="grid-2">
        <section className="glass-card stack-v">
          <div className="row-between">
            <strong className="dim-text">CPU</strong>
            <strong className="accent-text" style={{ fontSize: 28 }}>
              {snapshot.cpuUsage.toFixed(0)}%
            </strong>
          </div>
          <div>{snapshot.cpuBrand}</div>
          <div className="dim-text small-text">
            {snapshot.cpuCores} core / {snapshot.cpuThreads} thread
          </div>
          <AreaGlowChart history={cpuHistory} height={56} />
        </section>

        <section className="glass-card stack-v">
          <div className="row-between">
            <strong className="dim-text">RAM</strong>
            <strong className="accent-text" style={{ fontSize: 28 }}>
              {ramPct.toFixed(0)}%
            </strong>
          </div>
          <div>
            {fmtBytes(snapshot.memUsed)} dari {fmtBytes(snapshot.memTotal)}
          </div>
          <div className="dim-text small-text">Tersedia {fmtBytes(snapshot.memAvailable)}</div>
          <AreaGlowChart history={ramHistory} height={56} />
        </section>

        <section className="glass-card stack-v">
          <strong className="dim-text">Disk</strong>
          {snapshot.disks.length === 0 ? (
            <div className="dim-text">Data disk tidak tersedia.</div>
          ) : (
            snapshot.disks
              .filter((d) => !d.removable)
              .slice(0, 3)
              .map((d) => {
                const freePct = pct(d.available, d.total);
                const usedPct = 100 - freePct;
                return (
                  <div key={d.mount} className="stack-v" style={{ gap: 4 }}>
                    <div className="row-between">
                      <strong>{d.mount}</strong>
                      <span className={`small-text ${freePct < 10 ? 'warn-text' : 'dim-text'}`}>
                        bebas {fmtBytes(d.available)} dari {fmtBytes(d.total)}
                      </span>
                    </div>
                    <div className="progress-track">
                      <div className="progress-fill" style={{ width: `${usedPct}%` }} />
                    </div>
                  </div>
                );
              })
          )}
        </section>

        <section className="glass-card stack-v">
          <strong className="dim-text">GPU</strong>
          {snapshot.gpu ? (
            <>
              <strong style={{ fontSize: 17 }}>{snapshot.gpu.name}</strong>
              {snapshot.gpu.vramBytes > 0 && (
                <div className="dim-text">VRAM {fmtBytes(snapshot.gpu.vramBytes)}</div>
              )}
              <div className="dim-text small-text">
                Pemakaian GPU belum ditampilkan di mode web.
              </div>
            </>
          ) : (
            <div className="dim-text">Data GPU tidak tersedia.</div>
          )}
        </section>
      </div>

      {/* Aplikasi Terberat */}
      <section className="glass-card stack-v">
        <div>
          <button
            type="button"
            className="ft-btn-ghost"
            style={{ fontWeight: 600, color: '#F5F9FF', paddingLeft: 0 }}
            onClick={() => updateConfig({ processesExpanded: !config.processesExpanded })}
          >
            {config.processesExpanded ? '–  Aplikasi terberat' : '+  Aplikasi terberat'}
          </button>
        </div>
        {config.processesExpanded && (
          <div className="stack-v" style={{ gap: 6 }}>
            {snapshot.topProcesses.map((p) => (
              <div key={p.name} className="row-between">
                <span>{p.name}</span>
                <div className="row-wrap">
                  <span className="dim-text small-text">CPU {p.cpu.toFixed(0)}%</span>
                  <strong className="accent-text">{fmtBytes(p.memory)}</strong>
                </div>
              </div>
            ))}
            <div className="dim-text small-text">
              Menutup aplikasi berat sebelum bermain membebaskan RAM untuk game.
            </div>
          </div>
        )}
      </section>
    </div>
  );
});
