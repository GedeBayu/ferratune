import { memo, useCallback, useEffect, useMemo, useRef, useState } from 'react';
import type { ChangeEvent } from 'react';
import type {
  AudioDeviceOption,
  SoundPad,
  SoundPadRoute,
  SoundboardConfig,
  SoundboardRoute,
} from '../types';
import { soundboardEngine, type BusLevels } from '../utils/soundboardEngine';
import {
  DEFAULT_SOUNDBOARD_CONFIG,
  DEFAULT_SOUNDBOARD_PADS,
  deleteAudioBlob,
  loadSoundboardConfig,
  saveAudioBlob,
  saveSoundboardConfig,
} from '../utils/soundboardStore';
import { SnowflakeIcon } from './YukinoIcons';

const ROUTE_LABELS: Record<SoundboardRoute, string> = {
  game: 'Hanya Game',
  discord: 'Hanya Discord',
  both: 'Game + Discord',
};

const PAD_ROUTE_OPTIONS: { value: SoundPadRoute; label: string }[] = [
  { value: 'inherit', label: 'Ikuti Global' },
  { value: 'game', label: 'Hanya Game' },
  { value: 'discord', label: 'Hanya Discord' },
  { value: 'both', label: 'Game + Discord' },
];

export const SoundboardTab = memo(function SoundboardTab({
  onLog,
}: {
  onLog: (msg: string) => void;
}) {
  const [config, setConfig] = useState<SoundboardConfig>(loadSoundboardConfig);
  const [devices, setDevices] = useState<AudioDeviceOption[]>([]);
  const [activePadIds, setActivePadIds] = useState<string[]>([]);
  const [levels, setLevels] = useState<BusLevels>({ game: 0, discord: 0, monitor: 0, mic: 0 });
  const [statusMsg, setStatusMsg] = useState('');
  const [categoryFilter, setCategoryFilter] = useState('Semua');
  const [searchQuery, setSearchQuery] = useState('');
  const [guideOpen, setGuideOpen] = useState(false);
  const [routingOpen, setRoutingOpen] = useState(true);
  const fileInputRef = useRef<HTMLInputElement>(null);
  const sinkSupported = useMemo(() => soundboardEngine.getSupportsSinkSelection(), []);

  const updateConfig = useCallback((patch: Partial<SoundboardConfig>) => {
    setConfig((prev) => {
      const next = { ...prev, ...patch };
      saveSoundboardConfig(next);
      return next;
    });
  }, []);

  const refreshDevices = useCallback(async (requestPermission = false) => {
    if (requestPermission && navigator.mediaDevices?.getUserMedia) {
      try {
        const tmp = await navigator.mediaDevices.getUserMedia({ audio: true });
        for (const track of tmp.getTracks()) track.stop();
      } catch {
        setStatusMsg('Izin audio belum diberikan; nama perangkat mungkin tidak tampil lengkap.');
      }
    }
    const list = await soundboardEngine.listDevices();
    setDevices(list);
    if (list.length > 0 && requestPermission) {
      setStatusMsg(`${list.length} perangkat audio terdeteksi.`);
    }
  }, []);

  useEffect(() => {
    refreshDevices(false);
    soundboardEngine.setVoicesListener(setActivePadIds);
    return () => {
      soundboardEngine.setVoicesListener(null);
    };
  }, [refreshDevices]);

  useEffect(() => {
    let cancelled = false;
    void (async () => {
      await soundboardEngine.syncConfig(config);
      if (config.micPassthrough) {
        const err = await soundboardEngine.syncMicPassthrough(config);
        if (!cancelled && err) {
          setStatusMsg(err);
          updateConfig({ micPassthrough: false });
        }
      }
    })();
    return () => {
      cancelled = true;
    };
  }, [config, updateConfig]);

  // Smooth VU metering via rAF only when playing or mic pass-through is active
  useEffect(() => {
    if (activePadIds.length === 0 && !config.micPassthrough) {
      setLevels({ game: 0, discord: 0, monitor: 0, mic: 0 });
      return;
    }
    let rafId = 0;
    let lastSample = 0;
    const tick = (ts: number) => {
      if (ts - lastSample >= 50) {
        lastSample = ts;
        setLevels(soundboardEngine.readLevels());
      }
      rafId = requestAnimationFrame(tick);
    };
    rafId = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(rafId);
  }, [activePadIds.length, config.micPassthrough]);

  const handlePlayPad = useCallback(
    async (pad: SoundPad) => {
      const ok = await soundboardEngine.triggerPad(pad, config);
      if (!ok) {
        setStatusMsg(`Audio untuk "${pad.name}" tidak ditemukan di penyimpanan browser.`);
        return;
      }
      const route = pad.routeOverride === 'inherit' ? config.globalRoute : pad.routeOverride;
      setStatusMsg(`Memutar "${pad.name}" -> ${ROUTE_LABELS[route]}`);
    },
    [config]
  );

  // Keyboard hotkey triggers (1..9 & Esc to stop all)
  useEffect(() => {
    if (!config.globalHotkeys) return;
    const onKeyDown = (e: KeyboardEvent) => {
      const tag = (e.target as HTMLElement | null)?.tagName?.toLowerCase();
      if (tag === 'input' || tag === 'textarea' || tag === 'select') return;
      if (e.ctrlKey || e.metaKey || e.altKey) return;

      if (e.key === 'Escape') {
        soundboardEngine.stopAll();
        setStatusMsg('Semua suara dihentikan.');
        return;
      }
      const pressed = e.key.toUpperCase();
      const matched = config.pads.find(
        (p) => p.hotkey.trim().toUpperCase() === pressed
      );
      if (matched) {
        e.preventDefault();
        void handlePlayPad(matched);
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [config.globalHotkeys, config.pads, handlePlayPad]);

  const handleUploadFiles = async (e: ChangeEvent<HTMLInputElement>) => {
    const files = e.target.files;
    if (!files || files.length === 0) return;

    const added: SoundPad[] = [];
    const usedHotkeys = new Set(config.pads.map((p) => p.hotkey.toUpperCase()));
    const candidates = ['9', 'Q', 'E', 'R', 'T', 'Y', 'F', 'G', 'Z', 'X', 'C', 'V'];

    for (const file of Array.from(files)) {
      const id = `custom-${Date.now()}-${Math.random().toString(36).slice(2, 7)}`;
      try {
        await saveAudioBlob(id, file);
        let durationLabel = '';
        try {
          durationLabel = await soundboardEngine.decodeAudioFileDuration(file);
        } catch {
          durationLabel = 'Audio';
        }
        const freeHotkey = candidates.find((k) => !usedHotkeys.has(k)) ?? '';
        if (freeHotkey) usedHotkeys.add(freeHotkey);

        const cleanName = file.name.replace(/\.[^.]+$/, '').slice(0, 28) || 'Klip Kustom';
        added.push({
          id,
          name: cleanName,
          category: 'Kustom',
          hotkey: freeHotkey,
          volume: 100,
          loop: false,
          routeOverride: 'inherit',
          kind: 'custom',
          durationLabel,
        });
      } catch {
        setStatusMsg(`Gagal menyimpan file "${file.name}".`);
      }
    }

    if (added.length > 0) {
      updateConfig({ pads: [...config.pads, ...added] });
      setStatusMsg(`${added.length} klip audio ditambahkan ke Soundboard.`);
      onLog(`Soundboard: ${added.length} audio kustom ditambahkan.`);
    }
    e.target.value = '';
  };

  const updatePad = (id: string, patch: Partial<SoundPad>) => {
    updateConfig({
      pads: config.pads.map((p) => (p.id === id ? { ...p, ...patch } : p)),
    });
  };

  const removePad = async (pad: SoundPad) => {
    soundboardEngine.stopPad(pad.id);
    if (pad.kind === 'custom') {
      soundboardEngine.evictCustomBuffer(pad.id);
      try {
        await deleteAudioBlob(pad.id);
      } catch {
        // ignore
      }
    }
    updateConfig({ pads: config.pads.filter((p) => p.id !== pad.id) });
    onLog(`Soundboard: pad "${pad.name}" dihapus.`);
  };

  const outputDevices = useMemo(
    () => devices.filter((d) => d.kind === 'audiooutput'),
    [devices]
  );
  const inputDevices = useMemo(
    () => devices.filter((d) => d.kind === 'audioinput'),
    [devices]
  );

  const categories = useMemo(() => {
    const set = new Set<string>(['Semua']);
    for (const p of config.pads) set.add(p.category);
    return Array.from(set);
  }, [config.pads]);

  const filteredPads = useMemo(() => {
    const q = searchQuery.trim().toLowerCase();
    return config.pads.filter((p) => {
      if (categoryFilter !== 'Semua' && p.category !== categoryFilter) return false;
      if (q && !p.name.toLowerCase().includes(q) && !p.category.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [categoryFilter, config.pads, searchQuery]);

  const activeSet = useMemo(() => new Set(activePadIds), [activePadIds]);

  const gameRoutingActive = config.globalRoute === 'game' || config.globalRoute === 'both';
  const discordRoutingActive =
    config.globalRoute === 'discord' || config.globalRoute === 'both';

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">Soundboard</h1>
          <SnowflakeIcon size={18} />
        </div>
        <p className="subtitle">
          Putar efek suara & audio klip ke voice chat Game, Discord, atau keduanya sekaligus dengan
          campuran mikrofon langsung.
        </p>
      </div>

      {/* Global Routing Target */}
      <section className="glass-card stack-v">
        <div className="row-between" style={{ flexWrap: 'wrap' }}>
          <strong>Tujuan Output Soundboard</strong>
          <button
            type="button"
            className="ft-btn"
            onClick={() => {
              soundboardEngine.stopAll();
              setStatusMsg('Semua suara dihentikan.');
            }}
          >
            Stop Semua (Esc)
          </button>
        </div>

        <div className="row-wrap">
          {(['game', 'discord', 'both'] as SoundboardRoute[]).map((route) => (
            <button
              key={route}
              type="button"
              className={`ft-btn${config.globalRoute === route ? ' active' : ''}`}
              onClick={() => {
                updateConfig({ globalRoute: route });
                onLog(`Soundboard: tujuan output diatur ke ${ROUTE_LABELS[route]}.`);
              }}
            >
              {route === 'game'
                ? 'Kirim ke Game'
                : route === 'discord'
                ? 'Kirim ke Discord'
                : 'Game + Discord (Keduanya)'}
            </button>
          ))}
        </div>

        <div className="grid-2">
          <div className="row-wrap">
            <span style={{ minWidth: 130 }}>Volume Master</span>
            <input
              type="range"
              className="ft-range"
              style={{ flex: 1 }}
              min={0}
              max={150}
              value={config.masterVolume}
              onChange={(e) => updateConfig({ masterVolume: Number(e.target.value) })}
            />
            <strong className="accent-text" style={{ width: 46 }}>
              {config.masterVolume}%
            </strong>
          </div>

          <div className="row-wrap">
            <label className="ft-checkbox-label" style={{ minWidth: 130 }}>
              <input
                type="checkbox"
                checked={config.monitorLocal}
                onChange={(e) => updateConfig({ monitorLocal: e.target.checked })}
              />
              <span>Dengar Sendiri</span>
            </label>
            <input
              type="range"
              className="ft-range"
              style={{ flex: 1 }}
              min={0}
              max={100}
              disabled={!config.monitorLocal}
              value={config.monitorVolume}
              onChange={(e) => updateConfig({ monitorVolume: Number(e.target.value) })}
            />
            <strong className="accent-text" style={{ width: 46 }}>
              {config.monitorLocal ? `${config.monitorVolume}%` : 'Mati'}
            </strong>
          </div>

          <div className="row-wrap">
            <span style={{ minWidth: 130 }} className={gameRoutingActive ? '' : 'dim-text'}>
              Gain Jalur Game
            </span>
            <input
              type="range"
              className="ft-range"
              style={{ flex: 1 }}
              min={0}
              max={150}
              value={config.gameVolume}
              onChange={(e) => updateConfig({ gameVolume: Number(e.target.value) })}
            />
            <strong className="accent-text" style={{ width: 46 }}>
              {config.gameVolume}%
            </strong>
          </div>

          <div className="row-wrap">
            <span style={{ minWidth: 130 }} className={discordRoutingActive ? '' : 'dim-text'}>
              Gain Jalur Discord
            </span>
            <input
              type="range"
              className="ft-range"
              style={{ flex: 1 }}
              min={0}
              max={150}
              value={config.discordVolume}
              onChange={(e) => updateConfig({ discordVolume: Number(e.target.value) })}
            />
            <strong className="accent-text" style={{ width: 46 }}>
              {config.discordVolume}%
            </strong>
          </div>
        </div>

        {/* Live Signal Bus Meters */}
        <div className="stack-v" style={{ gap: 6, paddingTop: 4 }}>
          <div className="meter-row">
            <span className="small-text dim-text">Sinyal Game</span>
            <div className="meter-track">
              <div className="meter-fill" style={{ width: `${levels.game}%` }} />
            </div>
            <span className="small-text accent-text">{levels.game}%</span>
          </div>
          <div className="meter-row">
            <span className="small-text dim-text">Sinyal Discord</span>
            <div className="meter-track">
              <div className="meter-fill" style={{ width: `${levels.discord}%` }} />
            </div>
            <span className="small-text accent-text">{levels.discord}%</span>
          </div>
          <div className="meter-row">
            <span className="small-text dim-text">Monitor Lokal</span>
            <div className="meter-track">
              <div className="meter-fill" style={{ width: `${levels.monitor}%` }} />
            </div>
            <span className="small-text accent-text">{levels.monitor}%</span>
          </div>
        </div>

        {statusMsg && <div className="accent-text small-text">{statusMsg}</div>}
      </section>

      {/* Hardware Device Routing & Mic Mix */}
      <section className="glass-card stack-v">
        <div className="row-between" style={{ flexWrap: 'wrap' }}>
          <strong>Perangkat Audio, Virtual Cable & Mikrofon</strong>
          <div className="row-wrap">
            <button
              type="button"
              className="ft-btn"
              onClick={() => refreshDevices(true)}
            >
              Muat Perangkat Audio
            </button>
            <button
              type="button"
              className="ft-btn-ghost small-text"
              onClick={() => setRoutingOpen((v) => !v)}
            >
              {routingOpen ? 'Sembunyikan' : 'Tampilkan'}
            </button>
          </div>
        </div>

        {routingOpen && (
          <div className="stack-v">
            {!sinkSupported && (
              <div className="warn-text small-text">
                Browser ini belum mendukung pemilihan perangkat output terpisah; gunakan browser
                berbasis Chromium untuk mengirim ke Virtual Cable berbeda.
              </div>
            )}

            <div className="grid-2">
              <label className="stack-v" style={{ gap: 4 }}>
                <span className="small-text dim-text">
                  Output Jalur Game (mis. VoiceMeeter Input / CABLE Input)
                </span>
                <select
                  className="ft-select"
                  value={config.gameSinkId}
                  onChange={(e) => updateConfig({ gameSinkId: e.target.value })}
                >
                  <option value="default">Default Sistem</option>
                  {outputDevices.map((d) => (
                    <option key={d.deviceId} value={d.deviceId}>
                      {d.label}
                    </option>
                  ))}
                </select>
              </label>

              <label className="stack-v" style={{ gap: 4 }}>
                <span className="small-text dim-text">
                  Output Jalur Discord (mis. VoiceMeeter Aux / CABLE-B Input)
                </span>
                <select
                  className="ft-select"
                  value={config.discordSinkId}
                  onChange={(e) => updateConfig({ discordSinkId: e.target.value })}
                >
                  <option value="default">Default Sistem</option>
                  {outputDevices.map((d) => (
                    <option key={d.deviceId} value={d.deviceId}>
                      {d.label}
                    </option>
                  ))}
                </select>
              </label>

              <label className="stack-v" style={{ gap: 4 }}>
                <span className="small-text dim-text">Output Monitor Lokal (Headset Anda)</span>
                <select
                  className="ft-select"
                  value={config.monitorSinkId}
                  onChange={(e) => updateConfig({ monitorSinkId: e.target.value })}
                >
                  <option value="default">Default Sistem</option>
                  {outputDevices.map((d) => (
                    <option key={d.deviceId} value={d.deviceId}>
                      {d.label}
                    </option>
                  ))}
                </select>
              </label>

              <label className="stack-v" style={{ gap: 4 }}>
                <span className="small-text dim-text">Mikrofon Masuk (untuk digabung)</span>
                <select
                  className="ft-select"
                  value={config.micDeviceId}
                  onChange={(e) => updateConfig({ micDeviceId: e.target.value })}
                >
                  <option value="default">Mikrofon Default</option>
                  {inputDevices.map((d) => (
                    <option key={d.deviceId} value={d.deviceId}>
                      {d.label}
                    </option>
                  ))}
                </select>
              </label>
            </div>

            <div className="row-wrap">
              <label className="ft-checkbox-label">
                <input
                  type="checkbox"
                  checked={config.micPassthrough}
                  onChange={(e) => {
                    const enabled = e.target.checked;
                    updateConfig({ micPassthrough: enabled });
                    onLog(
                      `Soundboard: penggabungan mikrofon ${enabled ? 'diaktifkan' : 'dimatikan'}.`
                    );
                  }}
                />
                <span>Gabungkan suara mikrofon ke jalur Game & Discord</span>
              </label>
              <label className="ft-checkbox-label">
                <input
                  type="checkbox"
                  checked={config.micDucking}
                  onChange={(e) => updateConfig({ micDucking: e.target.checked })}
                />
                <span>Auto-duck mic saat soundboard bunyi</span>
              </label>
            </div>

            {config.micPassthrough && (
              <div className="grid-2">
                <div className="row-wrap">
                  <span style={{ minWidth: 110 }}>Gain Mikrofon</span>
                  <input
                    type="range"
                    className="ft-range"
                    style={{ flex: 1 }}
                    min={0}
                    max={200}
                    value={config.micGain}
                    onChange={(e) => updateConfig({ micGain: Number(e.target.value) })}
                  />
                  <strong className="accent-text" style={{ width: 46 }}>
                    {config.micGain}%
                  </strong>
                </div>
                <div className="meter-row">
                  <span className="small-text dim-text">Sinyal Mic</span>
                  <div className="meter-track">
                    <div className="meter-fill" style={{ width: `${levels.mic}%` }} />
                  </div>
                  <span className="small-text accent-text">{levels.mic}%</span>
                </div>
              </div>
            )}

            <div>
              <button
                type="button"
                className="ft-btn-ghost small-text"
                onClick={() => setGuideOpen((v) => !v)}
              >
                {guideOpen
                  ? '–  Sembunyikan panduan setup Game & Discord'
                  : '+  Panduan agar suara terdengar teman di Game & Discord'}
              </button>
              {guideOpen && (
                <div className="log-box" style={{ marginTop: 6 }}>
                  1. Pasang perangkat audio virtual seperti VoiceMeeter Banana atau VB-Cable di
                  Windows agar tersedia dua jalur input virtual (misal VoiceMeeter Input untuk Game
                  dan VoiceMeeter Aux Input untuk Discord).{'\n'}
                  2. Klik "Muat Perangkat Audio", lalu pilih jalur output Game dan jalur output
                  Discord pada dropdown di atas, serta headset asli Anda sebagai Monitor Lokal.
                  {'\n'}
                  3. Aktifkan "Gabungkan suara mikrofon", lalu di pengaturan Voice Chat Game pilih
                  VoiceMeeter Output (B1) sebagai mikrofon, dan di Discord pilih VoiceMeeter Aux
                  Output (B2) sebagai Input Device.{'\n'}
                  4. Pilih tujuan "Kirim ke Game", "Kirim ke Discord", atau "Game + Discord" sesuai
                  kebutuhan saat bermain.
                </div>
              )}
            </div>
          </div>
        )}
      </section>

      {/* Soundboard Pads */}
      <section className="glass-card stack-v">
        <div className="row-between" style={{ flexWrap: 'wrap' }}>
          <strong>Daftar Tombol Suara ({filteredPads.length})</strong>
          <div className="row-wrap">
            <input
              ref={fileInputRef}
              type="file"
              accept="audio/*"
              multiple
              style={{ display: 'none' }}
              onChange={handleUploadFiles}
            />
            <button
              type="button"
              className="ft-btn active"
              onClick={() => fileInputRef.current?.click()}
            >
              + Tambah Audio
            </button>
            <button
              type="button"
              className="ft-btn"
              onClick={() => {
                soundboardEngine.stopAll();
                updateConfig({
                  ...DEFAULT_SOUNDBOARD_CONFIG,
                  pads: DEFAULT_SOUNDBOARD_PADS,
                });
                setStatusMsg('Soundboard dikembalikan ke preset bawaan.');
                onLog('Soundboard: reset ke preset bawaan.');
              }}
            >
              Reset Default
            </button>
          </div>
        </div>

        <div className="row-between" style={{ flexWrap: 'wrap' }}>
          <div className="row-wrap">
            {categories.map((cat) => (
              <button
                key={cat}
                type="button"
                className={`ft-btn${categoryFilter === cat ? ' active' : ''}`}
                style={{ padding: '4px 10px', fontSize: 12.5 }}
                onClick={() => setCategoryFilter(cat)}
              >
                {cat}
              </button>
            ))}
          </div>

          <div className="row-wrap">
            <input
              type="text"
              className="ft-input"
              placeholder="Cari efek suara…"
              value={searchQuery}
              onChange={(e) => setSearchQuery(e.target.value)}
              style={{ width: 170 }}
            />
            <label className="ft-checkbox-label small-text">
              <input
                type="checkbox"
                checked={config.overlapMode}
                onChange={(e) => updateConfig({ overlapMode: e.target.checked })}
              />
              <span>Tumpuk suara</span>
            </label>
            <label className="ft-checkbox-label small-text">
              <input
                type="checkbox"
                checked={config.globalHotkeys}
                onChange={(e) => updateConfig({ globalHotkeys: e.target.checked })}
              />
              <span>Hotkey cepat</span>
            </label>
          </div>
        </div>

        <div className="soundboard-grid">
          {filteredPads.map((pad) => {
            const playing = activeSet.has(pad.id);
            return (
              <div key={pad.id} className={`sound-pad${playing ? ' playing' : ''}`}>
                <button
                  type="button"
                  className="sound-pad-trigger"
                  onClick={() => {
                    if (playing && pad.loop) {
                      soundboardEngine.stopPad(pad.id);
                    } else {
                      void handlePlayPad(pad);
                    }
                  }}
                >
                  <span style={{ overflow: 'hidden', textOverflow: 'ellipsis', whiteSpace: 'nowrap' }}>
                    {playing ? '▶ ' : ''}
                    {pad.name}
                  </span>
                  {pad.hotkey && <span className="sound-hotkey-badge">{pad.hotkey}</span>}
                </button>

                <div className="row-between small-text dim-text">
                  <span>
                    {pad.category}
                    {pad.durationLabel ? ` • ${pad.durationLabel}` : ''}
                  </span>
                  {playing ? (
                    <button
                      type="button"
                      className="ft-btn-ghost small-text warn-text"
                      style={{ padding: '1px 6px' }}
                      onClick={() => soundboardEngine.stopPad(pad.id)}
                    >
                      Stop
                    </button>
                  ) : (
                    pad.kind === 'custom' && (
                      <button
                        type="button"
                        className="ft-btn-ghost small-text warn-text"
                        style={{ padding: '1px 6px' }}
                        onClick={() => void removePad(pad)}
                      >
                        Hapus
                      </button>
                    )
                  )}
                </div>

                <div className="row-wrap" style={{ gap: 6 }}>
                  <input
                    type="range"
                    className="ft-range"
                    style={{ flex: 1, minWidth: 70 }}
                    min={10}
                    max={150}
                    value={pad.volume}
                    title="Volume klip"
                    onChange={(e) => updatePad(pad.id, { volume: Number(e.target.value) })}
                  />
                  <span className="small-text accent-text" style={{ width: 34 }}>
                    {pad.volume}%
                  </span>
                </div>

                <div className="row-between" style={{ gap: 6 }}>
                  <select
                    className="ft-select"
                    style={{ flex: 1, padding: '3px 6px', fontSize: 12 }}
                    value={pad.routeOverride}
                    aria-label={`Tujuan ${pad.name}`}
                    onChange={(e) =>
                      updatePad(pad.id, { routeOverride: e.target.value as SoundPadRoute })
                    }
                  >
                    {PAD_ROUTE_OPTIONS.map((opt) => (
                      <option key={opt.value} value={opt.value}>
                        {opt.label}
                      </option>
                    ))}
                  </select>

                  <label className="ft-checkbox-label small-text" title="Putar berulang">
                    <input
                      type="checkbox"
                      checked={pad.loop}
                      onChange={(e) => updatePad(pad.id, { loop: e.target.checked })}
                    />
                    <span>Loop</span>
                  </label>

                  <input
                    type="text"
                    className="ft-input"
                    maxLength={1}
                    title="Tombol hotkey"
                    value={pad.hotkey}
                    onChange={(e) =>
                      updatePad(pad.id, { hotkey: e.target.value.toUpperCase() })
                    }
                    style={{ width: 30, textAlign: 'center', padding: '2px 4px', fontSize: 12 }}
                  />
                </div>
              </div>
            );
          })}
        </div>
      </section>
    </div>
  );
});
