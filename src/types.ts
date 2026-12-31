export type TabId = 0 | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8;

export type ScenarioProfileId = 1 | 2 | 3; // 1 = Valorant, 2 = Kuliah, 3 = Santai

export interface DiskInfo {
  mount: string;
  total: number;
  available: number;
  removable: boolean;
}

export interface ProcessInfo {
  name: string;
  memory: number;
  cpu: number;
}

export interface RamModule {
  capacityBytes: number;
  speedMhz: number;
}

export interface GpuInfo {
  name: string;
  vramBytes: number;
}

export interface Snapshot {
  cpuUsage: number;
  cpuBrand: string;
  cpuCores: number;
  cpuThreads: number;
  memUsed: number;
  memTotal: number;
  memAvailable: number;
  disks: DiskInfo[];
  topProcesses: ProcessInfo[];
  allProcesses: ProcessInfo[];
  uptimeSecs: number;
  gpu: GpuInfo | null;
  ramModules: RamModule[];
  elevated: boolean;
  platform: string;
}

export interface AppConfig {
  tab: TabId;
  processesExpanded: boolean;
  minimizeToTray: boolean;
  autoUpdateCheck: boolean;
  autoBoost: boolean;
  boostNotify: boolean;
  boostCloseApps: string[];
  boostAutoStandby: boolean;
  boostCleanWebcache: boolean;
  boostCleanShader: boolean;
  profilesAuto: boolean;
  kuliahCloseApps: string[];
}

export interface CleanerCategoryDef {
  id: string;
  name: string;
  description: string;
  admin: boolean;
  defaultChecked: boolean;
  kind: 'files' | 'recycle_bin';
}

export interface ScannedFile {
  path: string;
  size: number;
}

export interface ScanResult {
  categoryId: string;
  totalBytes: number;
  fileCount: number;
  files: ScannedFile[];
}

export interface CleanReport {
  freedBytes: number;
  deletedFiles: number;
  skippedFiles: number;
  notes: string[];
}

export interface DiskAnalysis {
  root: string;
  totalBytes: number;
  fileCount: number;
  topFolders: { name: string; bytes: number; count: number }[];
  largestFiles: { path: string; size: number }[];
}

export interface InstalledApp {
  name: string;
  publisher: string;
  installLocation: string;
  sizeKb: number;
  protected: boolean;
}

export interface Remnant {
  kind: 'folder' | 'registry';
  label: string;
  sizeBytes: number;
}

export type StartupCategory = 'DisableOk' | 'Choice' | 'Keep';

export interface StartupEntry {
  key: string;
  name: string;
  command: string;
  sourceLabel: string;
  admin: boolean;
  enabled: boolean;
  category: StartupCategory;
}

export interface ServiceCandidate {
  name: string;
  displayName: string;
  state: string;
  ramMb: number;
  autoSafe: boolean;
}

export type AccelMode = 'natural' | 'synchronous' | 'classic' | 'power' | 'jump' | 'noaccel';

export interface AccelProfile {
  name: string;
  mode: AccelMode;
  gain: boolean;
  sensMult: number;
  yxRatio: number;
  rotation: number;
  dpi: number;
  poll: number;
  acceleration: number;
  decayRate: number;
  gamma: number;
  motivity: number;
  exponentClassic: number;
  scale: number;
  exponentPower: number;
  limit: number;
  syncSpeed: number;
  smooth: number;
  inputOffset: number;
  outputOffset: number;
  capX: number;
  capY: number;
  capMode: string;
  rangeX: number;
  rangeY: number;
  domainX: number;
  domainY: number;
  lut: [number, number][];
}

export interface AccelStore {
  active: string;
  rawAccelDir: string;
  autoSwitch: boolean;
  applyOnStart: boolean;
  valoSens: number;
  gameProfile: string;
  desktopProfile: string;
  profiles: AccelProfile[];
}

export interface VoiceStrip {
  label: string;
  isBus: boolean;
  idx: number;
  gain: number;
  mute: boolean;
  a1: boolean;
  b1: boolean;
}

export interface AppAudio {
  pid: number;
  name: string;
  volume: number;
  mute: boolean;
  bound: boolean;
  offsetFromMaster: number;
}

export interface KeyMapping {
  from: string;
  to: string;
  enabled: boolean;
}

export interface RemapProfile {
  enabled: boolean;
  copilotToCtrl: boolean;
  autoPauseValorant: boolean;
  simpleMappings: KeyMapping[];
  comboMappings: KeyMapping[];
}

export interface ReleaseInfo {
  tag_name: string;
  name: string;
  body?: string;
  html_url?: string;
  assets?: { name: string; browser_download_url: string }[];
}

export type SoundboardRoute = 'game' | 'discord' | 'both';
export type SoundPadRoute = 'inherit' | SoundboardRoute;

export interface SoundPad {
  id: string;
  name: string;
  category: string;
  hotkey: string;
  volume: number; // 0..150 (%)
  loop: boolean;
  routeOverride: SoundPadRoute;
  kind: 'preset' | 'custom';
  presetId?: string;
  durationLabel?: string;
}

export interface AudioDeviceOption {
  deviceId: string;
  label: string;
  kind: 'audioinput' | 'audiooutput';
}

export interface SoundboardConfig {
  globalRoute: SoundboardRoute;
  monitorLocal: boolean;
  masterVolume: number; // 0..150
  monitorVolume: number; // 0..100
  gameVolume: number; // 0..150
  discordVolume: number; // 0..150
  gameSinkId: string;
  discordSinkId: string;
  monitorSinkId: string;
  micPassthrough: boolean;
  micDeviceId: string;
  micGain: number; // 0..200
  micDucking: boolean;
  overlapMode: boolean;
  globalHotkeys: boolean;
  pads: SoundPad[];
}
