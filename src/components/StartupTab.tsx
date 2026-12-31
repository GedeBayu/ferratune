import { memo, useMemo, useState } from 'react';
import type { StartupCategory, StartupEntry } from '../types';
import { SnowflakeIcon } from './YukinoIcons';

const INITIAL_STARTUP_ENTRIES: StartupEntry[] = [
  {
    key: 'RunUser:Discord',
    name: 'Discord',
    command: 'C:\\Users\\Owner\\AppData\\Local\\Discord\\Update.exe --processStart Discord.exe',
    sourceLabel: 'Registry pengguna',
    admin: false,
    enabled: true,
    category: 'Choice',
  },
  {
    key: 'RunUser:Steam',
    name: 'Steam',
    command: '"C:\\Program Files (x86)\\Steam\\steam.exe" -silent',
    sourceLabel: 'Registry pengguna',
    admin: false,
    enabled: true,
    category: 'Choice',
  },
  {
    key: 'RunUser:MicrosoftEdgeUpdate',
    name: 'MicrosoftEdgeAutoLaunch',
    command: '"C:\\Program Files (x86)\\Microsoft\\Edge\\Application\\msedge.exe" --no-startup-window',
    sourceLabel: 'Registry pengguna',
    admin: false,
    enabled: true,
    category: 'DisableOk',
  },
  {
    key: 'RunMachine:IDMan',
    name: 'IDMan',
    command: '"C:\\Program Files (x86)\\Internet Download Manager\\IDMan.exe" /onboot',
    sourceLabel: 'Registry sistem',
    admin: true,
    enabled: true,
    category: 'DisableOk',
  },
  {
    key: 'RunMachine:RtkAudUService',
    name: 'RtkAudUService',
    command: '"C:\\Windows\\System32\\DriverStore\\FileRepository\\RtkAudUService64.exe"',
    sourceLabel: 'Registry sistem',
    admin: true,
    enabled: true,
    category: 'Keep',
  },
  {
    key: 'RunMachine:Vanguard',
    name: 'Riot Vanguard Tray',
    command: '"C:\\Program Files\\Riot Vanguard\\vgtray.exe"',
    sourceLabel: 'Registry sistem',
    admin: true,
    enabled: true,
    category: 'Keep',
  },
  {
    key: 'RunMachine:SecurityHealth',
    name: 'SecurityHealth',
    command: '%windir%\\system32\\SecurityHealthSystray.exe',
    sourceLabel: 'Registry sistem',
    admin: true,
    enabled: true,
    category: 'Keep',
  },
];

const CATEGORY_META: { id: StartupCategory; title: string }[] = [
  { id: 'DisableOk', title: 'Boleh dimatikan' },
  { id: 'Choice', title: 'Pilihanmu' },
  { id: 'Keep', title: 'Sebaiknya tetap aktif' },
];

export const StartupTab = memo(function StartupTab({ onLog }: { onLog: (msg: string) => void }) {
  const [entries, setEntries] = useState<StartupEntry[]>(() => {
    try {
      const saved = localStorage.getItem('ferratune_startup_entries');
      if (saved) return JSON.parse(saved) as StartupEntry[];
    } catch {
      // ignore
    }
    return INITIAL_STARTUP_ENTRIES;
  });
  const [selected, setSelected] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(
      INITIAL_STARTUP_ENTRIES.filter((e) => e.category === 'DisableOk' && e.enabled).map((e) => [
        e.key,
        true,
      ])
    )
  );
  const [search, setSearch] = useState('');
  const [status, setStatus] = useState<string>('');

  const persist = (next: StartupEntry[]) => {
    setEntries(next);
    try {
      localStorage.setItem('ferratune_startup_entries', JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const filteredEntries = useMemo(() => {
    const q = search.trim().toLowerCase();
    if (!q) return entries;
    return entries.filter(
      (e) => e.name.toLowerCase().includes(q) || e.command.toLowerCase().includes(q)
    );
  }, [entries, search]);

  const disableSelectedKeys = useMemo(
    () =>
      entries
        .filter((e) => e.enabled && e.category === 'DisableOk' && selected[e.key])
        .map((e) => e.key),
    [entries, selected]
  );

  const toggleOne = (entry: StartupEntry) => {
    const nextEnabled = !entry.enabled;
    const next = entries.map((e) => (e.key === entry.key ? { ...e, enabled: nextEnabled } : e));
    persist(next);
    setStatus('Berhasil (simulasi web). Perubahan disimpan di penyimpanan lokal.');
    onLog(`Startup ${entry.name}: ${nextEnabled ? 'enabled' : 'disabled'}`);
  };

  const disableBatch = () => {
    const keySet = new Set(disableSelectedKeys);
    const next = entries.map((e) => (keySet.has(e.key) ? { ...e, enabled: false } : e));
    persist(next);
    setStatus(`Berhasil mematikan ${keySet.size} entri startup (simulasi web).`);
    onLog(`Startup batch disable: ${keySet.size} entri dimatikan.`);
  };

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">Startup Manager</h1>
          <SnowflakeIcon size={18} />
        </div>
        <p className="subtitle">
          Program yang jalan otomatis saat Windows menyala, terdeteksi dan terkategori otomatis.
          Mematikan di sini sama seperti di Task Manager dan selalu bisa dinyalakan lagi.
        </p>
      </div>

      <div className="row-wrap">
        <input
          type="text"
          className="ft-input"
          value={search}
          onChange={(e) => setSearch(e.target.value)}
          placeholder="Cari entri startup…"
        />
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            persist(INITIAL_STARTUP_ENTRIES);
            setStatus('Daftar startup dipulihkan ke kondisi awal.');
          }}
        >
          Pulihkan Default
        </button>
        <button
          type="button"
          className="ft-btn active"
          disabled={disableSelectedKeys.length === 0}
          onClick={disableBatch}
        >
          Matikan semua yang boleh dimatikan ({disableSelectedKeys.length} terpilih)
        </button>
        {status && <span className="accent-text">{status}</span>}
      </div>

      <div className="dim-text small-text">
        Catatan jujur: mode web ini menyimulasikan daftar StartupApproved Windows. Untuk mengubah
        registry StartupApproved asli, jalankan aplikasi desktop FerraTune di Windows.
      </div>

      {CATEGORY_META.map((cat) => {
        const group = filteredEntries.filter((e) => e.category === cat.id);
        if (group.length === 0) return null;
        return (
          <div key={cat.id} className="stack-v" style={{ gap: 6 }}>
            <strong className="accent-text">
              {cat.title} ({group.length})
            </strong>
            {group.map((entry) => (
              <section key={entry.key} className="glass-card row-between">
                <div className="row-wrap" style={{ alignItems: 'flex-start' }}>
                  {cat.id === 'DisableOk' && entry.enabled && (
                    <input
                      type="checkbox"
                      style={{ marginTop: 4, accentColor: '#7FD4FF' }}
                      checked={!!selected[entry.key]}
                      onChange={(e) =>
                        setSelected((prev) => ({ ...prev, [entry.key]: e.target.checked }))
                      }
                    />
                  )}
                  <div>
                    <div className="row-wrap" style={{ gap: 8 }}>
                      <strong>{entry.name}</strong>
                      <span className="dim-text small-text">{entry.sourceLabel}</span>
                      {entry.admin && (
                        <span className="accent-text small-text">administrator</span>
                      )}
                    </div>
                    <div className="dim-text small-text" style={{ wordBreak: 'break-all' }}>
                      {entry.command}
                    </div>
                  </div>
                </div>
                <div className="row-wrap" style={{ flexShrink: 0 }}>
                  <strong className={entry.enabled ? 'accent-text' : 'dim-text'}>
                    {entry.enabled ? 'Aktif' : 'Nonaktif'}
                  </strong>
                  <button type="button" className="ft-btn" onClick={() => toggleOne(entry)}>
                    {entry.enabled ? 'Matikan' : 'Nyalakan'}
                  </button>
                </div>
              </section>
            ))}
          </div>
        );
      })}
    </div>
  );
});
