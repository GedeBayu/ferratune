import type {
  AudioDeviceOption,
  SoundPad,
  SoundboardConfig,
  SoundboardRoute,
} from '../types';
import { loadAudioBlob } from './soundboardStore';

type SinkAudioElement = HTMLAudioElement & {
  setSinkId?: (sinkId: string) => Promise<void>;
};

interface ActiveVoice {
  padId: string;
  source: AudioBufferSourceNode;
  padGain: GainNode;
  route: SoundboardRoute;
}

export interface BusLevels {
  game: number;
  discord: number;
  monitor: number;
  mic: number;
}

function clamp(v: number, lo: number, hi: number): number {
  return Math.max(lo, Math.min(hi, v));
}

async function renderPresetBuffer(
  sampleRate: number,
  presetId: string
): Promise<AudioBuffer> {
  const durations: Record<string, number> = {
    airhorn: 0.9,
    boom: 0.85,
    rimshot: 1.1,
    fanfare: 1.45,
    sad: 1.65,
    ping: 0.45,
    laser: 0.5,
    subdrop: 1.0,
  };
  const dur = durations[presetId] ?? 0.8;
  const offline = new OfflineAudioContext(1, Math.ceil(sampleRate * dur), sampleRate);

  const playTone = (
    type: OscillatorType,
    freqStart: number,
    freqEnd: number,
    start: number,
    len: number,
    peak: number
  ) => {
    const osc = offline.createOscillator();
    const g = offline.createGain();
    osc.type = type;
    osc.frequency.setValueAtTime(freqStart, start);
    if (freqEnd !== freqStart) {
      osc.frequency.exponentialRampToValueAtTime(Math.max(20, freqEnd), start + len);
    }
    g.gain.setValueAtTime(0.0001, start);
    g.gain.linearRampToValueAtTime(peak, start + Math.min(0.02, len * 0.2));
    g.gain.exponentialRampToValueAtTime(0.0001, start + len);
    osc.connect(g);
    g.connect(offline.destination);
    osc.start(start);
    osc.stop(start + len + 0.01);
  };

  const playNoise = (start: number, len: number, hpFreq: number, peak: number) => {
    const bufLen = Math.max(1, Math.floor(sampleRate * len));
    const noiseBuf = offline.createBuffer(1, bufLen, sampleRate);
    const data = noiseBuf.getChannelData(0);
    for (let i = 0; i < bufLen; i += 1) {
      data[i] = Math.random() * 2 - 1;
    }
    const src = offline.createBufferSource();
    src.buffer = noiseBuf;
    const filter = offline.createBiquadFilter();
    filter.type = 'highpass';
    filter.frequency.value = hpFreq;
    const g = offline.createGain();
    g.gain.setValueAtTime(peak, start);
    g.gain.exponentialRampToValueAtTime(0.0001, start + len);
    src.connect(filter);
    filter.connect(g);
    g.connect(offline.destination);
    src.start(start);
    src.stop(start + len);
  };

  switch (presetId) {
    case 'airhorn': {
      // Classic triple-stutter stadium horn chord
      const notes = [
        [0, 0.14],
        [0.16, 0.14],
        [0.32, 0.55],
      ];
      for (const [st, ln] of notes) {
        playTone('sawtooth', 466.16, 462, st, ln, 0.28);
        playTone('sawtooth', 587.33, 582, st, ln, 0.24);
        playTone('sawtooth', 698.46, 692, st, ln, 0.2);
      }
      break;
    }
    case 'boom': {
      playTone('sine', 155, 36, 0, 0.78, 0.85);
      playTone('triangle', 95, 32, 0, 0.55, 0.45);
      playNoise(0, 0.09, 250, 0.22);
      break;
    }
    case 'rimshot': {
      playTone('triangle', 220, 140, 0, 0.12, 0.55);
      playNoise(0, 0.12, 1600, 0.4);
      playTone('triangle', 220, 140, 0.2, 0.12, 0.55);
      playNoise(0.2, 0.12, 1600, 0.4);
      playNoise(0.45, 0.55, 4200, 0.32);
      playTone('sine', 420, 380, 0.45, 0.15, 0.22);
      break;
    }
    case 'fanfare': {
      playTone('triangle', 523.25, 523.25, 0, 0.18, 0.32);
      playTone('triangle', 659.25, 659.25, 0.16, 0.18, 0.32);
      playTone('triangle', 783.99, 783.99, 0.32, 0.22, 0.34);
      playTone('sawtooth', 1046.5, 1046.5, 0.54, 0.82, 0.26);
      playTone('triangle', 523.25, 523.25, 0.54, 0.82, 0.24);
      break;
    }
    case 'sad': {
      playTone('sawtooth', 392, 370, 0, 0.34, 0.24);
      playTone('sawtooth', 369.99, 349, 0.38, 0.34, 0.24);
      playTone('sawtooth', 349.23, 330, 0.76, 0.34, 0.24);
      playTone('sawtooth', 329.63, 275, 1.14, 0.48, 0.26);
      break;
    }
    case 'ping': {
      playTone('sine', 1320, 1320, 0, 0.18, 0.36);
      playTone('sine', 1760, 1760, 0.08, 0.32, 0.32);
      break;
    }
    case 'laser': {
      playTone('sawtooth', 1480, 140, 0, 0.42, 0.35);
      playTone('sine', 960, 110, 0.02, 0.4, 0.3);
      break;
    }
    default: {
      playTone('sine', 110, 28, 0, 0.92, 0.8);
      playTone('sawtooth', 110, 42, 0, 0.4, 0.18);
      break;
    }
  }

  return offline.startRendering();
}

export class SoundboardEngine {
  private ctx: AudioContext | null = null;
  private masterGain: GainNode | null = null;
  private gameGain: GainNode | null = null;
  private discordGain: GainNode | null = null;
  private monitorGain: GainNode | null = null;

  private gameAnalyser: AnalyserNode | null = null;
  private discordAnalyser: AnalyserNode | null = null;
  private monitorAnalyser: AnalyserNode | null = null;
  private micAnalyser: AnalyserNode | null = null;

  private gameDest: MediaStreamAudioDestinationNode | null = null;
  private discordDest: MediaStreamAudioDestinationNode | null = null;
  private monitorDest: MediaStreamAudioDestinationNode | null = null;

  private gameAudioEl: SinkAudioElement | null = null;
  private discordAudioEl: SinkAudioElement | null = null;
  private monitorAudioEl: SinkAudioElement | null = null;

  private micStream: MediaStream | null = null;
  private micSource: MediaStreamAudioSourceNode | null = null;
  private micGainNode: GainNode | null = null;
  private activeMicDeviceId = '';

  private bufferCache = new Map<string, AudioBuffer>();
  private activeVoices: ActiveVoice[] = [];
  private meterBytes = new Uint8Array(128);
  private lastConfig: SoundboardConfig | null = null;
  private onVoicesChanged: ((ids: string[]) => void) | null = null;

  setVoicesListener(cb: ((ids: string[]) => void) | null): void {
    this.onVoicesChanged = cb;
  }

  getSupportsSinkSelection(): boolean {
    if (typeof document === 'undefined') return false;
    const probe = document.createElement('audio') as SinkAudioElement;
    return typeof probe.setSinkId === 'function';
  }

  async listDevices(): Promise<AudioDeviceOption[]> {
    if (typeof navigator === 'undefined' || !navigator.mediaDevices?.enumerateDevices) {
      return [];
    }
    try {
      const devices = await navigator.mediaDevices.enumerateDevices();
      const out: AudioDeviceOption[] = [];
      let inIdx = 1;
      let outIdx = 1;
      for (const dev of devices) {
        if (dev.kind === 'audioinput' || dev.kind === 'audiooutput') {
          const fallback =
            dev.kind === 'audioinput' ? `Mikrofon ${inIdx++}` : `Output Audio ${outIdx++}`;
          out.push({
            deviceId: dev.deviceId || 'default',
            label: dev.label || fallback,
            kind: dev.kind,
          });
        }
      }
      return out;
    } catch {
      return [];
    }
  }

  private async ensureContext(): Promise<AudioContext> {
    if (!this.ctx) {
      const ctx = new AudioContext();
      this.ctx = ctx;

      this.masterGain = ctx.createGain();
      this.gameGain = ctx.createGain();
      this.discordGain = ctx.createGain();
      this.monitorGain = ctx.createGain();

      this.gameAnalyser = ctx.createAnalyser();
      this.discordAnalyser = ctx.createAnalyser();
      this.monitorAnalyser = ctx.createAnalyser();
      this.micAnalyser = ctx.createAnalyser();
      this.gameAnalyser.fftSize = 256;
      this.discordAnalyser.fftSize = 256;
      this.monitorAnalyser.fftSize = 256;
      this.micAnalyser.fftSize = 256;

      this.gameDest = ctx.createMediaStreamDestination();
      this.discordDest = ctx.createMediaStreamDestination();
      this.monitorDest = ctx.createMediaStreamDestination();

      this.gameGain.connect(this.gameAnalyser);
      this.gameAnalyser.connect(this.gameDest);

      this.discordGain.connect(this.discordAnalyser);
      this.discordAnalyser.connect(this.discordDest);

      this.monitorGain.connect(this.monitorAnalyser);

      this.gameAudioEl = this.createSinkElement(this.gameDest.stream);
      this.discordAudioEl = this.createSinkElement(this.discordDest.stream);
      this.monitorAudioEl = this.createSinkElement(this.monitorDest.stream);
    }

    if (this.ctx.state === 'suspended') {
      await this.ctx.resume();
    }
    return this.ctx;
  }

  private createSinkElement(stream: MediaStream): SinkAudioElement {
    const el = document.createElement('audio') as SinkAudioElement;
    el.autoplay = true;
    el.srcObject = stream;
    el.muted = true;
    return el;
  }

  private async assignSink(el: SinkAudioElement | null, sinkId: string): Promise<void> {
    if (!el) return;
    if (el.setSinkId && sinkId) {
      try {
        await el.setSinkId(sinkId);
      } catch {
        // fallback to default output if selected sink is unavailable
      }
    }
    try {
      await el.play();
    } catch {
      // autoplay requires user gesture first; will start on pad trigger
    }
  }

  async syncConfig(cfg: SoundboardConfig): Promise<void> {
    this.lastConfig = cfg;
    if (!this.ctx) return;

    const now = this.ctx.currentTime;
    const master = clamp(cfg.masterVolume, 0, 150) / 100;
    const duckFactor =
      cfg.micDucking && this.activeVoices.length > 0 ? 0.55 : 1.0;

    if (this.masterGain) {
      this.masterGain.gain.setTargetAtTime(master, now, 0.02);
    }
    if (this.gameGain) {
      this.gameGain.gain.setTargetAtTime(
        (clamp(cfg.gameVolume, 0, 150) / 100) * master,
        now,
        0.02
      );
    }
    if (this.discordGain) {
      this.discordGain.gain.setTargetAtTime(
        (clamp(cfg.discordVolume, 0, 150) / 100) * master,
        now,
        0.02
      );
    }
    if (this.monitorGain) {
      const monVol = cfg.monitorLocal
        ? (clamp(cfg.monitorVolume, 0, 100) / 100) * master
        : 0;
      this.monitorGain.gain.setTargetAtTime(monVol, now, 0.02);
      this.monitorGain.disconnect();
      if (this.monitorAnalyser) {
        this.monitorGain.connect(this.monitorAnalyser);
        this.monitorAnalyser.disconnect();
        if (cfg.monitorSinkId === 'default' || !this.getSupportsSinkSelection()) {
          this.monitorAnalyser.connect(this.ctx.destination);
          if (this.monitorAudioEl) this.monitorAudioEl.muted = true;
        } else if (this.monitorDest) {
          this.monitorAnalyser.connect(this.monitorDest);
          if (this.monitorAudioEl) {
            this.monitorAudioEl.muted = !cfg.monitorLocal;
            await this.assignSink(this.monitorAudioEl, cfg.monitorSinkId);
          }
        }
      }
    }

    // Avoid playing 2-3 duplicate streams onto the default speaker when virtual cables aren't selected
    if (this.gameAudioEl) {
      const hasDedicatedGameSink = cfg.gameSinkId !== 'default';
      const allowFallbackDefault =
        !cfg.monitorLocal &&
        (cfg.globalRoute === 'game' || cfg.globalRoute === 'both');
      this.gameAudioEl.muted = !(hasDedicatedGameSink || allowFallbackDefault);
      await this.assignSink(this.gameAudioEl, cfg.gameSinkId);
    }

    if (this.discordAudioEl) {
      const hasDedicatedDiscordSink = cfg.discordSinkId !== 'default';
      const allowFallbackDefault =
        !cfg.monitorLocal &&
        (this.gameAudioEl?.muted ?? true) &&
        cfg.globalRoute === 'discord';
      this.discordAudioEl.muted = !(hasDedicatedDiscordSink || allowFallbackDefault);
      await this.assignSink(this.discordAudioEl, cfg.discordSinkId);
    }

    if (this.micGainNode) {
      this.micGainNode.gain.setTargetAtTime(
        (clamp(cfg.micGain, 0, 200) / 100) * duckFactor,
        now,
        0.03
      );
    }

    await this.syncMicPassthrough(cfg);
  }

  async syncMicPassthrough(cfg: SoundboardConfig): Promise<string | null> {
    if (!cfg.micPassthrough) {
      this.stopMicStream();
      return null;
    }

    if (this.micStream && this.activeMicDeviceId === cfg.micDeviceId) {
      return null;
    }

    this.stopMicStream();
    try {
      const ctx = await this.ensureContext();
      const constraints: MediaStreamConstraints = {
        audio:
          cfg.micDeviceId && cfg.micDeviceId !== 'default'
            ? {
                deviceId: { exact: cfg.micDeviceId },
                echoCancellation: true,
                noiseSuppression: true,
                autoGainControl: false,
              }
            : {
                echoCancellation: true,
                noiseSuppression: true,
                autoGainControl: false,
              },
      };
      const stream = await navigator.mediaDevices.getUserMedia(constraints);
      this.micStream = stream;
      this.activeMicDeviceId = cfg.micDeviceId;

      const source = ctx.createMediaStreamSource(stream);
      const gain = ctx.createGain();
      gain.gain.value = clamp(cfg.micGain, 0, 200) / 100;

      this.micSource = source;
      this.micGainNode = gain;

      source.connect(gain);
      if (this.micAnalyser) gain.connect(this.micAnalyser);
      if (this.gameGain) gain.connect(this.gameGain);
      if (this.discordGain) gain.connect(this.discordGain);
      return null;
    } catch {
      return 'Izin mikrofon ditolak atau perangkat input tidak tersedia.';
    }
  }

  private stopMicStream(): void {
    if (this.micSource) {
      try {
        this.micSource.disconnect();
      } catch {
        // ignore
      }
      this.micSource = null;
    }
    if (this.micGainNode) {
      try {
        this.micGainNode.disconnect();
      } catch {
        // ignore
      }
      this.micGainNode = null;
    }
    if (this.micStream) {
      for (const track of this.micStream.getTracks()) {
        track.stop();
      }
      this.micStream = null;
    }
    this.activeMicDeviceId = '';
  }

  private async getPadBuffer(pad: SoundPad): Promise<AudioBuffer | null> {
    const cacheKey = pad.kind === 'preset' ? `preset:${pad.presetId || pad.id}` : `custom:${pad.id}`;
    const cached = this.bufferCache.get(cacheKey);
    if (cached) return cached;

    const ctx = await this.ensureContext();
    if (pad.kind === 'preset') {
      const rendered = await renderPresetBuffer(ctx.sampleRate, pad.presetId || 'ping');
      this.bufferCache.set(cacheKey, rendered);
      return rendered;
    }

    const blob = await loadAudioBlob(pad.id);
    if (!blob) return null;
    const arr = await blob.arrayBuffer();
    const decoded = await ctx.decodeAudioData(arr);
    this.bufferCache.set(cacheKey, decoded);
    return decoded;
  }

  async decodeAudioFileDuration(blob: Blob): Promise<string> {
    const ctx = await this.ensureContext();
    const arr = await blob.arrayBuffer();
    const decoded = await ctx.decodeAudioData(arr);
    return `${decoded.duration.toFixed(1)}s`;
  }

  private notifyVoices(): void {
    if (this.onVoicesChanged) {
      const unique = Array.from(new Set(this.activeVoices.map((v) => v.padId)));
      this.onVoicesChanged(unique);
    }
    if (this.lastConfig) {
      const cfg = this.lastConfig;
      if (this.ctx && this.micGainNode) {
        const duckFactor = cfg.micDucking && this.activeVoices.length > 0 ? 0.55 : 1.0;
        this.micGainNode.gain.setTargetAtTime(
          (clamp(cfg.micGain, 0, 200) / 100) * duckFactor,
          this.ctx.currentTime,
          0.04
        );
      }
    }
  }

  async triggerPad(pad: SoundPad, cfg: SoundboardConfig): Promise<boolean> {
    const ctx = await this.ensureContext();
    await this.syncConfig(cfg);

    if (!cfg.overlapMode) {
      this.stopAll();
    }

    const buffer = await this.getPadBuffer(pad);
    if (!buffer) return false;

    const effectiveRoute: SoundboardRoute =
      pad.routeOverride === 'inherit' ? cfg.globalRoute : pad.routeOverride;

    const source = ctx.createBufferSource();
    source.buffer = buffer;
    source.loop = pad.loop;

    const padGain = ctx.createGain();
    padGain.gain.value = clamp(pad.volume, 0, 150) / 100;
    source.connect(padGain);

    if ((effectiveRoute === 'game' || effectiveRoute === 'both') && this.gameGain) {
      padGain.connect(this.gameGain);
    }
    if ((effectiveRoute === 'discord' || effectiveRoute === 'both') && this.discordGain) {
      padGain.connect(this.discordGain);
    }
    if (cfg.monitorLocal && this.monitorGain) {
      padGain.connect(this.monitorGain);
    }

    const voice: ActiveVoice = {
      padId: pad.id,
      source,
      padGain,
      route: effectiveRoute,
    };

    source.onended = () => {
      this.activeVoices = this.activeVoices.filter((v) => v !== voice);
      try {
        padGain.disconnect();
      } catch {
        // ignore
      }
      this.notifyVoices();
    };

    this.activeVoices.push(voice);
    this.notifyVoices();
    source.start();
    return true;
  }

  stopPad(padId: string): void {
    const targets = this.activeVoices.filter((v) => v.padId === padId);
    for (const v of targets) {
      try {
        v.source.stop();
      } catch {
        // ignore
      }
    }
  }

  stopAll(): void {
    const copy = [...this.activeVoices];
    for (const v of copy) {
      try {
        v.source.stop();
      } catch {
        // ignore
      }
    }
    this.activeVoices = [];
    this.notifyVoices();
  }

  evictCustomBuffer(padId: string): void {
    this.bufferCache.delete(`custom:${padId}`);
  }

  private sampleLevel(analyser: AnalyserNode | null): number {
    if (!analyser) return 0;
    analyser.getByteTimeDomainData(this.meterBytes);
    let peak = 0;
    for (let i = 0; i < this.meterBytes.length; i += 1) {
      const dev = Math.abs(this.meterBytes[i] - 128) / 128;
      if (dev > peak) peak = dev;
    }
    return Math.min(100, Math.round(peak * 145));
  }

  readLevels(): BusLevels {
    return {
      game: this.sampleLevel(this.gameAnalyser),
      discord: this.sampleLevel(this.discordAnalyser),
      monitor: this.sampleLevel(this.monitorAnalyser),
      mic: this.sampleLevel(this.micAnalyser),
    };
  }

  dispose(): void {
    this.stopAll();
    this.stopMicStream();
    if (this.ctx) {
      void this.ctx.close();
      this.ctx = null;
    }
  }
}

export const soundboardEngine = new SoundboardEngine();
