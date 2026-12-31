import type { SoundPad, SoundboardConfig } from '../types';

export const SOUNDBOARD_STORAGE_KEY = 'ferratune_soundboard_v1';
const DB_NAME = 'ferratune_soundboard_db';
const DB_STORE = 'audio_blobs';
const DB_VERSION = 1;

export const DEFAULT_SOUNDBOARD_PADS: SoundPad[] = [
  {
    id: 'preset-airhorn',
    name: 'Airhorn Hype',
    category: 'Meme',
    hotkey: '1',
    volume: 100,
    loop: false,
    routeOverride: 'inherit',
    kind: 'preset',
    presetId: 'airhorn',
    durationLabel: '0.9s',
  },
  {
    id: 'preset-boom',
    name: 'Vine Boom',
    category: 'Meme',
    hotkey: '2',
    volume: 105,
    loop: false,
    routeOverride: 'inherit',
    kind: 'preset',
    presetId: 'boom',
    durationLabel: '0.8s',
  },
  {
    id: 'preset-rimshot',
    name: 'Ba Dum Tss',
    category: 'Komedi',
    hotkey: '3',
    volume: 100,
    loop: false,
    routeOverride: 'inherit',
    kind: 'preset',
    presetId: 'rimshot',
    durationLabel: '1.1s',
  },
  {
    id: 'preset-clutch',
    name: 'Clutch Fanfare',
    category: 'Game',
    hotkey: '4',
    volume: 95,
    loop: false,
    routeOverride: 'inherit',
    kind: 'preset',
    presetId: 'fanfare',
    durationLabel: '1.4s',
  },
  {
    id: 'preset-sad',
    name: 'Sad Wah-Wah',
    category: 'Komedi',
    hotkey: '5',
    volume: 95,
    loop: false,
    routeOverride: 'inherit',
    kind: 'preset',
    presetId: 'sad',
    durationLabel: '1.6s',
  },
  {
    id: 'preset-ping',
    name: 'Tactical Ping',
    category: 'Game',
    hotkey: '6',
    volume: 90,
    loop: false,
    routeOverride: 'inherit',
    kind: 'preset',
    presetId: 'ping',
    durationLabel: '0.4s',
  },
  {
    id: 'preset-laser',
    name: 'Pew Laser',
    category: 'Efek',
    hotkey: '7',
    volume: 90,
    loop: false,
    routeOverride: 'inherit',
    kind: 'preset',
    presetId: 'laser',
    durationLabel: '0.5s',
  },
  {
    id: 'preset-bruh',
    name: 'Sub Drop Alert',
    category: 'Meme',
    hotkey: '8',
    volume: 100,
    loop: false,
    routeOverride: 'inherit',
    kind: 'preset',
    presetId: 'subdrop',
    durationLabel: '1.0s',
  },
];

export const DEFAULT_SOUNDBOARD_CONFIG: SoundboardConfig = {
  globalRoute: 'both',
  monitorLocal: true,
  masterVolume: 100,
  monitorVolume: 75,
  gameVolume: 100,
  discordVolume: 100,
  gameSinkId: 'default',
  discordSinkId: 'default',
  monitorSinkId: 'default',
  micPassthrough: false,
  micDeviceId: 'default',
  micGain: 100,
  micDucking: true,
  overlapMode: true,
  globalHotkeys: true,
  pads: DEFAULT_SOUNDBOARD_PADS,
};

export function loadSoundboardConfig(): SoundboardConfig {
  try {
    const raw = localStorage.getItem(SOUNDBOARD_STORAGE_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as Partial<SoundboardConfig>;
      return {
        ...DEFAULT_SOUNDBOARD_CONFIG,
        ...parsed,
        pads: Array.isArray(parsed.pads) && parsed.pads.length > 0
          ? parsed.pads
          : DEFAULT_SOUNDBOARD_PADS,
      };
    }
  } catch {
    // ignore corrupted storage
  }
  return DEFAULT_SOUNDBOARD_CONFIG;
}

export function saveSoundboardConfig(cfg: SoundboardConfig): void {
  try {
    localStorage.setItem(SOUNDBOARD_STORAGE_KEY, JSON.stringify(cfg));
  } catch {
    // ignore quota errors
  }
}

function openAudioDb(): Promise<IDBDatabase> {
  return new Promise((resolve, reject) => {
    if (typeof indexedDB === 'undefined') {
      reject(new Error('IndexedDB tidak tersedia'));
      return;
    }
    const req = indexedDB.open(DB_NAME, DB_VERSION);
    req.onupgradeneeded = () => {
      const db = req.result;
      if (!db.objectStoreNames.contains(DB_STORE)) {
        db.createObjectStore(DB_STORE);
      }
    };
    req.onsuccess = () => resolve(req.result);
    req.onerror = () => reject(req.error ?? new Error('Gagal membuka penyimpanan audio'));
  });
}

export async function saveAudioBlob(id: string, blob: Blob): Promise<void> {
  const db = await openAudioDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(DB_STORE, 'readwrite');
    tx.objectStore(DB_STORE).put(blob, id);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error('Gagal menyimpan file audio'));
  });
  db.close();
}

export async function loadAudioBlob(id: string): Promise<Blob | null> {
  const db = await openAudioDb();
  const result = await new Promise<Blob | null>((resolve, reject) => {
    const tx = db.transaction(DB_STORE, 'readonly');
    const req = tx.objectStore(DB_STORE).get(id);
    req.onsuccess = () => resolve((req.result as Blob | undefined) ?? null);
    req.onerror = () => reject(req.error ?? new Error('Gagal membaca file audio'));
  });
  db.close();
  return result;
}

export async function deleteAudioBlob(id: string): Promise<void> {
  const db = await openAudioDb();
  await new Promise<void>((resolve, reject) => {
    const tx = db.transaction(DB_STORE, 'readwrite');
    tx.objectStore(DB_STORE).delete(id);
    tx.oncomplete = () => resolve();
    tx.onerror = () => reject(tx.error ?? new Error('Gagal menghapus file audio'));
  });
  db.close();
}
