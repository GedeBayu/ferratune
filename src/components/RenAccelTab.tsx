import { memo, useEffect, useMemo, useRef, useState } from 'react';
import type { AccelMode, AccelProfile, AccelStore } from '../types';
import {
  buildRawAccelSettingsJson,
  createDefaultAccelStore,
  createDefaultProfile,
  evalCurve,
} from '../utils/renaccel';
import { SnowflakeIcon } from './YukinoIcons';

const MODES: AccelMode[] = ['natural', 'synchronous', 'classic', 'power', 'jump', 'noaccel'];

interface RenAccelTabProps {
  logText: string;
  onLog: (msg: string) => void;
}

export const RenAccelTab = memo(function RenAccelTab({ logText, onLog }: RenAccelTabProps) {
  const [store, setStore] = useState<AccelStore>(() => {
    try {
      const saved = localStorage.getItem('ferratune_renaccel');
      if (saved) {
        const parsed = JSON.parse(saved) as AccelStore;
        if (parsed.profiles?.length > 0) return parsed;
      }
    } catch {
      // ignore
    }
    return createDefaultAccelStore();
  });
  const [selectedIdx, setSelectedIdx] = useState(0);
  const [status, setStatus] = useState('');
  const [previewJson, setPreviewJson] = useState<string | null>(null);
  const [logLive, setLogLive] = useState(false);
  const [hoverSpeed, setHoverSpeed] = useState<number | null>(null);

  // Mouse speed test area with RAF + EMA smoothing for high-polling-rate mice
  const lastMouseRef = useRef<{ x: number; y: number; t: number } | null>(null);
  const pendingSpeedRef = useRef<number>(0);
  const rafRef = useRef<number | null>(null);
  const [mouseSpeed, setMouseSpeed] = useState(0);

  useEffect(() => {
    return () => {
      if (rafRef.current !== null) cancelAnimationFrame(rafRef.current);
    };
  }, []);

  const safeIdx = Math.min(selectedIdx, store.profiles.length - 1);
  const profile = store.profiles[safeIdx];

  const saveStore = (next: AccelStore) => {
    setStore(next);
    try {
      localStorage.setItem('ferratune_renaccel', JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const updateProfile = (patch: Partial<AccelProfile>) => {
    const nextProfiles = store.profiles.map((p, i) => (i === safeIdx ? { ...p, ...patch } : p));
    saveStore({ ...store, profiles: nextProfiles });
  };

  const curvePoints = useMemo(() => {
    const maxX = 40;
    const maxY = 2.0;
    const w = 640;
    const h = 180;
    const pts: string[] = [];
    for (let i = 0; i <= 80; i++) {
      const x = (maxX * i) / 80;
      const y = Math.max(0, Math.min(maxY, evalCurve(profile, x)));
      const px = (w * x) / maxX;
      const py = h - (h * y) / maxY;
      pts.push(`${px.toFixed(1)},${py.toFixed(1)}`);
    }
    return pts.join(' ');
  }, [profile]);

  const hoverMarker = useMemo(() => {
    if (hoverSpeed === null) return null;
    const maxX = 40;
    const maxY = 2.0;
    const w = 640;
    const h = 180;
    const mult = evalCurve(profile, hoverSpeed);
    const y = Math.max(0, Math.min(maxY, mult));
    return {
      speed: hoverSpeed,
      mult,
      px: (w * hoverSpeed) / maxX,
      py: h - (h * y) / maxY,
    };
  }, [hoverSpeed, profile]);

  const edpi = profile.dpi * store.valoSens;
  const cm360 = edpi > 0 ? (360 * 2.54) / (edpi * 0.07) : 0;
  const testMult = evalCurve(profile, mouseSpeed);

  const numField = (label: string, key: keyof AccelProfile, step = 0.05) => (
    <label key={String(key)} className="stack-v" style={{ gap: 3 }}>
      <span className="small-text dim-text">{label}</span>
      <input
        type="number"
        step={step}
        className="ft-input"
        style={{ width: '100%' }}
        value={Number(profile[key])}
        onChange={(e) => updateProfile({ [key]: parseFloat(e.target.value) || 0 })}
      />
    </label>
  );

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">RenAccel</h1>
          <SnowflakeIcon size={18} />
        </div>
        <p className="subtitle">
          Editor kurva RawAccel. Profil aktif:{' '}
          <strong className="accent-text">{store.active}</strong>
          {' • '}Penerapan driver RawAccel (`writer.exe`) tersedia di Windows desktop.
        </p>
      </div>

      <div className="row-wrap">
        <select
          className="ft-select"
          value={safeIdx}
          onChange={(e) => setSelectedIdx(Number(e.target.value))}
        >
          {store.profiles.map((p, i) => (
            <option key={`${p.name}-${i}`} value={i}>
              {p.name}
            </option>
          ))}
        </select>
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            const next = createDefaultProfile({ name: `Profil ${store.profiles.length + 1}` });
            saveStore({ ...store, profiles: [...store.profiles, next] });
            setSelectedIdx(store.profiles.length);
          }}
        >
          Profil baru
        </button>
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            const copy = { ...profile, name: `${profile.name} (Copy)` };
            saveStore({ ...store, profiles: [...store.profiles, copy] });
            setSelectedIdx(store.profiles.length);
          }}
        >
          Duplikat
        </button>
        <button
          type="button"
          className="ft-btn"
          disabled={store.profiles.length <= 1}
          onClick={() => {
            const next = store.profiles.filter((_, i) => i !== safeIdx);
            saveStore({ ...store, profiles: next });
            setSelectedIdx(0);
          }}
        >
          Hapus
        </button>
        <button
          type="button"
          className="ft-btn"
          onClick={() => {
            const def = createDefaultAccelStore();
            saveStore(def);
            setSelectedIdx(0);
            setStatus('Profil bawaan dipulihkan.');
          }}
        >
          Reset Default
        </button>
        <button
          type="button"
          className="ft-btn active"
          onClick={() => {
            saveStore({ ...store, active: profile.name });
            const msg = `Profil '${profile.name}' disimpan & disiapkan (mode ${profile.mode}).`;
            setStatus(msg);
            onLog(`RenAccel: ${msg}`);
          }}
        >
          Terapkan profil
        </button>
        {status && <span className="accent-text small-text">{status}</span>}
      </div>

      {/* Curve Card */}
      <section className="glass-card stack-v">
        <div className="row-wrap">
          <span>Nama profil</span>
          <input
            type="text"
            className="ft-input"
            value={profile.name}
            onChange={(e) => updateProfile({ name: e.target.value })}
          />
          <span>Mode</span>
          <select
            className="ft-select"
            value={profile.mode}
            onChange={(e) => updateProfile({ mode: e.target.value as AccelMode })}
          >
            {MODES.map((m) => (
              <option key={m} value={m}>
                {m}
              </option>
            ))}
          </select>
        </div>

        <div
          style={{
            background: 'rgba(11, 18, 32, 0.65)',
            borderRadius: 12,
            padding: 8,
            border: '1px solid rgba(127, 212, 255, 0.16)',
            position: 'relative',
          }}
        >
          <svg
            width="100%"
            height="180"
            viewBox="0 0 640 180"
            preserveAspectRatio="none"
            style={{ cursor: 'crosshair', display: 'block' }}
            onMouseMove={(e) => {
              const rect = e.currentTarget.getBoundingClientRect();
              const ratio = Math.max(0, Math.min(1, (e.clientX - rect.left) / rect.width));
              setHoverSpeed(ratio * 40);
            }}
            onMouseLeave={() => setHoverSpeed(null)}
          >
            {[1, 2, 3].map((i) => (
              <line
                key={i}
                x1={0}
                y1={(180 * i) / 4}
                x2={640}
                y2={(180 * i) / 4}
                stroke="rgba(127, 212, 255, 0.16)"
                strokeWidth="1"
              />
            ))}
            <polyline
              points={curvePoints}
              fill="none"
              stroke="rgba(127, 212, 255, 0.35)"
              strokeWidth="5"
            />
            <polyline points={curvePoints} fill="none" stroke="#7FD4FF" strokeWidth="2" />
            {hoverMarker && (
              <>
                <line
                  x1={hoverMarker.px}
                  y1={0}
                  x2={hoverMarker.px}
                  y2={180}
                  stroke="rgba(127, 212, 255, 0.45)"
                  strokeDasharray="3 3"
                  strokeWidth="1"
                />
                <circle cx={hoverMarker.px} cy={hoverMarker.py} r="4.5" fill="#F5F9FF" stroke="#7FD4FF" strokeWidth="2" />
              </>
            )}
          </svg>
        </div>
        <div className="row-between">
          <div className="dim-text small-text">
            Sumbu X: kecepatan input (counts/ms) • Sumbu Y: pengali sensitivitas
          </div>
          {hoverMarker && (
            <div className="accent-text small-text">
              {hoverMarker.speed.toFixed(1)} c/ms → {hoverMarker.mult.toFixed(3)}x (
              {(store.valoSens * hoverMarker.mult).toFixed(3)} sens)
            </div>
          )}
        </div>

        <div
          style={{
            display: 'grid',
            gridTemplateColumns: 'repeat(auto-fill, minmax(150px, 1fr))',
            gap: 10,
          }}
        >
          {numField('Sens multiplier', 'sensMult', 0.01)}
          {numField('Input offset', 'inputOffset', 0.1)}
          {numField('Output offset', 'outputOffset', 0.01)}
          {numField('Y/X ratio', 'yxRatio', 0.01)}
          {numField('Rotasi (derajat)', 'rotation', 0.1)}
          <label className="ft-checkbox-label" style={{ alignSelf: 'end', paddingBottom: 6 }}>
            <input
              type="checkbox"
              checked={profile.gain}
              onChange={(e) => updateProfile({ gain: e.target.checked })}
            />
            <span>Gain Mode</span>
          </label>
          {numField('Domain X', 'domainX', 0.05)}
          {numField('Domain Y', 'domainY', 0.05)}
          {numField('Range X', 'rangeX', 0.05)}
          {numField('Range Y', 'rangeY', 0.05)}

          {profile.mode === 'natural' && (
            <>
              {numField('Limit (batas atas)', 'limit', 0.05)}
              {numField('Decay rate', 'decayRate', 0.01)}
            </>
          )}
          {profile.mode === 'synchronous' && (
            <>
              {numField('Sync speed', 'syncSpeed', 0.5)}
              {numField('Motivity', 'motivity', 0.05)}
              {numField('Gamma', 'gamma', 0.1)}
              {numField('Smooth', 'smooth', 0.05)}
            </>
          )}
          {profile.mode === 'classic' && (
            <>
              {numField('Acceleration', 'acceleration', 0.001)}
              {numField('Exponent', 'exponentClassic', 0.1)}
              {numField('Cap X', 'capX', 1)}
              {numField('Cap Y', 'capY', 0.05)}
            </>
          )}
          {profile.mode === 'power' && (
            <>
              {numField('Scale', 'scale', 0.05)}
              {numField('Exponent power', 'exponentPower', 0.01)}
              {numField('Cap X', 'capX', 1)}
              {numField('Cap Y', 'capY', 0.05)}
            </>
          )}
          {profile.mode === 'jump' && (
            <>
              {numField('Jump speed (Cap X)', 'capX', 0.5)}
              {numField('Output (Cap Y)', 'capY', 0.05)}
              {numField('Smooth', 'smooth', 0.05)}
            </>
          )}
          {numField('DPI', 'dpi', 50)}
          {numField('Polling rate', 'poll', 125)}
        </div>
      </section>

      {/* Valorant Sensitivity Converter */}
      <section className="glass-card stack-v">
        <strong>Konverter sensitivitas Valorant</strong>
        <div className="row-wrap">
          <span>Sens Valorant</span>
          <input
            type="number"
            step="0.001"
            className="ft-input"
            style={{ width: 110 }}
            value={store.valoSens}
            onChange={(e) =>
              saveStore({ ...store, valoSens: Math.max(0.01, parseFloat(e.target.value) || 0.01) })
            }
          />
          <span className="accent-text">
            eDPI {edpi.toFixed(0)} • {cm360.toFixed(1)} cm/360
          </span>
        </div>
        <div style={{ overflowX: 'auto' }}>
          <table style={{ width: '100%', borderCollapse: 'collapse', textAlign: 'left' }}>
            <thead>
              <tr className="dim-text small-text">
                <th style={{ padding: '6px 8px' }}>Kecepatan</th>
                <th style={{ padding: '6px 8px' }}>Pengali</th>
                <th style={{ padding: '6px 8px' }}>Sens efektif</th>
                <th style={{ padding: '6px 8px' }}>cm/360</th>
              </tr>
            </thead>
            <tbody>
              {[2, 5, 10, 20, 40, 60].map((speed) => {
                const mult = evalCurve(profile, speed);
                const eff = store.valoSens * mult;
                const edpiEff = profile.dpi * eff;
                const cm = edpiEff > 0 ? (360 * 2.54) / (edpiEff * 0.07) : 0;
                return (
                  <tr
                    key={speed}
                    style={{ borderTop: '1px solid rgba(127, 212, 255, 0.14)' }}
                  >
                    <td style={{ padding: '6px 8px' }}>{speed} c/ms</td>
                    <td style={{ padding: '6px 8px' }}>{mult.toFixed(3)}x</td>
                    <td style={{ padding: '6px 8px' }}>{eff.toFixed(3)}</td>
                    <td style={{ padding: '6px 8px' }}>{cm.toFixed(1)} cm</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      </section>

      {/* Mouse Speed Test Area */}
      <section className="glass-card stack-v">
        <strong>Area uji gerak mouse</strong>
        <div
          onMouseMove={(e) => {
            const now = performance.now();
            const prev = lastMouseRef.current;
            if (prev) {
              const dt = Math.max(1, now - prev.t);
              const dist = Math.hypot(e.clientX - prev.x, e.clientY - prev.y);
              pendingSpeedRef.current = pendingSpeedRef.current * 0.65 + (dist / dt) * 0.35;
              if (rafRef.current === null) {
                rafRef.current = requestAnimationFrame(() => {
                  rafRef.current = null;
                  setMouseSpeed(pendingSpeedRef.current);
                });
              }
            }
            lastMouseRef.current = { x: e.clientX, y: e.clientY, t: now };
          }}
          onMouseLeave={() => {
            lastMouseRef.current = null;
            pendingSpeedRef.current = 0;
            setMouseSpeed(0);
          }}
          style={{
            height: 110,
            borderRadius: 12,
            border: '1px solid #7FD4FF',
            display: 'flex',
            flexDirection: 'column',
            alignItems: 'center',
            justifyContent: 'center',
            userSelect: 'none',
            background: 'rgba(11, 18, 32, 0.45)',
          }}
        >
          <div>Gerakkan mouse di area ini</div>
          <div className="accent-text">
            Kecepatan: {mouseSpeed.toFixed(1)} counts/ms • Pengali: {testMult.toFixed(3)}x
          </div>
        </div>
      </section>

      {/* Settings.json Preview & Log */}
      <section className="glass-card stack-v">
        <strong>Pratinjau settings.json & log</strong>
        <div className="row-wrap">
          <button
            type="button"
            className="ft-btn"
            onClick={() => {
              setLogLive(false);
              setPreviewJson(buildRawAccelSettingsJson(profile));
            }}
          >
            Muat pratinjau settings.json
          </button>
          <button
            type="button"
            className="ft-btn"
            onClick={() => {
              const text = previewJson ?? buildRawAccelSettingsJson(profile);
              navigator.clipboard?.writeText(text);
              setStatus('settings.json disalin ke clipboard.');
            }}
          >
            Salin JSON
          </button>
          <button
            type="button"
            className={`ft-btn${logLive ? ' active' : ''}`}
            onClick={() => setLogLive((v) => !v)}
          >
            {logLive ? 'Sembunyikan log (live)' : 'Lihat log (live)'}
          </button>
        </div>
        {logLive && <pre className="log-box">{logText || '(log kosong)'}</pre>}
        {!logLive && previewJson && <pre className="log-box">{previewJson}</pre>}
      </section>

      {/* Auto Switch & Folder */}
      <section className="glass-card stack-v">
        <strong>Profil otomatis & folder RawAccel</strong>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={store.autoSwitch}
            onChange={(e) => saveStore({ ...store, autoSwitch: e.target.checked })}
          />
          <span>Profil Otomatis: ganti profil saat Valorant dibuka/ditutup</span>
        </label>
        <label className="ft-checkbox-label">
          <input
            type="checkbox"
            checked={store.applyOnStart}
            onChange={(e) => saveStore({ ...store, applyOnStart: e.target.checked })}
          />
          <span>Terapkan profil aktif saat FerraTune dibuka</span>
        </label>
        <div className="row-wrap">
          <span>Saat Valorant:</span>
          <select
            className="ft-select"
            value={store.gameProfile}
            onChange={(e) => saveStore({ ...store, gameProfile: e.target.value })}
          >
            {store.profiles.map((p) => (
              <option key={p.name} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
          <span>Desktop:</span>
          <select
            className="ft-select"
            value={store.desktopProfile}
            onChange={(e) => saveStore({ ...store, desktopProfile: e.target.value })}
          >
            {store.profiles.map((p) => (
              <option key={p.name} value={p.name}>
                {p.name}
              </option>
            ))}
          </select>
        </div>
        <div className="row-wrap">
          <span>Folder RawAccel</span>
          <input
            type="text"
            className="ft-input"
            style={{ flex: 1, minWidth: 220 }}
            value={store.rawAccelDir}
            onChange={(e) => saveStore({ ...store, rawAccelDir: e.target.value })}
            placeholder="C:\\Program Files\\RawAccel"
          />
        </div>
      </section>
    </div>
  );
});
