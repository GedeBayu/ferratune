import { Suspense, lazy, useCallback, useEffect, useState } from 'react';
import { ShellLayout } from './components/ShellLayout';
import type { AppConfig, ReleaseInfo, ScenarioProfileId, Snapshot, TabId } from './types';
import { parseCommand } from './utils/commands';
import { pct } from './utils/format';

const DashboardTab = lazy(() =>
  import('./components/DashboardTab').then((m) => ({ default: m.DashboardTab }))
);
const CleanerTab = lazy(() =>
  import('./components/CleanerTab').then((m) => ({ default: m.CleanerTab }))
);
const StartupTab = lazy(() =>
  import('./components/StartupTab').then((m) => ({ default: m.StartupTab }))
);
const BoostTab = lazy(() =>
  import('./components/BoostTab').then((m) => ({ default: m.BoostTab }))
);
const RenAccelTab = lazy(() =>
  import('./components/RenAccelTab').then((m) => ({ default: m.RenAccelTab }))
);
const VoiceMixerTab = lazy(() =>
  import('./components/VoiceMixerTab').then((m) => ({ default: m.VoiceMixerTab }))
);
const SoundboardTab = lazy(() =>
  import('./components/SoundboardTab').then((m) => ({ default: m.SoundboardTab }))
);
const KeyRemapperTab = lazy(() =>
  import('./components/KeyRemapperTab').then((m) => ({ default: m.KeyRemapperTab }))
);
const SettingsTab = lazy(() =>
  import('./components/SettingsTab').then((m) => ({ default: m.SettingsTab }))
);

const DEFAULT_CONFIG: AppConfig = {
  tab: 0,
  processesExpanded: false,
  minimizeToTray: true,
  autoUpdateCheck: true,
  autoBoost: true,
  boostNotify: true,
  boostCloseApps: [],
  boostAutoStandby: true,
  boostCleanWebcache: true,
  boostCleanShader: false,
  profilesAuto: true,
  kuliahCloseApps: [],
};

function loadConfig(): AppConfig {
  try {
    const raw = localStorage.getItem('ferratune_config');
    if (raw) return { ...DEFAULT_CONFIG, ...(JSON.parse(raw) as Partial<AppConfig>) };
  } catch {
    // ignore
  }
  return DEFAULT_CONFIG;
}

export function App() {
  const [config, setConfig] = useState<AppConfig>(loadConfig);
  const [snapshot, setSnapshot] = useState<Snapshot | null>(null);
  const [cpuHistory, setCpuHistory] = useState<number[]>([]);
  const [ramHistory, setRamHistory] = useState<number[]>([]);
  const [boostActive, setBoostActive] = useState(false);
  const [activeProfile, setActiveProfile] = useState<ScenarioProfileId>(3);
  const [scoreExpanded, setScoreExpanded] = useState(false);
  const [commandReply, setCommandReply] = useState('');
  const [logText, setLogText] = useState('');
  const [checkingUpdate, setCheckingUpdate] = useState(false);
  const [updateStatus, setUpdateStatus] = useState<string | null>(null);
  const [updateRelease, setUpdateRelease] = useState<ReleaseInfo | null>(null);

  const updateConfig = useCallback((patch: Partial<AppConfig>) => {
    setConfig((prev) => {
      const next = { ...prev, ...patch };
      try {
        localStorage.setItem('ferratune_config', JSON.stringify(next));
      } catch {
        // ignore
      }
      return next;
    });
  }, []);

  const selectTab = useCallback(
    (tab: TabId) => {
      updateConfig({ tab });
    },
    [updateConfig]
  );

  const openSoundboard = useCallback(() => {
    selectTab(8);
  }, [selectTab]);

  const refreshLog = useCallback(async () => {
    try {
      const resp = await fetch('/api/log');
      const data = (await resp.json()) as { text: string };
      setLogText(data.text || '');
    } catch {
      // ignore
    }
  }, []);

  const appendLog = useCallback(
    async (message: string) => {
      try {
        await fetch('/api/log', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify({ message }),
        });
        refreshLog();
      } catch {
        // ignore
      }
    },
    [refreshLog]
  );

  const clearLog = useCallback(async () => {
    try {
      await fetch('/api/log', { method: 'DELETE' });
      setLogText('');
    } catch {
      // ignore
    }
  }, []);

  const checkUpdate = useCallback(async (force = false) => {
    setCheckingUpdate(true);
    setUpdateStatus(null);
    try {
      const resp = await fetch(`/api/updater/check${force ? '?force=1' : ''}`);
      const data = (await resp.json()) as {
        available: boolean;
        status: string;
        release: ReleaseInfo | null;
      };
      setUpdateStatus(data.status);
      setUpdateRelease(data.available ? data.release : null);
    } catch {
      setUpdateStatus('Gagal memeriksa pembaruan.');
    } finally {
      setCheckingUpdate(false);
    }
  }, []);

  // SSE telemetry stream with automatic visibility pause & polling fallback
  useEffect(() => {
    let source: EventSource | null = null;
    let fallbackTimer: number | null = null;

    const applySnapshot = (snap: Snapshot) => {
      setSnapshot(snap);
      setCpuHistory((prev) => [...prev.slice(-59), snap.cpuUsage]);
      setRamHistory((prev) => [...prev.slice(-59), pct(snap.memUsed, snap.memTotal)]);
    };

    const stopStream = () => {
      if (source) {
        source.close();
        source = null;
      }
      if (fallbackTimer !== null) {
        window.clearInterval(fallbackTimer);
        fallbackTimer = null;
      }
    };

    const startStream = () => {
      stopStream();
      if (document.visibilityState === 'hidden') return;

      if (typeof EventSource !== 'undefined') {
        source = new EventSource('/api/telemetry/stream');
        source.onmessage = (ev) => {
          try {
            applySnapshot(JSON.parse(ev.data) as Snapshot);
          } catch {
            // ignore malformed event
          }
        };
        source.onerror = () => {
          stopStream();
          fallbackTimer = window.setInterval(async () => {
            try {
              const resp = await fetch('/api/telemetry');
              if (resp.ok) applySnapshot((await resp.json()) as Snapshot);
            } catch {
              // ignore
            }
          }, 1500);
        };
      } else {
        fallbackTimer = window.setInterval(async () => {
          try {
            const resp = await fetch('/api/telemetry');
            if (resp.ok) applySnapshot((await resp.json()) as Snapshot);
          } catch {
            // ignore
          }
        }, 1500);
      }
    };

    const onVisibility = () => {
      if (document.visibilityState === 'visible') {
        startStream();
      } else {
        stopStream();
      }
    };

    refreshLog();
    startStream();
    document.addEventListener('visibilitychange', onVisibility);

    return () => {
      document.removeEventListener('visibilitychange', onVisibility);
      stopStream();
    };
  }, [refreshLog]);

  useEffect(() => {
    if (config.autoUpdateCheck) {
      checkUpdate(false);
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  const selectProfile = useCallback(
    (id: ScenarioProfileId) => {
      setActiveProfile(id);
      setBoostActive(id === 1);
      const label = id === 1 ? 'Mode Valorant' : id === 2 ? 'Mode Kuliah' : 'Mode Santai';
      appendLog(`Profil Skenario: ${label} dinyalakan.`);
    },
    [appendLog]
  );

  const toggleBoostManual = useCallback(() => {
    setBoostActive((prev) => {
      const next = !prev;
      setActiveProfile(next ? 1 : 3);
      appendLog(`Valorant Boost manual: ${next ? 'aktif' : 'nonaktif'}.`);
      return next;
    });
  }, [appendLog]);

  const toggleScoreExpanded = useCallback(() => {
    setScoreExpanded((v) => !v);
  }, []);

  const restoreConfig = useCallback((cfg: AppConfig) => {
    setConfig(cfg);
    try {
      localStorage.setItem('ferratune_config', JSON.stringify(cfg));
    } catch {
      // ignore
    }
  }, []);

  const runCommand = useCallback(
    (input: string) => {
      const parsed = parseCommand(input);
      switch (parsed.type) {
        case 'profile':
          selectProfile(parsed.id);
          setCommandReply(`Siap, ${parsed.name} dinyalakan.`);
          break;
        case 'clean_ram':
          updateConfig({ tab: 3 });
          setCommandReply('Membuka RAM & Service Optimizer di Valorant Boost…');
          appendLog('Command Bar: bersihkan ram');
          break;
        case 'check_update':
          updateConfig({ tab: 7 });
          checkUpdate(true);
          setCommandReply('Memeriksa pembaruan di Pengaturan…');
          break;
        case 'score':
          updateConfig({ tab: 0 });
          setScoreExpanded(true);
          setCommandReply('Rincian Skor Kesehatan dibuka di Dashboard.');
          break;
        case 'open_tab':
          updateConfig({ tab: parsed.tab });
          setCommandReply(`Membuka ${parsed.name}.`);
          break;
        default:
          setCommandReply(
            'Belum paham. Coba: mode valorant/kuliah/santai, bersihkan ram, cek pembaruan, buka cleaner, skor.'
          );
          break;
      }
    },
    [appendLog, checkUpdate, selectProfile, updateConfig]
  );

  return (
    <ShellLayout
      activeTab={config.tab}
      onSelectTab={selectTab}
      boostActive={boostActive}
      autoBoost={config.autoBoost}
      snapshot={snapshot}
      cpuHistory={cpuHistory}
      ramHistory={ramHistory}
      commandReply={commandReply}
      onRunCommand={runCommand}
    >
      <Suspense fallback={<div className="dim-text">Memuat modul…</div>}>
        {config.tab === 0 && (
          <DashboardTab
            snapshot={snapshot}
            cpuHistory={cpuHistory}
            ramHistory={ramHistory}
            config={config}
            updateConfig={updateConfig}
            boostActive={boostActive}
            activeProfile={activeProfile}
            onSelectProfile={selectProfile}
            scoreExpanded={scoreExpanded}
            onToggleScoreExpanded={toggleScoreExpanded}
            onSelectTab={selectTab}
          />
        )}
        {config.tab === 1 && <CleanerTab snapshot={snapshot} onLog={appendLog} />}
        {config.tab === 2 && <StartupTab onLog={appendLog} />}
        {config.tab === 3 && (
          <BoostTab
            snapshot={snapshot}
            config={config}
            updateConfig={updateConfig}
            boostActive={boostActive}
            onToggleBoost={toggleBoostManual}
            onLog={appendLog}
          />
        )}
        {config.tab === 4 && <RenAccelTab logText={logText} onLog={appendLog} />}
        {config.tab === 5 && (
          <VoiceMixerTab
            logText={logText}
            onLog={appendLog}
            onOpenSoundboard={openSoundboard}
          />
        )}
        {config.tab === 8 && <SoundboardTab onLog={appendLog} />}
        {config.tab === 6 && (
          <KeyRemapperTab boostActive={boostActive} logText={logText} onLog={appendLog} />
        )}
        {config.tab === 7 && (
          <SettingsTab
            config={config}
            updateConfig={updateConfig}
            onRestoreConfig={restoreConfig}
            checkingUpdate={checkingUpdate}
            updateStatus={updateStatus}
            updateRelease={updateRelease}
            onCheckUpdate={() => checkUpdate(true)}
            logText={logText}
            onRefreshLog={refreshLog}
            onClearLog={clearLog}
            onLog={appendLog}
          />
        )}
      </Suspense>
    </ShellLayout>
  );
}

export default App;
