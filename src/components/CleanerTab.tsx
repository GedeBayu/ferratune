import { memo, useMemo, useRef, useState } from 'react';
import type {
  CleanerCategoryDef,
  CleanReport,
  DiskAnalysis,
  InstalledApp,
  Remnant,
  ScanResult,
  Snapshot,
} from '../types';
import { fmtBytes } from '../utils/format';
import { SnowflakeIcon } from './YukinoIcons';

const CATEGORIES: CleanerCategoryDef[] = [
  {
    id: 'user_temp',
    name: 'Berkas sementara pengguna',
    description: 'Berkas sementara aplikasi yang berumur lebih dari 24 jam.',
    admin: false,
    defaultChecked: true,
    kind: 'files',
  },
  {
    id: 'thumbnail_cache',
    name: 'Cache thumbnail',
    description: 'Pratinjau gambar/folder (khusus desktop Windows).',
    admin: false,
    defaultChecked: true,
    kind: 'files',
  },
  {
    id: 'shader_cache',
    name: 'Cache shader DirectX',
    description:
      'Cache shader game/aplikasi; dibuat lagi saat bermain, mungkin ada kompilasi ulang sesaat.',
    admin: false,
    defaultChecked: false,
    kind: 'files',
  },
  {
    id: 'user_crash',
    name: 'Laporan error & crash dump pengguna',
    description: 'Laporan kegagalan aplikasi lama yang sudah tidak dibutuhkan.',
    admin: false,
    defaultChecked: true,
    kind: 'files',
  },
  {
    id: 'recycle_bin',
    name: 'Recycle Bin',
    description: 'Mengosongkan Recycle Bin bersifat permanen. Centang hanya bila yakin.',
    admin: false,
    defaultChecked: false,
    kind: 'recycle_bin',
  },
  {
    id: 'browser_cache',
    name: 'Cache browser (Chrome/Edge/Brave)',
    description: 'Hanya cache; cookie, riwayat, dan kata sandi tidak disentuh. Tutup browser dulu.',
    admin: false,
    defaultChecked: false,
    kind: 'files',
  },
  {
    id: 'app_cache',
    name: 'Cache aplikasi (Discord & VS Code)',
    description: 'Hanya cache gambar/media; login dan pengaturan tidak disentuh.',
    admin: false,
    defaultChecked: false,
    kind: 'files',
  },
  {
    id: 'windows_temp',
    name: 'Berkas sementara Windows',
    description: 'Folder Temp sistem yang berumur lebih dari 24 jam. Butuh administrator.',
    admin: true,
    defaultChecked: true,
    kind: 'files',
  },
  {
    id: 'windows_update_cache',
    name: 'Cache Windows Update',
    description: 'Unduhan update yang sudah terpasang. Butuh administrator.',
    admin: true,
    defaultChecked: true,
    kind: 'files',
  },
  {
    id: 'system_crash',
    name: 'Crash dump sistem',
    description: 'Dump memori dan laporan error sistem lama. Butuh administrator.',
    admin: true,
    defaultChecked: false,
    kind: 'files',
  },
];

const INITIAL_APPS: InstalledApp[] = [
  {
    name: 'Microsoft Edge',
    publisher: 'Microsoft Corporation',
    installLocation: 'C:\\Program Files (x86)\\Microsoft\\Edge',
    sizeKb: 485_000,
    protected: true,
  },
  {
    name: 'NVIDIA Graphics Driver',
    publisher: 'NVIDIA Corporation',
    installLocation: 'C:\\Program Files\\NVIDIA Corporation',
    sizeKb: 1_240_000,
    protected: true,
  },
  {
    name: 'Riot Vanguard',
    publisher: 'Riot Games, Inc.',
    installLocation: 'C:\\Program Files\\Riot Vanguard',
    sizeKb: 310_000,
    protected: true,
  },
  {
    name: 'Discord',
    publisher: 'Discord Inc.',
    installLocation: 'C:\\Users\\Owner\\AppData\\Local\\Discord',
    sizeKb: 392_000,
    protected: false,
  },
  {
    name: 'OBS Studio',
    publisher: 'OBS Project',
    installLocation: 'C:\\Program Files\\obs-studio',
    sizeKb: 410_000,
    protected: false,
  },
  {
    name: 'Visual Studio Code',
    publisher: 'Microsoft Corporation',
    installLocation: 'C:\\Users\\Owner\\AppData\\Local\\Programs\\Microsoft VS Code',
    sizeKb: 520_000,
    protected: true,
  },
  {
    name: 'RawAccel',
    publisher: 'a1xd',
    installLocation: 'C:\\Program Files\\RawAccel',
    sizeKb: 12_400,
    protected: false,
  },
];

interface CleanerTabProps {
  snapshot: Snapshot | null;
  onLog: (msg: string) => void;
}

export const CleanerTab = memo(function CleanerTab({ snapshot, onLog }: CleanerTabProps) {
  const [subtab, setSubtab] = useState<0 | 1 | 2>(0);

  // Cleaner state
  const [checked, setChecked] = useState<Record<string, boolean>>(() =>
    Object.fromEntries(CATEGORIES.map((c) => [c.id, c.defaultChecked]))
  );
  const [expanded, setExpanded] = useState<Record<string, boolean>>({});
  const [includeRecentTemp, setIncludeRecentTemp] = useState(false);
  const [scanning, setScanning] = useState(false);
  const [scanned, setScanned] = useState(false);
  const [scans, setScans] = useState<Record<string, ScanResult>>({});
  const [confirmClean, setConfirmClean] = useState(false);
  const [cleaning, setCleaning] = useState(false);
  const [cleanReport, setCleanReport] = useState<CleanReport | null>(null);
  const scanAbortRef = useRef<AbortController | null>(null);

  // Disk Analysis state
  const [selectedDrive, setSelectedDrive] = useState<string>('/');
  const [analyzing, setAnalyzing] = useState(false);
  const [analysis, setAnalysis] = useState<DiskAnalysis | null>(null);
  const analysisAbortRef = useRef<AbortController | null>(null);

  // Deep Uninstaller state
  const [apps, setApps] = useState<InstalledApp[]>(INITIAL_APPS);
  const [appSearch, setAppSearch] = useState('');
  const [appSort, setAppSort] = useState<0 | 1 | 2>(0);
  const [appFilter, setAppFilter] = useState<0 | 1 | 2>(0);
  const [uninstallConfirm, setUninstallConfirm] = useState<InstalledApp | null>(null);
  const [remnants, setRemnants] = useState<{ name: string; items: Remnant[] } | null>(null);
  const [remnantSelected, setRemnantSelected] = useState<Record<string, boolean>>({});
  const [uninstallStatus, setUninstallStatus] = useState<string>('');

  const selectedIds = useMemo(
    () =>
      CATEGORIES.filter((c) => checked[c.id] && (scans[c.id]?.fileCount ?? 0) > 0).map(
        (c) => c.id
      ),
    [checked, scans]
  );

  const selectedBytes = useMemo(
    () => selectedIds.reduce((sum, id) => sum + (scans[id]?.totalBytes ?? 0), 0),
    [selectedIds, scans]
  );

  const startScan = async () => {
    scanAbortRef.current?.abort();
    const controller = new AbortController();
    scanAbortRef.current = controller;

    setScanning(true);
    setScanned(false);
    setCleanReport(null);
    setConfirmClean(false);
    try {
      const resp = await fetch(`/api/cleaner/scan?includeRecent=${includeRecentTemp ? '1' : '0'}`, {
        signal: controller.signal,
      });
      const data = (await resp.json()) as { scans: Record<string, ScanResult> };
      setScans(data.scans);
      setScanned(true);
      onLog('Cleaner: pemindaian selesai.');
    } catch (err) {
      if ((err as Error).name === 'AbortError') {
        onLog('Cleaner: pemindaian dibatalkan pengguna.');
      } else {
        onLog('Cleaner: gagal memindai direktori.');
      }
    } finally {
      setScanning(false);
    }
  };

  const startClean = async () => {
    setConfirmClean(false);
    setCleaning(true);
    try {
      const files = selectedIds.flatMap((id) => scans[id]?.files ?? []);
      const resp = await fetch('/api/cleaner/clean', {
        method: 'POST',
        headers: { 'Content-Type': 'application/json' },
        body: JSON.stringify({ categories: selectedIds, files }),
      });
      const report = (await resp.json()) as CleanReport;
      setCleanReport(report);
      setScanned(false);
      setScans({});
      onLog(
        `Cleaner: terbebaskan ${fmtBytes(report.freedBytes)}, ${report.deletedFiles} dihapus, ${report.skippedFiles} dilewati.`
      );
    } catch {
      onLog('Cleaner: pembersihan gagal.');
    } finally {
      setCleaning(false);
    }
  };

  const runAnalysis = async () => {
    analysisAbortRef.current?.abort();
    const controller = new AbortController();
    analysisAbortRef.current = controller;

    setAnalyzing(true);
    setAnalysis(null);
    try {
      const resp = await fetch(`/api/disk/analyze?root=${encodeURIComponent(selectedDrive)}`, {
        signal: controller.signal,
      });
      const data = (await resp.json()) as DiskAnalysis;
      setAnalysis(data);
      onLog(`Analisis ruang disk selesai (${data.fileCount} berkas).`);
    } catch (err) {
      if ((err as Error).name === 'AbortError') {
        onLog('Analisis ruang disk dibatalkan.');
      } else {
        onLog('Gagal menganalisis ruang disk.');
      }
    } finally {
      setAnalyzing(false);
    }
  };

  const filteredApps = useMemo(() => {
    const q = appSearch.toLowerCase();
    const list = apps.filter((a) => {
      const matchText =
        !q || a.name.toLowerCase().includes(q) || a.publisher.toLowerCase().includes(q);
      const matchFilter =
        appFilter === 0 || (appFilter === 1 && !a.protected) || (appFilter === 2 && a.protected);
      return matchText && matchFilter;
    });
    if (appSort === 1) list.sort((a, b) => b.sizeKb - a.sizeKb);
    else if (appSort === 2) list.sort((a, b) => a.sizeKb - b.sizeKb);
    else list.sort((a, b) => a.name.localeCompare(b.name));
    return list;
  }, [apps, appSearch, appFilter, appSort]);

  const drives = snapshot?.disks.map((d) => d.mount) ?? ['/'];

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">Cleaner</h1>
          <SnowflakeIcon size={18} />
        </div>
        <p className="subtitle">
          Pindai dulu, lihat pratinjaunya, baru bersihkan yang kamu centang. Tidak ada penghapusan
          diam-diam.
        </p>
      </div>

      <div className="row-wrap">
        <button
          type="button"
          className={`ft-btn${subtab === 0 ? ' active' : ''}`}
          onClick={() => setSubtab(0)}
        >
          Pembersih
        </button>
        <button
          type="button"
          className={`ft-btn${subtab === 1 ? ' active' : ''}`}
          onClick={() => setSubtab(1)}
        >
          Analisis Ruang Disk
        </button>
        <button
          type="button"
          className={`ft-btn${subtab === 2 ? ' active' : ''}`}
          onClick={() => setSubtab(2)}
        >
          Deep Uninstaller
        </button>
      </div>

      {subtab === 0 && (
        <div className="stack-v">
          <div className="row-wrap">
            {scanning ? (
              <>
                <span className="accent-text">Memindai…</span>
                <button
                  type="button"
                  className="ft-btn"
                  onClick={() => scanAbortRef.current?.abort()}
                >
                  Batal
                </button>
              </>
            ) : (
              <button
                type="button"
                className="ft-btn"
                disabled={cleaning}
                onClick={startScan}
              >
                Pindai
              </button>
            )}
            {scanned && !cleaning && (
              <>
                <button
                  type="button"
                  className="ft-btn active"
                  disabled={selectedIds.length === 0}
                  onClick={() => setConfirmClean(true)}
                >
                  Bersihkan {selectedIds.length} (perkiraan {fmtBytes(selectedBytes)})
                </button>
                <button
                  type="button"
                  className="ft-btn-ghost small-text"
                  onClick={() =>
                    setChecked(Object.fromEntries(CATEGORIES.map((c) => [c.id, true])))
                  }
                >
                  Pilih Semua
                </button>
                <button
                  type="button"
                  className="ft-btn-ghost small-text"
                  onClick={() =>
                    setChecked(Object.fromEntries(CATEGORIES.map((c) => [c.id, false])))
                  }
                >
                  Kosongkan
                </button>
              </>
            )}
            {cleaning && <span className="accent-text">Membersihkan…</span>}
          </div>

          <label className="ft-checkbox-label">
            <input
              type="checkbox"
              checked={includeRecentTemp}
              onChange={(e) => setIncludeRecentTemp(e.target.checked)}
            />
            <span>Termasuk berkas sementara yang baru (kurang dari 24 jam)</span>
          </label>
          <div className="dim-text small-text">
            Berlaku pada pindaian berikutnya. Berkas yang sedang dipakai tetap dilewati. Di mode
            pratinjau web, hanya berkas sementara (/tmp) yang dipindai langsung; kategori Windows
            memerlukan aplikasi desktop Windows.
          </div>

          {cleanReport && (
            <section className="glass-card stack-v">
              <strong className="accent-text">Selesai</strong>
              <div>
                Terbebaskan {fmtBytes(cleanReport.freedBytes)} dari {cleanReport.deletedFiles}{' '}
                berkas. {cleanReport.skippedFiles} berkas dilewati (sedang dipakai/dikunci).
              </div>
              {cleanReport.notes.map((n, i) => (
                <div key={i} className="warn-text small-text">
                  {n}
                </div>
              ))}
            </section>
          )}

          {confirmClean && (
            <section className="glass-card stack-v">
              <strong>Yakin membersihkan kategori ini?</strong>
              {selectedIds.map((id) => {
                const cat = CATEGORIES.find((c) => c.id === id);
                const size = scans[id]?.totalBytes ?? 0;
                return (
                  <div key={id} className="dim-text">
                    • {cat?.name} — perkiraan {fmtBytes(size)}
                  </div>
                );
              })}
              {selectedIds.includes('recycle_bin') && (
                <div className="warn-text">
                  Recycle Bin yang dikosongkan tidak bisa dikembalikan.
                </div>
              )}
              <div className="row-wrap">
                <button type="button" className="ft-btn active" onClick={startClean}>
                  Ya, bersihkan
                </button>
                <button type="button" className="ft-btn" onClick={() => setConfirmClean(false)}>
                  Batal
                </button>
              </div>
            </section>
          )}

          {!scanned && !scanning && !cleanReport && (
            <section className="glass-card dim-text">
              Klik Pindai untuk melihat berkas sementara, cache, dan laporan error yang bisa
              dibersihkan dengan aman.
            </section>
          )}

          {(scanned || scanning) &&
            CATEGORIES.map((cat) => {
              const scan = scans[cat.id];
              const isOpen = !!expanded[cat.id];
              return (
                <section key={cat.id} className="glass-card stack-v" style={{ gap: 6 }}>
                  <div className="row-between">
                    <div className="row-wrap" style={{ alignItems: 'flex-start' }}>
                      <input
                        type="checkbox"
                        style={{ marginTop: 4, accentColor: '#7FD4FF' }}
                        checked={!!checked[cat.id]}
                        onChange={(e) =>
                          setChecked((prev) => ({ ...prev, [cat.id]: e.target.checked }))
                        }
                      />
                      <div>
                        <div className="row-wrap" style={{ gap: 8 }}>
                          <strong>{cat.name}</strong>
                          {cat.admin && (
                            <span className="accent-text small-text">administrator</span>
                          )}
                        </div>
                        <div className="dim-text small-text">{cat.description}</div>
                      </div>
                    </div>
                    <div style={{ textAlign: 'right', flexShrink: 0 }}>
                      {scan ? (
                        <>
                          <strong className="accent-text">{fmtBytes(scan.totalBytes)}</strong>
                          <div className="dim-text small-text">{scan.fileCount} berkas</div>
                        </>
                      ) : (
                        <span className="dim-text small-text">Memindai…</span>
                      )}
                    </div>
                  </div>
                  {scan && scan.files.length > 0 && (
                    <div>
                      <button
                        type="button"
                        className="ft-btn-ghost small-text"
                        onClick={() =>
                          setExpanded((prev) => ({ ...prev, [cat.id]: !prev[cat.id] }))
                        }
                      >
                        {isOpen ? '– Sembunyikan berkas' : '+ Lihat berkas'}
                      </button>
                      {isOpen && (
                        <div className="stack-v" style={{ gap: 3, marginTop: 4 }}>
                          {scan.files.slice(0, 30).map((f) => (
                            <div key={f.path} className="row-between small-text dim-text">
                              <span style={{ wordBreak: 'break-all' }}>{f.path}</span>
                              <span style={{ flexShrink: 0 }}>{fmtBytes(f.size)}</span>
                            </div>
                          ))}
                          {scan.files.length > 30 && (
                            <div className="dim-text small-text">
                              …dan {scan.files.length - 30} berkas lainnya
                            </div>
                          )}
                        </div>
                      )}
                    </div>
                  )}
                </section>
              );
            })}
        </div>
      )}

      {subtab === 1 && (
        <div className="stack-v">
          <div className="dim-text">
            Pilih drive untuk melihat folder dan berkas terbesar. Pemindaian hanya membaca.
          </div>
          <div className="row-wrap">
            {drives.map((d) => (
              <button
                key={d}
                type="button"
                className={`ft-btn${selectedDrive === d ? ' active' : ''}`}
                onClick={() => setSelectedDrive(d)}
              >
                {d}
              </button>
            ))}
            {analyzing ? (
              <>
                <span className="accent-text">Menganalisis…</span>
                <button
                  type="button"
                  className="ft-btn"
                  onClick={() => analysisAbortRef.current?.abort()}
                >
                  Batal
                </button>
              </>
            ) : (
              <button type="button" className="ft-btn" onClick={runAnalysis}>
                Analisis drive
              </button>
            )}
          </div>

          {analysis && (
            <>
              <section className="glass-card stack-v">
                <strong>
                  {analysis.root} — {analysis.fileCount} berkas, total{' '}
                  {fmtBytes(analysis.totalBytes)}
                </strong>
                {analysis.topFolders.map((folder) => {
                  const maxBytes = analysis.topFolders[0]?.bytes || 1;
                  const pctBar = Math.max(2, (folder.bytes / maxBytes) * 100);
                  return (
                    <div key={folder.name} className="stack-v" style={{ gap: 4 }}>
                      <div className="row-between">
                        <span>{folder.name}</span>
                        <div className="row-wrap">
                          <span className="dim-text small-text">{folder.count} berkas</span>
                          <strong className="accent-text">{fmtBytes(folder.bytes)}</strong>
                        </div>
                      </div>
                      <div className="progress-track" style={{ height: 5 }}>
                        <div className="progress-fill" style={{ width: `${pctBar}%` }} />
                      </div>
                    </div>
                  );
                })}
              </section>

              <section className="glass-card stack-v">
                <strong>Berkas terbesar</strong>
                {analysis.largestFiles.map((file) => (
                  <div key={file.path} className="row-between small-text">
                    <span className="dim-text" style={{ wordBreak: 'break-all' }}>
                      {file.path}
                    </span>
                    <strong className="accent-text" style={{ flexShrink: 0 }}>
                      {fmtBytes(file.size)}
                    </strong>
                  </div>
                ))}
              </section>
            </>
          )}
        </div>
      )}

      {subtab === 2 && (
        <div className="stack-v">
          <div className="dim-text small-text">
            Mode pratinjau web menampilkan simulasi daftar program terpasang (Deep Uninstaller penuh
            memerlukan registry Windows).
          </div>
          <div className="row-wrap">
            <span>Cari:</span>
            <input
              type="text"
              className="ft-input"
              value={appSearch}
              onChange={(e) => setAppSearch(e.target.value)}
              placeholder="Nama atau penerbit…"
            />
            <select
              className="ft-select"
              value={appSort}
              onChange={(e) => setAppSort(Number(e.target.value) as 0 | 1 | 2)}
            >
              <option value={0}>Nama A-Z</option>
              <option value={1}>Terbesar</option>
              <option value={2}>Terkecil</option>
            </select>
            <select
              className="ft-select"
              value={appFilter}
              onChange={(e) => setAppFilter(Number(e.target.value) as 0 | 1 | 2)}
            >
              <option value={0}>Semua</option>
              <option value={1}>Bisa di-uninstall</option>
              <option value={2}>Terlindungi</option>
            </select>
            {uninstallStatus && <span className="accent-text">{uninstallStatus}</span>}
          </div>

          {uninstallConfirm && (
            <section className="glass-card stack-v">
              <strong>Uninstall {uninstallConfirm.name}?</strong>
              <div className="dim-text">
                Uninstaller resmi aplikasi akan dijalankan. Setelah selesai, FerraTune memindai
                sisa-sisanya untuk kamu periksa.
              </div>
              <div className="row-wrap">
                <button
                  type="button"
                  className="ft-btn active"
                  onClick={() => {
                    const target = uninstallConfirm;
                    setUninstallConfirm(null);
                    setApps((prev) => prev.filter((a) => a.name !== target.name));
                    const found: Remnant[] = [
                      {
                        kind: 'folder',
                        label: `${target.installLocation}\\Cache`,
                        sizeBytes: 24 * 1024 * 1024,
                      },
                      {
                        kind: 'registry',
                        label: `HKCU\\Software\\${target.name}`,
                        sizeBytes: 0,
                      },
                    ];
                    setRemnants({ name: target.name, items: found });
                    setRemnantSelected(
                      Object.fromEntries(found.map((r) => [r.label, true]))
                    );
                    onLog(`Deep Uninstaller (simulasi): ${target.name} dihapus, 2 sisa terdeteksi.`);
                  }}
                >
                  Ya, uninstall
                </button>
                <button
                  type="button"
                  className="ft-btn"
                  onClick={() => setUninstallConfirm(null)}
                >
                  Batal
                </button>
              </div>
            </section>
          )}

          {remnants && (
            <section className="glass-card stack-v">
              <strong className="accent-text">
                Sisa {remnants.name} ({remnants.items.length})
              </strong>
              {remnants.items.map((r) => (
                <label key={r.label} className="ft-checkbox-label">
                  <input
                    type="checkbox"
                    checked={!!remnantSelected[r.label]}
                    onChange={(e) =>
                      setRemnantSelected((prev) => ({ ...prev, [r.label]: e.target.checked }))
                    }
                  />
                  <span>
                    {r.kind === 'registry'
                      ? `Registry: ${r.label}`
                      : `${r.label} (${fmtBytes(r.sizeBytes)})`}
                  </span>
                </label>
              ))}
              <div className="dim-text small-text">
                Folder dipindah ke Recycle Bin. Registry dicadangkan dulu ke berkas .reg.
              </div>
              <button
                type="button"
                className="ft-btn active"
                onClick={() => {
                  const count = Object.values(remnantSelected).filter(Boolean).length;
                  setUninstallStatus(`Sisa dibersihkan (simulasi): ${count}, gagal: 0.`);
                  setRemnants(null);
                  onLog(`Deep Uninstaller: ${count} sisa dibersihkan.`);
                }}
              >
                Bersihkan sisa terpilih
              </button>
            </section>
          )}

          {filteredApps.map((app) => (
            <section key={app.name} className="glass-card row-between">
              <div>
                <strong>{app.name}</strong>
                <div className="dim-text small-text">
                  {app.publisher} • {fmtBytes(app.sizeKb * 1024)}
                  {app.protected ? ' • terlindungi' : ''}
                </div>
              </div>
              <button
                type="button"
                className="ft-btn"
                disabled={app.protected}
                onClick={() => setUninstallConfirm(app)}
              >
                Uninstall
              </button>
            </section>
          ))}
        </div>
      )}
    </div>
  );
});
