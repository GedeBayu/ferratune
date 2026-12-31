import type { AccelMode, AccelProfile, AccelStore } from '../types';

export function createDefaultProfile(
  overrides: Partial<AccelProfile> & { name?: string; mode?: AccelMode } = {}
): AccelProfile {
  return {
    name: 'Profil Baru',
    mode: 'natural',
    gain: true,
    sensMult: 1.0,
    yxRatio: 1.0,
    rotation: 0.0,
    dpi: 1600,
    poll: 1000,
    acceleration: 0.005,
    decayRate: 0.12,
    gamma: 1.0,
    motivity: 1.6,
    exponentClassic: 2.0,
    scale: 1.0,
    exponentPower: 0.05,
    limit: 1.5,
    syncSpeed: 5.0,
    smooth: 0.5,
    inputOffset: 5.0,
    outputOffset: 0.0,
    capX: 15.0,
    capY: 1.5,
    capMode: 'output',
    rangeX: 1.0,
    rangeY: 1.0,
    domainX: 1.0,
    domainY: 1.0,
    lut: [
      [0.0, 1.0],
      [30.0, 1.5],
    ],
    ...overrides,
  };
}

export function createDefaultAccelStore(): AccelStore {
  return {
    active: 'Valorant — Gede (Natural)',
    rawAccelDir: '',
    autoSwitch: false,
    applyOnStart: true,
    valoSens: 0.569,
    gameProfile: 'Valorant — Gede (Natural)',
    desktopProfile: 'Datar — Tanpa Accel',
    profiles: [
      createDefaultProfile({
        name: 'Valorant — Gede (Natural)',
        mode: 'natural',
        sensMult: 1.0,
        decayRate: 0.12,
        limit: 1.5,
        motivity: 1.6,
        inputOffset: 5.0,
      }),
      createDefaultProfile({
        name: 'Valorant — Lembut (Natural)',
        mode: 'natural',
        sensMult: 0.925,
        decayRate: 0.1,
        limit: 1.5,
        motivity: 1.35,
        inputOffset: 7.5,
      }),
      createDefaultProfile({
        name: 'Valorant — Synchronous',
        mode: 'synchronous',
        sensMult: 1.0,
        decayRate: 0.1,
        limit: 1.6,
        motivity: 1.5,
        inputOffset: 0.0,
      }),
      createDefaultProfile({
        name: 'Datar — Tanpa Accel',
        mode: 'noaccel',
        sensMult: 1.0,
        decayRate: 0.1,
        limit: 1.5,
        motivity: 1.5,
        inputOffset: 0.0,
      }),
    ],
  };
}

export function evalCurve(p: AccelProfile, x: number): number {
  const sens = p.sensMult === 0 ? 1.0 : p.sensMult;
  if (p.mode === 'noaccel') {
    return sens;
  }
  const u = Math.max(0, x - p.inputOffset);
  let mult = 1.0;
  switch (p.mode) {
    case 'natural': {
      const lim = Math.max(1.0, p.limit);
      const dec = Math.max(0.0001, p.decayRate);
      mult = 1.0 + (lim - 1.0) * (1.0 - Math.exp(-dec * u));
      break;
    }
    case 'synchronous': {
      const ss = Math.max(0.01, p.syncSpeed);
      const mot = Math.max(1.001, p.motivity);
      const gam = Math.max(0.01, p.gamma);
      const sm = Math.max(0.001, p.smooth);
      if (x <= 0.001) {
        mult = 1.0 / mot;
      } else {
        const logR = Math.log(x / ss);
        const t = Math.tanh((gam * logR) / Math.log(mot));
        const clamped = Math.max(0.25, Math.min(2.0, sm + 0.5));
        mult = Math.pow(mot, t / clamped);
      }
      break;
    }
    case 'classic': {
      const exp = Math.max(1.01, p.exponentClassic);
      mult = 1.0 + Math.pow(Math.max(0, p.acceleration * u), exp - 1.0);
      if (p.capMode === 'output' && p.capY > 0) {
        mult = Math.min(mult, p.capY);
      }
      break;
    }
    case 'power': {
      mult = u <= 0 ? 1.0 : Math.max(0.1, Math.pow(Math.max(0, p.scale * u), p.exponentPower));
      if (p.capMode === 'output' && p.capY > 0) {
        mult = Math.min(mult, p.capY);
      }
      break;
    }
    case 'jump': {
      const sm = Math.max(0.001, p.smooth);
      const capX = Math.max(0.1, p.capX);
      const k = 1.0 / (1.0 + Math.exp(-(x - capX) / Math.max(0.2, sm * 4.0)));
      mult = 1.0 + (p.capY - 1.0) * k;
      break;
    }
  }
  return Math.max(0.05, (mult + p.outputOffset) * sens);
}

export function buildRawAccelSettingsJson(p: AccelProfile): string {
  const mode = p.mode === 'synchronous' ? 'motivity' : p.mode;
  const accelBlock = {
    mode,
    'Gain / Velocity': p.gain,
    inputOffset: p.inputOffset,
    outputOffset: p.outputOffset,
    acceleration: p.acceleration,
    decayRate: p.decayRate,
    growthRate: p.gamma > 0 ? p.gamma : 1.0,
    gamma: p.gamma > 0 ? p.gamma : 1.0,
    motivity: p.motivity,
    exponentClassic: p.exponentClassic,
    scale: p.scale,
    exponentPower: p.exponentPower,
    limit: p.limit,
    midpoint: p.syncSpeed > 0 ? p.syncSpeed : 5.0,
    synchronousSpeed: p.syncSpeed > 0 ? p.syncSpeed : 5.0,
    syncSpeed: p.syncSpeed > 0 ? p.syncSpeed : 5.0,
    smooth: p.smooth,
    'Cap / Jump': { x: p.capX, y: p.capY },
    'Cap mode': p.capMode,
    data: [],
  };

  const profileObj = {
    name: 'default',
    "Whole/combined accel (set false for 'by component' mode)": true,
    lpNorm: 2.0,
    'Stretches domain for horizontal vs vertical inputs': { x: p.domainX, y: p.domainY },
    'Stretches accel range for horizontal vs vertical inputs': { x: p.rangeX, y: p.rangeY },
    'Whole or horizontal accel parameters': accelBlock,
    'Vertical accel parameters': accelBlock,
    'Sensitivity multiplier': p.sensMult,
    'Y/X sensitivity ratio (vertical sens multiplier)': p.yxRatio,
    'L/R sensitivity ratio (left sens multiplier)': 1.0,
    'U/D sensitivity ratio (up sens multiplier)': 1.0,
    'Degrees of rotation': p.rotation,
    'Degrees of angle snapping': 0.0,
    'Input Speed Cap': 0.0,
    'Stretches domain by these factors': { x: p.domainX, y: p.domainY },
    'Stretches accel range by these factors': { x: p.rangeX, y: p.rangeY },
    'Output DPI': p.dpi,
    'By Component': false,
    'Lock XY': true,
    Stretches: {
      Domain: { x: p.domainX, y: p.domainY },
      Range: { x: p.rangeX, y: p.rangeY },
    },
  };

  return JSON.stringify(
    {
      '### Generated by FerraTune RenAccel ###': '',
      version: '1.6.1',
      defaultDeviceConfig: {
        disable: false,
        'DPI (normalizes sens to 1000dpi and converts input speed unit: counts/ms -> in/s)':
          p.dpi,
        'Polling rate Hz (keep at 0 for automatic adjustment)': p.poll,
      },
      devices: [],
      profiles: [profileObj],
    },
    null,
    2
  );
}
