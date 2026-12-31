import { memo, useEffect, useState } from 'react';
import type { AppAudio, VoiceStrip } from '../types';
import { loadSoundboardConfig } from '../utils/soundboardStore';
import { SnowflakeIcon } from './YukinoIcons';

const INITIAL_STRIPS: VoiceStrip[] = [
  { label: 'Strip 0 (Mic)', isBus: false, idx: 0, gain: 0, mute: false, a1: false, b1: true },
  { label: 'Strip 3 (Musik VAIO)', isBus: false, idx: 3, gain: -6, mute: false, a1: true, b1: false },
  { label: 'Bus B1 (Discord Out)', isBus: true, idx: 3, gain: 0, mute: false, a1: false, b1: false },
];

const INITIAL_APPS: AppAudio[] = [
  { pid: 4102, name: 'Discord.exe', volume: 80, mute: false, bound: false, offsetFromMaster: 20 },
  { pid: 5210, name: 'Spotify.exe', volume: 22, mute: false, bound: true, offsetFromMaster: -38 },
  { pid: 6390, name: 'chrome.exe', volume: 50, mute: false, bound: false, offsetFromMaster: -10 },
];

interface SavedMixerState {
  strips: VoiceStrip[];
  outputVolume: number;
  inputVolume: number;
  apps: AppAudio[];
}

function loadMixerState(): SavedMixerState {
  try {
    const raw = localStorage.getItem('ferratune_voicemixer');
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<SavedMixerState>;
      if (parsed.strips && parsed.apps) {
        return {
          strips: parsed.strips,
          outputVolume: parsed.outputVolume ?? 60,
          inputVolume: parsed.inputVolume ?? 85,
          apps: parsed.apps,
        };
      }
    }
  } catch {
    // ignore
  }
  return {
    strips: INITIAL_STRIPS,
    outputVolume: 60,
    inputVolume: 85,
    apps: INITIAL_APPS,
  };
}

export const VoiceMixerTab = memo(function VoiceMixerTab({
  logText,
  onLog,
  onOpenSoundboard,
}: {
  logText: string;
  onLog: (msg: string) => void;
  onOpenSoundboard?: () => void;
}) {
  const initial = loadMixerState();
  const soundboardRoute = loadSoundboardConfig().globalRoute;
  const routeLabel =
    soundboardRoute === 'game'
      ? 'Game'
      : soundboardRoute === 'discord'
      ? 'Discord'
      : 'Game + Discord';
  const [connected, setConnected] = useState(true);
  const [strips, setStrips] = useState<VoiceStrip[]>(initial.strips);
  const [outputVolume, setOutputVolume] = useState(initial.outputVolume);
  const [inputVolume, setInputVolume] = useState(initial.inputVolume);
  const [apps, setApps] = useState<AppAudio[]>(initial.apps);
  const [logOpen, setLogOpen] = useState(false);

  useEffect(() => {
    try {
      localStorage.setItem(
        'ferratune_voicemixer',
        JSON.stringify({ strips, outputVolume, inputVolume, apps })
      );
    } catch {
      // ignore
    }
  }, [strips, outputVolume, inputVolume, apps]);

  const handleMasterChange = (nextMaster: number) => {
    setOutputVolume(nextMaster);
    setApps((prev) =>
      prev.map((app) => {
        if (!app.bound) return app;
        const target = Math.max(0, Math.min(100, Math.round(nextMaster + app.offsetFromMaster)));
        return { ...app, volume: target };
      })
    );
  };

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">VoiceMixer</h1>
          <SnowflakeIcon size={18} />
        </div>
        <p className="subtitle" style={{ color: connected ? '#7FD4FF' : '#A9BCD6' }}>
          {connected
            ? 'VoiceMeeter: Mode Pratinjau — Panel tersinkron (Binding master-ke-aplikasi aktif).'
            : 'VoiceMeeter: Standby — klik Sambungkan Ulang untuk menyambung.'}
        </p>
      </div>

      <div className="row-wrap">
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            setConnected(true);
            onLog('VoiceMixer: simulasi VoiceMeeter Banana dijalankan.');
          }}
        >
          Jalankan VoiceMeeter Banana
        </button>
        <button
          type="button"
          className="ft-btn"
          onClick={() => onLog('VoiceMixer: perintah tampilkan jendela VoiceMeeter dikirim.')}
        >
          Tampilkan Jendela VoiceMeeter
        </button>
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            setConnected(true);
            onLog('VoiceMixer: sambung ulang Remote API.');
          }}
        >
          Sambungkan Ulang
        </button>
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            setStrips(INITIAL_STRIPS);
            setOutputVolume(60);
            setInputVolume(85);
            setApps(INITIAL_APPS);
            onLog('VoiceMixer: pengaturan dikembalikan ke default.');
          }}
        >
          Reset Default
        </button>
        {onOpenSoundboard && (
          <button type="button" className="ft-btn active" onClick={onOpenSoundboard}>
            Buka Soundboard ({routeLabel})
          </button>
        )}
      </div>

      <section className="glass-card stack-v">
        <strong>VoiceMeeter — Panel Discord</strong>
        {strips.map((strip) => (
          <div key={strip.label} className="row-between" style={{ flexWrap: 'wrap' }}>
            <strong style={{ minWidth: 170 }}>{strip.label}</strong>
            <div className="row-wrap" style={{ flex: 1 }}>
              <input
                type="range"
                className="ft-range"
                min={-60}
                max={12}
                step={0.5}
                value={strip.gain}
                onChange={(e) => {
                  const val = parseFloat(e.target.value);
                  setStrips((prev) =>
                    prev.map((s) => (s.label === strip.label ? { ...s, gain: val } : s))
                  );
                }}
              />
              <span
                className={strip.gain > 0 ? 'warn-text' : 'accent-text'}
                style={{ width: 64 }}
              >
                {strip.gain.toFixed(1)} dB
              </span>
              <label className="ft-checkbox-label">
                <input
                  type="checkbox"
                  checked={strip.mute}
                  onChange={(e) =>
                    setStrips((prev) =>
                      prev.map((s) =>
                        s.label === strip.label ? { ...s, mute: e.target.checked } : s
                      )
                    )
                  }
                />
                <span>Mute</span>
              </label>
              {!strip.isBus && (
                <>
                  <label className="ft-checkbox-label">
                    <input
                      type="checkbox"
                      checked={strip.a1}
                      onChange={(e) =>
                        setStrips((prev) =>
                          prev.map((s) =>
                            s.label === strip.label ? { ...s, a1: e.target.checked } : s
                          )
                        )
                      }
                    />
                    <span>A1</span>
                  </label>
                  <label className="ft-checkbox-label">
                    <input
                      type="checkbox"
                      checked={strip.b1}
                      onChange={(e) =>
                        setStrips((prev) =>
                          prev.map((s) =>
                            s.label === strip.label ? { ...s, b1: e.target.checked } : s
                          )
                        )
                      }
                    />
                    <span>B1</span>
                  </label>
                </>
              )}
            </div>
          </div>
        ))}
      </section>

      <section className="glass-card stack-v">
        <strong>Audio Windows</strong>
        <div className="row-wrap">
          <span style={{ minWidth: 120 }}>Volume output</span>
          <input
            type="range"
            className="ft-range"
            min={0}
            max={100}
            value={outputVolume}
            onChange={(e) => handleMasterChange(Number(e.target.value))}
          />
          <strong className="accent-text">{outputVolume}%</strong>
        </div>
        <div className="row-wrap">
          <span style={{ minWidth: 120 }}>Volume input</span>
          <input
            type="range"
            className="ft-range"
            min={0}
            max={100}
            value={inputVolume}
            onChange={(e) => setInputVolume(Number(e.target.value))}
          />
          <strong className="accent-text">{inputVolume}%</strong>
        </div>
      </section>

      <section className="glass-card stack-v">
        <strong>Volume per aplikasi</strong>
        <div className="dim-text small-text">
          Bind to master menjaga selisih volume terhadap master output saat slider utama digeser.
        </div>
        {apps.map((app) => (
          <div key={app.pid} className="row-between" style={{ flexWrap: 'wrap' }}>
            <span style={{ minWidth: 130 }}>{app.name}</span>
            <div className="row-wrap" style={{ flex: 1 }}>
              <input
                type="range"
                className="ft-range"
                min={0}
                max={100}
                value={app.volume}
                onChange={(e) => {
                  const vol = Number(e.target.value);
                  setApps((prev) =>
                    prev.map((a) =>
                      a.pid === app.pid
                        ? { ...a, volume: vol, offsetFromMaster: vol - outputVolume }
                        : a
                    )
                  );
                }}
              />
              <span className="accent-text" style={{ width: 42 }}>
                {app.volume}%
              </span>
              <label className="ft-checkbox-label">
                <input
                  type="checkbox"
                  checked={app.mute}
                  onChange={(e) =>
                    setApps((prev) =>
                      prev.map((a) => (a.pid === app.pid ? { ...a, mute: e.target.checked } : a))
                    )
                  }
                />
                <span>Mute</span>
              </label>
              <label className="ft-checkbox-label">
                <input
                  type="checkbox"
                  checked={app.bound}
                  onChange={(e) => {
                    const bound = e.target.checked;
                    setApps((prev) =>
                      prev.map((a) =>
                        a.pid === app.pid
                          ? { ...a, bound, offsetFromMaster: a.volume - outputVolume }
                          : a
                      )
                    );
                    onLog(
                      `VoiceMixer: ${app.name} ${bound ? 'diikat ke master' : 'dilepas dari master'}.`
                    );
                  }}
                />
                <span>Bind to master</span>
              </label>
            </div>
          </div>
        ))}
      </section>

      <section className="glass-card stack-v">
        <div>
          <button type="button" className="ft-btn" onClick={() => setLogOpen((v) => !v)}>
            {logOpen ? 'Sembunyikan log diagnostik' : 'Lihat log diagnostik'}
          </button>
        </div>
        {logOpen && (
          <pre className="log-box">
            VoiceMixer mode pratinjau web (DLL Remote API & Endpoint Windows tersedia di Windows).
            {logText ? `\n${logText}` : ''}
          </pre>
        )}
      </section>
    </div>
  );
});
