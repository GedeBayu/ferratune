import { memo, useEffect, useMemo, useRef, useState } from 'react';
import type { FormEvent, KeyboardEvent as ReactKeyboardEvent, ReactNode } from 'react';
import type { Snapshot, TabId } from '../types';
import { fmtBytes, fmtUptime, pct } from '../utils/format';
import { AreaGlowChart, ModuleIcon, SnowflakeIcon } from './YukinoIcons';

export const TABS: { id: TabId; label: string }[] = [
  { id: 0, label: 'Dashboard' },
  { id: 1, label: 'Cleaner' },
  { id: 2, label: 'Startup' },
  { id: 3, label: 'Valorant Boost' },
  { id: 4, label: 'RenAccel' },
  { id: 5, label: 'VoiceMixer' },
  { id: 8, label: 'Soundboard' },
  { id: 6, label: 'KeyRemapper' },
  { id: 7, label: 'Pengaturan' },
];

const QUICK_COMMANDS = [
  'mode valorant',
  'mode kuliah',
  'mode santai',
  'skor',
  'bersihkan ram',
  'cek pembaruan',
  'buka cleaner',
  'buka startup',
  'buka renaccel',
  'buka voicemixer',
  'buka soundboard',
  'buka keyboard',
  'buka pengaturan',
];

interface ShellLayoutProps {
  activeTab: TabId;
  onSelectTab: (tab: TabId) => void;
  boostActive: boolean;
  autoBoost: boolean;
  snapshot: Snapshot | null;
  cpuHistory: number[];
  ramHistory: number[];
  commandReply: string;
  onRunCommand: (cmd: string) => void;
  children: ReactNode;
}

export const ShellLayout = memo(function ShellLayout({
  activeTab,
  onSelectTab,
  boostActive,
  autoBoost,
  snapshot,
  cpuHistory,
  ramHistory,
  commandReply,
  onRunCommand,
  children,
}: ShellLayoutProps) {
  const [commandText, setCommandText] = useState('');
  const [cmdFocused, setCmdFocused] = useState(false);
  const [history, setHistory] = useState<string[]>([]);
  const [historyIdx, setHistoryIdx] = useState(-1);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    const onKeyDown = (e: KeyboardEvent) => {
      if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === 'k') {
        e.preventDefault();
        inputRef.current?.focus();
      } else if (e.key === 'Escape') {
        setCmdFocused(false);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, []);

  const suggestions = useMemo(() => {
    const q = commandText.trim().toLowerCase();
    if (!cmdFocused) return [];
    if (!q) return QUICK_COMMANDS.slice(0, 6);
    return QUICK_COMMANDS.filter((c) => c.includes(q)).slice(0, 6);
  }, [cmdFocused, commandText]);

  const submitCommand = (raw: string) => {
    const trimmed = raw.trim();
    if (!trimmed) return;
    onRunCommand(trimmed);
    setHistory((prev) => [trimmed, ...prev.filter((h) => h !== trimmed)].slice(0, 15));
    setHistoryIdx(-1);
    setCommandText('');
    setCmdFocused(false);
  };

  const handleSubmit = (e: FormEvent) => {
    e.preventDefault();
    submitCommand(commandText);
  };

  const handleInputKeyDown = (e: ReactKeyboardEvent<HTMLInputElement>) => {
    if (e.key === 'ArrowUp' && history.length > 0) {
      e.preventDefault();
      const next = Math.min(history.length - 1, historyIdx + 1);
      setHistoryIdx(next);
      setCommandText(history[next]);
    } else if (e.key === 'ArrowDown') {
      e.preventDefault();
      if (historyIdx <= 0) {
        setHistoryIdx(-1);
        setCommandText('');
      } else {
        const next = historyIdx - 1;
        setHistoryIdx(next);
        setCommandText(history[next]);
      }
    } else if (e.key === 'Tab' && suggestions.length > 0) {
      e.preventDefault();
      setCommandText(suggestions[0]);
    }
  };

  const sysDisk = snapshot?.disks.find((d) => !d.removable);
  const diskUsedPct = sysDisk ? 100 - pct(sysDisk.available, sysDisk.total) : 0;
  const ramPct = snapshot ? pct(snapshot.memUsed, snapshot.memTotal) : 0;

  return (
    <div className="app-shell">
      <div className="app-bg" />

      <header className="shell-topbar">
        <div className="topbar-left">
          <span className="brand-title">FERRATUNE</span>
          <SnowflakeIcon size={16} />
          <div className="status-pill-inline">
            <span className="status-dot" />
            <span>
              {boostActive
                ? 'BOOST AKTIF'
                : autoBoost
                ? 'SIAGA — MENUNGGU VALORANT'
                : 'AUTO BOOST NONAKTIF'}
            </span>
          </div>
        </div>
        <div className="topbar-right">
          {snapshot ? `Menyala ${fmtUptime(snapshot.uptimeSecs)}` : 'Membaca sistem…'}
        </div>
      </header>

      <div className="shell-body">
        <aside className="glass-panel rail" aria-label="Navigasi Modul">
          <div className="rail-medallion">
            <div className="rail-avatar-wrap">
              <img src="/assets/portrait.jpg" alt="Yukino" className="rail-avatar" />
            </div>
            <span className="rail-name">YUKINO</span>
            <span className="rail-ribbon" />
          </div>
          <nav className="rail-nav">
            {TABS.map((tab) => {
              const selected = activeTab === tab.id;
              return (
                <button
                  key={tab.id}
                  type="button"
                  title={tab.label}
                  aria-label={tab.label}
                  className={`rail-btn${selected ? ' active' : ''}`}
                  onClick={() => onSelectTab(tab.id)}
                >
                  <span className="rail-tile">
                    <ModuleIcon index={tab.id} active={selected} />
                  </span>
                </button>
              );
            })}
          </nav>
        </aside>

        <main className="central-panel">{children}</main>

        <aside className="glass-panel telemetry-panel" aria-label="Telemetri">
          <div className="section-label">TELEMETRI</div>
          {!snapshot ? (
            <div className="dim-text small-text">Membaca…</div>
          ) : (
            <>
              <div>
                <div className="row-between">
                  <span className="dim-text small-text">CPU</span>
                  <strong className="accent-text" style={{ fontSize: 20 }}>
                    {snapshot.cpuUsage.toFixed(0)}%
                  </strong>
                </div>
                <AreaGlowChart history={cpuHistory} height={36} />
              </div>

              <div>
                <div className="row-between">
                  <span className="dim-text small-text">RAM</span>
                  <strong className="accent-text" style={{ fontSize: 20 }}>
                    {ramPct.toFixed(0)}%
                  </strong>
                </div>
                <AreaGlowChart history={ramHistory} height={36} />
                <div className="dim-text small-text">
                  {fmtBytes(snapshot.memUsed)} dari {fmtBytes(snapshot.memTotal)}
                </div>
              </div>

              {sysDisk && (
                <div>
                  <div className="row-between" style={{ marginBottom: 4 }}>
                    <span className="dim-text small-text">DISK {sysDisk.mount}</span>
                    <strong className="accent-text">{diskUsedPct.toFixed(0)}%</strong>
                  </div>
                  <div className="progress-track">
                    <div
                      className="progress-fill"
                      style={{ width: `${Math.min(100, diskUsedPct)}%` }}
                    />
                  </div>
                  <div className="dim-text small-text" style={{ marginTop: 4 }}>
                    bebas {fmtBytes(sysDisk.available)}
                  </div>
                </div>
              )}

              <div>
                <div className="section-label">MODE</div>
                <div className="accent-text" style={{ fontWeight: 600 }}>
                  {snapshot.elevated ? 'Administrator' : 'Pengguna biasa'}
                </div>
              </div>

              <div>
                <div className="section-label">AUTO BOOST</div>
                <div>{boostActive ? 'Boost aktif' : autoBoost ? 'Siaga' : 'Nonaktif'}</div>
              </div>
            </>
          )}
        </aside>
      </div>

      <footer className="shell-commandbar-wrap">
        {suggestions.length > 0 && (
          <div className="command-suggestions">
            {suggestions.map((cmd) => (
              <button
                key={cmd}
                type="button"
                className="command-chip"
                onMouseDown={(e) => {
                  e.preventDefault();
                  submitCommand(cmd);
                }}
              >
                {cmd}
              </button>
            ))}
          </div>
        )}
        <form className="shell-commandbar" onSubmit={handleSubmit}>
          <SnowflakeIcon size={16} />
          <input
            ref={inputRef}
            type="text"
            className="command-input"
            value={commandText}
            onFocus={() => setCmdFocused(true)}
            onBlur={() => setTimeout(() => setCmdFocused(false), 120)}
            onKeyDown={handleInputKeyDown}
            onChange={(e) => setCommandText(e.target.value)}
            placeholder={
              commandReply || 'Ketik perintah: mode kuliah, bersihkan ram, cek pembaruan…'
            }
          />
          <span className="command-shortcut">Ctrl+K</span>
        </form>
      </footer>
    </div>
  );
});
