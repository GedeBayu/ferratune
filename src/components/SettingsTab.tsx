import { memo, useState } from 'react';
import type { AppConfig, ReleaseInfo } from '../types';
import { SnowflakeIcon } from './YukinoIcons';

interface SettingsTabProps {
  config: AppConfig;
  updateConfig: (patch: Partial<AppConfig>) => void;
  onRestoreConfig: (cfg: AppConfig) => void;
  checkingUpdate: boolean;
  updateStatus: string | null;
  updateRelease: ReleaseInfo | null;
  onCheckUpdate: () => void;
  logText: string;
  onRefreshLog: () => void;
  onClearLog: () => void;
  onLog: (msg: string) => void;
}

export const SettingsTab = memo(function SettingsTab({
  config,
  updateConfig,
  onRestoreConfig,
  checkingUpdate,
  updateStatus,
  updateRelease,
  onCheckUpdate,
  logText,
  onRefreshLog,
  onClearLog,
  onLog,
}: SettingsTabProps) {
  const [checkpointStatus, setCheckpointStatus] = useState('');
  const [notesExpanded, setNotesExpanded] = useState(false);
  const [logExpanded, setLogExpanded] = useState(false);
  const [copiedLog, setCopiedLog] = useState(false);

  const makeCheckpoint = () => {
    try {
      const stamp = Math.floor(Date.now() / 1000);
      localStorage.setItem('ferratune_checkpoint', JSON.stringify({ stamp, config }));
      const msg = `Checkpoint tersimpan (${new Date(stamp * 1000).toLocaleTimeString('id-ID')}). Restore point hanya di Windows.`;
      setCheckpointStatus(msg);
      onLog(`Checkpoint dibuat: ${stamp}`);
    } catch {
      setCheckpointStatus('Gagal menulis checkpoint.');
    }
  };

  const restoreCheckpoint = () => {
    try {
      const raw = localStorage.getItem('ferratune_checkpoint');
      if (!raw) {
        setCheckpointStatus('Belum ada checkpoint.');
        return;
      }
      const parsed = JSON.parse(raw) as { config: AppConfig };
      onRestoreConfig(parsed.config);
      setCheckpointStatus('Checkpoint dipulihkan. Pengaturan kembali seperti saat checkpoint dibuat.');
      onLog('Checkpoint dipulihkan.');
    } catch {
      setCheckpointStatus('Checkpoint rusak.');
    }
  };

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">Pengaturan</h1>
          <SnowflakeIcon size={18} />
        </div>
      </div>

      {/* Checkpoint */}
      <section className="glass-card stack-v">
        <strong>Checkpoint</strong>
        <div className="dim-text small-text">
          Simpan konfigurasi FerraTune dan pulihkan kapan pun. Restore point Windows dibuat bila
          berjalan di Windows.
        </div>
        <div className="row-wrap">
          <button type="button" className="ft-btn" onClick={makeCheckpoint}>
            Buat Checkpoint
          </button>
          <button type="button" className="ft-btn" onClick={restoreCheckpoint}>
            Pulihkan Checkpoint Terakhir
          </button>
        </div>
        {checkpointStatus && <div className="accent-text small-text">{checkpointStatus}</div>}
      </section>

      {/* Pembaruan (Per DESIGN.md: never display version numbers in UI) */}
      <section className="glass-card stack-v">
        <strong>Pembaruan</strong>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={config.autoUpdateCheck}
            onChange={(e) => updateConfig({ autoUpdateCheck: e.target.checked })}
          />
          <span>Periksa pembaruan otomatis saat aplikasi dibuka</span>
        </label>
        <div className="row-wrap">
          <button
            type="button"
            className="ft-btn"
            disabled={checkingUpdate}
            onClick={onCheckUpdate}
          >
            {checkingUpdate ? 'Memeriksa…' : 'Periksa pembaruan'}
          </button>
          {updateStatus && <span className="accent-text">{updateStatus}</span>}
        </div>
        {updateRelease && (
          <div className="stack-v" style={{ gap: 6 }}>
            {updateRelease.body && (
              <div>
                <button
                  type="button"
                  className="ft-btn-ghost small-text"
                  onClick={() => setNotesExpanded((v) => !v)}
                >
                  {notesExpanded ? '–  Sembunyikan catatan rilis' : '+  Catatan rilis'}
                </button>
                {notesExpanded && (
                  <pre className="log-box" style={{ marginTop: 4 }}>
                    {updateRelease.body}
                  </pre>
                )}
              </div>
            )}
            {updateRelease.html_url && (
              <div>
                <a
                  href={updateRelease.html_url}
                  target="_blank"
                  rel="noreferrer"
                  className="ft-btn"
                  style={{ textDecoration: 'none' }}
                >
                  Buka Halaman Rilis
                </a>
              </div>
            )}
            <div className="dim-text small-text">
              Pemasangan otomatis installer Windows diverifikasi SHA-256 pada aplikasi desktop.
            </div>
          </div>
        )}
      </section>

      {/* Tentang */}
      <section className="glass-card stack-v" style={{ gap: 6 }}>
        <strong>TENTANG</strong>
        <a
          className="about-row"
          href="https://github.com/GedeBayu"
          target="_blank"
          rel="noreferrer"
        >
          <span>GitHub</span>
          <span className="dim-text small-text">GedeBayu</span>
          <span className="accent-text">›</span>
        </a>
        <a className="about-row" href="mailto:buatanaksekolah@gmail.com">
          <span>Email</span>
          <span className="dim-text small-text">buatanaksekolah@gmail.com</span>
          <span className="accent-text">›</span>
        </a>
      </section>

      {/* Log aplikasi */}
      <section className="glass-card stack-v">
        <strong>Log aplikasi</strong>
        <div className="dim-text small-text">
          Catatan aktivitas dan error untuk diperiksa bila ada masalah.
        </div>
        <div className="row-wrap">
          <button
            type="button"
            className="ft-btn"
            onClick={() => {
              const next = !logExpanded;
              setLogExpanded(next);
              if (next) onRefreshLog();
            }}
          >
            {logExpanded ? '–  Sembunyikan log' : '+  Lihat log'}
          </button>
          <button
            type="button"
            className="ft-btn"
            onClick={() => {
              navigator.clipboard?.writeText(logText);
              setCopiedLog(true);
              window.setTimeout(() => setCopiedLog(false), 1800);
            }}
          >
            {copiedLog ? 'Tersalin!' : 'Salin log'}
          </button>
          <button type="button" className="ft-btn" onClick={onClearLog}>
            Bersihkan log
          </button>
        </div>
        {logExpanded && <pre className="log-box">{logText || '(log kosong)'}</pre>}
      </section>

      {/* Tray option */}
      <section className="glass-card stack-v" style={{ gap: 4 }}>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={config.minimizeToTray}
            onChange={(e) => updateConfig({ minimizeToTray: e.target.checked })}
          />
          <span>Tombol tutup menyembunyikan ke system tray</span>
        </label>
        <div className="dim-text small-text">
          Keluar sepenuhnya lewat menu ikon tray (khusus aplikasi desktop Windows).
        </div>
      </section>
    </div>
  );
});
