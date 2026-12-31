import { memo, useEffect, useMemo, useState } from 'react';
import type { RemapProfile } from '../types';
import { SnowflakeIcon } from './YukinoIcons';

const KEYBOARD_ROWS: string[][] = [
  ['ESC', 'F1', 'F2', 'F3', 'F4', 'F5', 'F6', 'F7', 'F8', 'F9', 'F10', 'F11', 'F12', 'PRINTSCREEN', 'SCROLLLOCK', 'PAUSE'],
  ['GRAVE', '1', '2', '3', '4', '5', '6', '7', '8', '9', '0', 'OEMMINUS', 'OEMPLUS', 'BACKSPACE', 'INSERT', 'HOME', 'PAGEUP', 'NUMLOCK', 'NUMPAD_DIVIDE', 'NUMPAD_MULTIPLY', 'NUMPAD_SUBTRACT'],
  ['TAB', 'Q', 'W', 'E', 'R', 'T', 'Y', 'U', 'I', 'O', 'P', 'OEM4', 'OEM6', 'OEM5', 'DELETE', 'END', 'PAGEDOWN', 'NUMPAD7', 'NUMPAD8', 'NUMPAD9', 'NUMPAD_ADD'],
  ['CAPSLOCK', 'A', 'S', 'D', 'F', 'G', 'H', 'J', 'K', 'L', 'OEM1', 'OEM7', 'ENTER', 'NUMPAD4', 'NUMPAD5', 'NUMPAD6'],
  ['LSHIFT', 'Z', 'X', 'C', 'V', 'B', 'N', 'M', 'COMMA', 'PERIOD', 'OEM2', 'RSHIFT', 'UP', 'NUMPAD1', 'NUMPAD2', 'NUMPAD3', 'NUMPAD_ENTER'],
  ['LCTRL', 'LWIN', 'LALT', 'SPACE', 'RALT', 'RWIN', 'APPS', 'RCTRL', 'LEFT', 'DOWN', 'RIGHT', 'NUMPAD0', 'NUMPAD_DECIMAL'],
];

type TargetField = 'simpleFrom' | 'simpleTo' | 'comboFrom' | 'comboTo';

export const KeyRemapperTab = memo(function KeyRemapperTab({
  boostActive,
  logText,
  onLog,
}: {
  boostActive: boolean;
  logText: string;
  onLog: (msg: string) => void;
}) {
  const [profile, setProfile] = useState<RemapProfile>(() => {
    try {
      const saved = localStorage.getItem('ferratune_keyremapper');
      if (saved) return JSON.parse(saved) as RemapProfile;
    } catch {
      // ignore
    }
    return {
      enabled: true,
      copilotToCtrl: true,
      autoPauseValorant: true,
      simpleMappings: [],
      comboMappings: [],
    };
  });

  const [simpleFrom, setSimpleFrom] = useState('');
  const [simpleTo, setSimpleTo] = useState('');
  const [comboFrom, setComboFrom] = useState('');
  const [comboTo, setComboTo] = useState('');
  const [modWin, setModWin] = useState(false);
  const [modCtrl, setModCtrl] = useState(false);
  const [modAlt, setModAlt] = useState(false);
  const [modShift, setModShift] = useState(false);
  const [captureTarget, setCaptureTarget] = useState<TargetField | null>(null);
  const [keyboardTarget, setKeyboardTarget] = useState<TargetField | null>(null);
  const [error, setError] = useState('');
  const [logLive, setLogLive] = useState(false);

  const saveProfile = (next: RemapProfile) => {
    setProfile(next);
    try {
      localStorage.setItem('ferratune_keyremapper', JSON.stringify(next));
    } catch {
      // ignore
    }
  };

  const assignTarget = (target: TargetField, value: string) => {
    if (target === 'simpleFrom') setSimpleFrom(value);
    else if (target === 'simpleTo') setSimpleTo(value);
    else if (target === 'comboFrom') setComboFrom(value);
    else setComboTo(value);
  };

  useEffect(() => {
    if (!captureTarget) return;
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === 'Escape') {
        setCaptureTarget(null);
        return;
      }
      const parts: string[] = [];
      if (e.ctrlKey && e.key !== 'Control') parts.push('LCTRL');
      if (e.altKey && e.key !== 'Alt') parts.push('LALT');
      if (e.shiftKey && e.key !== 'Shift') parts.push('LSHIFT');
      if (e.metaKey && e.key !== 'Meta') parts.push('LWIN');
      const main = e.key === ' ' ? 'SPACE' : e.key.toUpperCase();
      if (!['CONTROL', 'ALT', 'SHIFT', 'META'].includes(main)) {
        parts.push(main);
      }
      const val = parts.join('+');
      if (val) assignTarget(captureTarget, val);
      setCaptureTarget(null);
    };
    window.addEventListener('keydown', onKeyDown, true);
    return () => window.removeEventListener('keydown', onKeyDown, true);
  }, [captureTarget]);

  const conflictWarning = useMemo(() => {
    const activeFroms = [...profile.simpleMappings, ...profile.comboMappings]
      .filter((m) => m.enabled)
      .map((m) => m.from.trim().toUpperCase());
    const dup = activeFroms.find((k, i) => activeFroms.indexOf(k) !== i);
    return dup ? `Peringatan: tombol asal '${dup}' memiliki lebih dari satu mapping aktif.` : '';
  }, [profile]);

  const statusText = !profile.enabled
    ? 'Status: Nonaktif'
    : profile.autoPauseValorant && boostActive
    ? 'Status: Jeda (Valorant)'
    : 'Status: Aktif';

  return (
    <div className="stack-v">
      <div>
        <div className="tab-header">
          <h1 className="tab-title">KeyRemapper</h1>
          <SnowflakeIcon size={18} />
        </div>
        <div className="accent-text">
          {statusText} - Valorant: {boostActive ? 'AKTIF' : 'Standby'}
        </div>
        {error && <div className="warn-text">{error}</div>}
        {conflictWarning && <div className="warn-text small-text">{conflictWarning}</div>}
        {captureTarget && (
          <div className="accent-text">
            Tekan tombol/kombinasi sekarang... (Esc untuk batal)
          </div>
        )}
      </div>

      <section className="glass-card stack-v">
        <div className="row-wrap">
          <label className="ft-checkbox-label">
            <input
              type="checkbox"
              checked={profile.enabled}
              onChange={(e) => saveProfile({ ...profile, enabled: e.target.checked })}
            />
            <span>Aktifkan Remapper</span>
          </label>
          <label className="ft-checkbox-label">
            <input
              type="checkbox"
              checked={profile.copilotToCtrl}
              onChange={(e) => saveProfile({ ...profile, copilotToCtrl: e.target.checked })}
            />
            <span>Tombol Copilot ke Right Ctrl (Mode TAP Latch)</span>
          </label>
          <label className="ft-checkbox-label">
            <input
              type="checkbox"
              checked={profile.autoPauseValorant}
              onChange={(e) => saveProfile({ ...profile, autoPauseValorant: e.target.checked })}
            />
            <span>Auto-Pause saat Valorant Aktif</span>
          </label>
        </div>
        <div className="dim-text small-text">
          Copilot pada laptop ini mendukung mode TAP: tekan & lepas Copilot lalu tekan huruf (mis.
          P/C/V = Ctrl+P/C/V). Untuk Ctrl+Shift gunakan Shift kanan. Hook keyboard global aktif pada
          aplikasi desktop Windows.
        </div>
      </section>

      {/* Mapping Sederhana */}
      <section className="glass-card stack-v">
        <strong>MAPPING SEDERHANA (1 TOMBOL KE 1 TOMBOL)</strong>
        {profile.simpleMappings.length === 0 ? (
          <div className="dim-text small-text">Belum ada mapping sederhana.</div>
        ) : (
          profile.simpleMappings.map((m, idx) => (
            <div key={`${m.from}-${m.to}-${idx}`} className="row-wrap">
              <input
                type="checkbox"
                style={{ accentColor: '#7FD4FF' }}
                checked={m.enabled}
                onChange={(e) => {
                  const next = profile.simpleMappings.map((x, i) =>
                    i === idx ? { ...x, enabled: e.target.checked } : x
                  );
                  saveProfile({ ...profile, simpleMappings: next });
                }}
              />
              <span>
                {m.from.toUpperCase()} ke {m.to.toUpperCase()}
              </span>
              <button
                type="button"
                className="ft-btn"
                onClick={() =>
                  saveProfile({
                    ...profile,
                    simpleMappings: profile.simpleMappings.filter((_, i) => i !== idx),
                  })
                }
              >
                Hapus
              </button>
            </div>
          ))
        )}

        <div className="row-wrap">
          <input
            type="text"
            className="ft-input"
            style={{ width: 150 }}
            value={simpleFrom}
            onChange={(e) => setSimpleFrom(e.target.value)}
            placeholder="Asal (mis. CAPSLOCK)"
          />
          <button type="button" className="ft-btn" onClick={() => setCaptureTarget('simpleFrom')}>
            Tekan...
          </button>
          <button type="button" className="ft-btn" onClick={() => setKeyboardTarget('simpleFrom')}>
            Keyboard
          </button>
        </div>

        <div className="row-wrap">
          <input
            type="text"
            className="ft-input"
            style={{ width: 150 }}
            value={simpleTo}
            onChange={(e) => setSimpleTo(e.target.value)}
            placeholder="Tujuan (mis. LCTRL)"
          />
          <button type="button" className="ft-btn" onClick={() => setCaptureTarget('simpleTo')}>
            Tekan...
          </button>
          <button type="button" className="ft-btn" onClick={() => setKeyboardTarget('simpleTo')}>
            Keyboard
          </button>
          <button
            type="button"
            className="ft-btn active"
            onClick={() => {
              const fromClean = simpleFrom.trim().toUpperCase();
              const toClean = simpleTo.trim().toUpperCase();
              if (!fromClean || !toClean || fromClean === toClean) {
                const msg =
                  fromClean === toClean && fromClean
                    ? `Mapping tidak boleh memetakan '${fromClean}' ke dirinya sendiri.`
                    : `Mapping sederhana tidak valid: asal '${simpleFrom}' tujuan '${simpleTo}'.`;
                setError(msg);
                onLog(`KeyRemapper error: ${msg}`);
                return;
              }
              setError('');
              saveProfile({
                ...profile,
                simpleMappings: [
                  ...profile.simpleMappings,
                  { from: fromClean, to: toClean, enabled: true },
                ],
              });
              onLog(`KeyRemapper: ${fromClean} -> ${toClean} ditambahkan.`);
              setSimpleFrom('');
              setSimpleTo('');
            }}
          >
            Tambah
          </button>
        </div>
      </section>

      {/* Mapping Kombinasi */}
      <section className="glass-card stack-v">
        <strong>MAPPING KOMBINASI (1 TOMBOL KE KOMBINASI)</strong>
        {profile.comboMappings.length === 0 ? (
          <div className="dim-text small-text">Belum ada mapping kombinasi.</div>
        ) : (
          profile.comboMappings.map((m, idx) => (
            <div key={`${m.from}-${m.to}-${idx}`} className="row-wrap">
              <input
                type="checkbox"
                style={{ accentColor: '#7FD4FF' }}
                checked={m.enabled}
                onChange={(e) => {
                  const next = profile.comboMappings.map((x, i) =>
                    i === idx ? { ...x, enabled: e.target.checked } : x
                  );
                  saveProfile({ ...profile, comboMappings: next });
                }}
              />
              <span>
                {m.from.toUpperCase()} ke {m.to.toUpperCase()}
              </span>
              <button
                type="button"
                className="ft-btn"
                onClick={() =>
                  saveProfile({
                    ...profile,
                    comboMappings: profile.comboMappings.filter((_, i) => i !== idx),
                  })
                }
              >
                Hapus
              </button>
            </div>
          ))
        )}

        <div className="row-wrap">
          <input
            type="text"
            className="ft-input"
            style={{ width: 165 }}
            value={comboFrom}
            onChange={(e) => setComboFrom(e.target.value)}
            placeholder="Tombol Asal (mis. GRAVE)"
          />
          <button type="button" className="ft-btn" onClick={() => setCaptureTarget('comboFrom')}>
            Tekan...
          </button>
          <button type="button" className="ft-btn" onClick={() => setKeyboardTarget('comboFrom')}>
            Keyboard
          </button>
        </div>

        <div className="row-wrap">
          <label className="ft-checkbox-label">
            <input type="checkbox" checked={modWin} onChange={(e) => setModWin(e.target.checked)} />
            <span>Win</span>
          </label>
          <label className="ft-checkbox-label">
            <input
              type="checkbox"
              checked={modCtrl}
              onChange={(e) => setModCtrl(e.target.checked)}
            />
            <span>Ctrl</span>
          </label>
          <label className="ft-checkbox-label">
            <input type="checkbox" checked={modAlt} onChange={(e) => setModAlt(e.target.checked)} />
            <span>Alt</span>
          </label>
          <label className="ft-checkbox-label">
            <input
              type="checkbox"
              checked={modShift}
              onChange={(e) => setModShift(e.target.checked)}
            />
            <span>Shift</span>
          </label>
        </div>

        <div className="row-wrap">
          <input
            type="text"
            className="ft-input"
            style={{ width: 185 }}
            value={comboTo}
            onChange={(e) => setComboTo(e.target.value)}
            placeholder="Tombol Utama (mis. S / PERIOD)"
          />
          <button type="button" className="ft-btn" onClick={() => setCaptureTarget('comboTo')}>
            Tekan...
          </button>
          <button type="button" className="ft-btn" onClick={() => setKeyboardTarget('comboTo')}>
            Keyboard
          </button>
          <button
            type="button"
            className="ft-btn active"
            onClick={() => {
              if (!comboFrom.trim() || !comboTo.trim()) {
                const msg = `Mapping kombinasi tidak valid: asal '${comboFrom}' utama '${comboTo}'.`;
                setError(msg);
                onLog(`KeyRemapper error: ${msg}`);
                return;
              }
              setError('');
              const mods: string[] = [];
              if (modWin) mods.push('LWIN');
              if (modCtrl) mods.push('LCTRL');
              if (modAlt) mods.push('LALT');
              if (modShift) mods.push('LSHIFT');
              const main = comboTo.trim().toUpperCase();
              const to = main.includes('+') || mods.length === 0 ? main : `${mods.join('+')}+${main}`;
              saveProfile({
                ...profile,
                comboMappings: [
                  ...profile.comboMappings,
                  { from: comboFrom.trim().toUpperCase(), to, enabled: true },
                ],
              });
              onLog(`KeyRemapper kombinasi: ${comboFrom.trim().toUpperCase()} -> ${to} ditambahkan.`);
              setComboFrom('');
              setComboTo('');
              setModWin(false);
              setModCtrl(false);
              setModAlt(false);
              setModShift(false);
            }}
          >
            Tambah
          </button>
        </div>
      </section>

      <section className="glass-card stack-v">
        <div>
          <button
            type="button"
            className="ft-btn"
            onClick={() => setLogLive((v) => !v)}
          >
            {logLive
              ? 'Log Diagnostik (Klik untuk buka/tutup) - live'
              : 'Log Diagnostik (Klik untuk buka/tutup)'}
          </button>
        </div>
        {logLive && <pre className="log-box">{logText || '(log kosong)'}</pre>}
      </section>

      {keyboardTarget && (
        <div className="modal-backdrop" onClick={() => setKeyboardTarget(null)}>
          <div className="modal-card stack-v" onClick={(e) => e.stopPropagation()}>
            <div className="row-between">
              <strong>Pilih Tombol dari Keyboard Visual</strong>
              <button
                type="button"
                className="ft-btn"
                onClick={() => setKeyboardTarget(null)}
              >
                Tutup
              </button>
            </div>
            <div className="stack-v" style={{ gap: 6 }}>
              {KEYBOARD_ROWS.map((row, rIdx) => (
                <div key={rIdx} className="row-wrap" style={{ gap: 4 }}>
                  {row.map((key) => (
                    <button
                      key={key}
                      type="button"
                      className="ft-btn"
                      style={{ padding: '4px 8px', fontSize: 11.5, borderRadius: 8 }}
                      onClick={() => {
                        assignTarget(keyboardTarget, key);
                        setKeyboardTarget(null);
                      }}
                    >
                      {key}
                    </button>
                  ))}
                </div>
              ))}
            </div>
          </div>
        </div>
      )}
    </div>
  );
});
