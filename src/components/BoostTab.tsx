import { memo, useMemo, useState } from 'react';
import type { AppConfig, ProcessInfo, ServiceCandidate, Snapshot } from '../types';
import { fmtBytes, pct } from '../utils/format';
import { SnowflakeIcon } from './YukinoIcons';

const KNOWN_APPS: [string, string][] = [
  ['chrome.exe', 'Google Chrome'],
  ['msedge.exe', 'Microsoft Edge'],
  ['firefox.exe', 'Firefox'],
  ['brave.exe', 'Brave'],
  ['Discord.exe', 'Discord'],
  ['Spotify.exe', 'Spotify'],
  ['Code.exe', 'VS Code'],
  ['Telegram.exe', 'Telegram'],
  ['WhatsApp.exe', 'WhatsApp'],
  ['steam.exe', 'Steam'],
  ['EpicGamesLauncher.exe', 'Epic Games'],
  ['Medal.exe', 'Medal'],
  ['obs64.exe', 'OBS Studio'],
  ['tailscale-ipn.exe', 'Tailscale'],
];

const KNOWN_APP_NEEDLES = KNOWN_APPS.map(([exe]) => exe.replace('.exe', '').toLowerCase());

const SIMULATED_SERVICES: ServiceCandidate[] = [
  {
    name: 'AdobeUpdateService',
    displayName: 'Adobe Update Service',
    state: 'Running',
    ramMb: 28.4,
    autoSafe: true,
  },
  {
    name: 'gupdate',
    displayName: 'Google Update Service (gupdate)',
    state: 'Stopped',
    ramMb: 0.0,
    autoSafe: true,
  },
  {
    name: 'TeamViewer',
    displayName: 'TeamViewer Remote Service',
    state: 'Running',
    ramMb: 42.1,
    autoSafe: true,
  },
];

interface BoostTabProps {
  snapshot: Snapshot | null;
  config: AppConfig;
  updateConfig: (patch: Partial<AppConfig>) => void;
  boostActive: boolean;
  onToggleBoost: () => void;
  onLog: (msg: string) => void;
}

export const BoostTab = memo(function BoostTab({
  snapshot,
  config,
  updateConfig,
  boostActive,
  onToggleBoost,
  onLog,
}: BoostTabProps) {
  const [actionMsg, setActionMsg] = useState('');
  const [ramStatus, setRamStatus] = useState('');
  const [ramCompression, setRamCompression] = useState('Belum diperiksa');
  const [services, setServices] = useState<ServiceCandidate[]>([]);
  const [servicesLoaded, setServicesLoaded] = useState(false);
  const [serviceChecked, setServiceChecked] = useState<Record<string, boolean>>({});
  const [serviceBackup, setServiceBackup] = useState<ServiceCandidate[] | null>(null);

  const runningByExe = useMemo(() => {
    const map = new Map<string, ProcessInfo>();
    const procs = snapshot?.allProcesses;
    if (!procs || procs.length === 0) return map;
    for (let j = 0; j < procs.length; j += 1) {
      const p = procs[j];
      const lower = p.name.toLowerCase();
      for (let i = 0; i < KNOWN_APPS.length; i += 1) {
        const exe = KNOWN_APPS[i][0];
        if (!map.has(exe) && lower.includes(KNOWN_APP_NEEDLES[i])) {
          map.set(exe, p);
        }
      }
      if (map.size === KNOWN_APPS.length) break;
    }
    return map;
  }, [snapshot?.allProcesses]);

  const boostCloseSet = useMemo(
    () => new Set(config.boostCloseApps.map((a) => a.toLowerCase())),
    [config.boostCloseApps]
  );

  const kuliahCloseSet = useMemo(
    () => new Set(config.kuliahCloseApps.map((a) => a.toLowerCase())),
    [config.kuliahCloseApps]
  );

  const toggleAppInList = (field: 'boostCloseApps' | 'kuliahCloseApps', exe: string) => {
    const current = config[field];
    const target = exe.toLowerCase();
    const exists = current.some((a) => a.toLowerCase() === target);
    const next = exists
      ? current.filter((a) => a.toLowerCase() !== target)
      : [...current, exe];
    updateConfig({ [field]: next });
  };

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">Valorant Boost</h1>
          <SnowflakeIcon size={18} />
        </div>
        <p className="subtitle">
          Persiapan otomatis saat Valorant dibuka, dikembalikan saat ditutup. FerraTune tidak
          menyentuh proses game dan bukan cheat.
        </p>
      </div>

      <div className="row-wrap">
        <strong className="accent-text">
          Status: {boostActive ? 'Boost aktif' : 'Standby'}
        </strong>
        <button
          type="button"
          className={`ft-btn${boostActive ? ' active' : ''}`}
          onClick={onToggleBoost}
        >
          {boostActive ? 'Matikan Boost Manual' : 'Aktifkan Boost Manual'}
        </button>
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            const msg = 'Standby RAM: pembersihan list standby memerlukan hak administrator Windows.';
            setActionMsg(msg);
            onLog(`Boost: ${msg}`);
          }}
        >
          Bersihkan Standby RAM Sekarang
        </button>
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            const msg = 'Cache Cleaner: cache web & shader diperiksa (simulasi mode web).';
            setActionMsg(msg);
            onLog(`Boost: ${msg}`);
          }}
        >
          Bersihkan Cache Valorant & Shader
        </button>
      </div>
      {actionMsg && <div className="accent-text small-text">{actionMsg}</div>}

      <section className="glass-card stack-v">
        <strong>Otomatis</strong>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={config.autoBoost}
            onChange={(e) => updateConfig({ autoBoost: e.target.checked })}
          />
          <span>Boost otomatis saat Valorant dibuka</span>
        </label>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={config.boostNotify}
            onChange={(e) => updateConfig({ boostNotify: e.target.checked })}
          />
          <span>Notifikasi untuk setiap aksi</span>
        </label>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={config.boostAutoStandby}
            onChange={(e) => updateConfig({ boostAutoStandby: e.target.checked })}
          />
          <span>Bersihkan standby RAM otomatis di atas 75% (jeda 180 detik)</span>
        </label>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={config.boostCleanWebcache}
            onChange={(e) => updateConfig({ boostCleanWebcache: e.target.checked })}
          />
          <span>Bersihkan cache web Valorant</span>
        </label>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={config.boostCleanShader}
            onChange={(e) => updateConfig({ boostCleanShader: e.target.checked })}
          />
          <span>Bersihkan cache shader GPU</span>
        </label>
        <div className="dim-text small-text">
          Power plan performa dan timer 1 ms diterapkan selama bermain, lalu dikembalikan. Prioritas
          proses game tidak diubah.
        </div>
      </section>

      <section className="glass-card stack-v">
        <div className="row-between">
          <strong>Tutup aplikasi latar saat bermain</strong>
          <span className="dim-text small-text">
            {config.boostCloseApps.length} dipilih
          </span>
        </div>
        <div className="dim-text small-text">
          Terdeteksi otomatis dari program yang sedang berjalan.
        </div>
        {KNOWN_APPS.map(([exe, display]) => {
          const running = runningByExe.get(exe);
          const isChecked = boostCloseSet.has(exe.toLowerCase());
          return (
            <label key={exe} className="ft-checkbox-label">
              <input
                type="checkbox"
                checked={isChecked}
                onChange={() => toggleAppInList('boostCloseApps', exe)}
              />
              <span>
                {display} — {running ? `berjalan, ${fmtBytes(running.memory)}` : 'tidak berjalan'}
              </span>
            </label>
          );
        })}
      </section>

      <section className="glass-card stack-v">
        <div className="row-between">
          <strong>Mode Kuliah — aplikasi yang ditutup sopan</strong>
          <span className="dim-text small-text">
            {config.kuliahCloseApps.length} dipilih
          </span>
        </div>
        <div className="dim-text small-text">
          Menyala otomatis saat Revit atau SketchUp terbuka. Kosong berarti tidak ada yang ditutup.
        </div>
        {KNOWN_APPS.map(([exe, display]) => {
          const isChecked = kuliahCloseSet.has(exe.toLowerCase());
          return (
            <label key={exe} className="ft-checkbox-label">
              <input
                type="checkbox"
                checked={isChecked}
                onChange={() => toggleAppInList('kuliahCloseApps', exe)}
              />
              <span>{display}</span>
            </label>
          );
        })}
      </section>

      <section className="glass-card stack-v">
        <strong>RAM & Service Optimizer</strong>
        {snapshot && (
          <div className="accent-text">
            RAM Saat Ini: {fmtBytes(snapshot.memUsed)} / {fmtBytes(snapshot.memTotal)} (
            {pct(snapshot.memUsed, snapshot.memTotal).toFixed(1)}%) | Tersedia:{' '}
            {fmtBytes(snapshot.memAvailable)}
          </div>
        )}
        <div className="dim-text">
          Kandidat service pihak ketiga (Automatic) di luar whitelist:
        </div>
        {servicesLoaded && services.length === 0 && (
          <div className="accent-text">
            [OK] Bersih! Tidak ada service pihak ketiga Automatic di luar whitelist.
          </div>
        )}
        <div className="row-wrap">
          <button
            type="button"
            className="ft-btn"
            onClick={() => {
              const msg =
                'Pembersihan RAM penuh memerlukan hak administrator Windows (simulasi mode web).';
              setRamStatus(msg);
              onLog(`RAM penuh: ${msg}`);
            }}
          >
            Bersihkan RAM Penuh
          </button>
          <button
            type="button"
            className="ft-btn"
            onClick={() => {
              setServices(SIMULATED_SERVICES);
              setServicesLoaded(true);
              setServiceChecked(
                Object.fromEntries(SIMULATED_SERVICES.map((s) => [s.name, s.autoSafe]))
              );
              setRamStatus(`${SIMULATED_SERVICES.length} kandidat service pihak ketiga Automatic (simulasi).`);
            }}
          >
            Muat daftar service
          </button>
          <button
            type="button"
            className="ft-btn"
            onClick={() => {
              if (!serviceBackup) {
                setRamStatus('Belum ada backup service untuk dipulihkan.');
                return;
              }
              setServices(serviceBackup);
              setServiceBackup(null);
              setRamStatus('Service dipulihkan ke Automatic dari backup.');
              onLog('RAM Optimizer: service dipulihkan dari backup.');
            }}
          >
            Pulihkan service dari backup
          </button>
        </div>

        <div className="row-wrap">
          <span className="dim-text">Memory Compression: {ramCompression}</span>
          <button
            type="button"
            className="ft-btn"
            onClick={() => setRamCompression('Hanya di Windows (simulasi: Aktif)')}
          >
            Periksa
          </button>
        </div>

        {ramStatus && <div className="accent-text small-text">{ramStatus}</div>}

        {services.length > 0 && (
          <div className="stack-v" style={{ gap: 6 }}>
            {services.map((svc) => (
              <label key={svc.name} className="ft-checkbox-label">
                <input
                  type="checkbox"
                  checked={!!serviceChecked[svc.name]}
                  onChange={(e) =>
                    setServiceChecked((prev) => ({ ...prev, [svc.name]: e.target.checked }))
                  }
                />
                <span>
                  {svc.autoSafe ? '[Rekomendasi]' : '[Opsional]'} {svc.displayName} | {svc.state} |{' '}
                  {svc.ramMb.toFixed(1)} MB
                </span>
              </label>
            ))}
            <div>
              <button
                type="button"
                className="ft-btn active"
                onClick={() => {
                  const chosen = services.filter((s) => serviceChecked[s.name]);
                  if (chosen.length === 0) {
                    setRamStatus('Tidak ada service terpilih.');
                    return;
                  }
                  if (!serviceBackup) setServiceBackup(services);
                  setServices(services.filter((s) => !serviceChecked[s.name]));
                  setRamStatus(
                    `${chosen.length} service diubah ke Manual & dihentikan (simulasi web).`
                  );
                  onLog(`RAM Optimizer: ${chosen.length} service diubah ke Manual.`);
                }}
              >
                Ubah terpilih ke Manual & hentikan
              </button>
            </div>
          </div>
        )}
      </section>

      <section className="glass-card stack-v">
        <strong>Rekomendasi</strong>
        {[
          'RAM dual-channel adalah peningkatan terbesar untuk laptop ini; satu slot masih kosong.',
          'Pakai kabel LAN atau Wi-Fi 5 GHz/ax untuk ping yang stabil; adaptermu mendukung Wi-Fi 6.',
          'Di Pengaturan Windows > Sistem > Tampilan > Grafis, set Valorant ke Performa tinggi.',
          'Aktifkan Game Mode Windows, matikan perekaman latar yang tidak dipakai.',
          'Batasi FPS sedikit di bawah refresh rate layar agar frame time stabil.',
        ].map((line, i) => (
          <div key={i} className="dim-text">
            • {line}
          </div>
        ))}
      </section>
    </div>
  );
});
