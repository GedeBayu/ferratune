import express from 'express';
import type { Request, Response } from 'express';
import fs from 'node:fs';
import os from 'node:os';
import path from 'node:path';
import { execFile } from 'node:child_process';
import { promisify } from 'node:util';

const execFileAsync = promisify(execFile);

const PORT = Number(process.env.PORT || 3000);
const CURRENT_VERSION = '0.2.0-alpha.9';
const LOG_MAX_LINES = 50;

const logRing: string[] = ['FerraTune started'];

function appendLog(msg: string) {
  const clean = msg.replace(/\r?\n/g, ' ').trim();
  if (!clean) return;
  const time = new Date().toLocaleTimeString('id-ID', { hour12: false });
  logRing.push(`[${time}] ${clean}`);
  while (logRing.length > LOG_MAX_LINES) {
    logRing.shift();
  }
}

interface CpuSample {
  idle: number;
  total: number;
}

function readCpuSample(): CpuSample {
  const cpus = os.cpus();
  let idle = 0;
  let total = 0;
  for (const cpu of cpus) {
    idle += cpu.times.idle;
    total += cpu.times.user + cpu.times.nice + cpu.times.sys + cpu.times.irq + cpu.times.idle;
  }
  return { idle, total };
}

// Static hardware metadata computed once on startup
const STATIC_CPUS = os.cpus();
const STATIC_CPU_BRAND = STATIC_CPUS[0]?.model?.trim() || 'CPU';
const STATIC_CPU_THREADS = STATIC_CPUS.length || 1;
const STATIC_CPU_CORES = Math.max(1, Math.floor(STATIC_CPU_THREADS / 2) || STATIC_CPU_THREADS);
const STATIC_ELEVATED = typeof process.getuid === 'function' ? process.getuid() === 0 : false;
const STATIC_PLATFORM = `${os.type()} (${os.arch()})`;

let prevCpu = readCpuSample();

function computeCpuPercent(): number {
  const next = readCpuSample();
  const diffTotal = next.total - prevCpu.total;
  const diffIdle = next.idle - prevCpu.idle;
  prevCpu = next;
  if (diffTotal <= 0) return 0;
  return Math.max(0, Math.min(100, ((diffTotal - diffIdle) / diffTotal) * 100));
}

async function readDisks() {
  try {
    const { stdout } = await execFileAsync('df', ['-kP', '/'], { timeout: 2000 });
    const lines = stdout.trim().split('\n').slice(1);
    const disks = lines
      .map((line) => line.trim().split(/\s+/))
      .filter((cols) => cols.length >= 6)
      .map((cols) => {
        const total = Number(cols[1]) * 1024;
        const avail = Number(cols[3]) * 1024;
        const mount = cols[5];
        return {
          mount,
          total: Number.isFinite(total) ? total : 0,
          available: Number.isFinite(avail) ? avail : 0,
          removable: false,
        };
      })
      .filter((d) => d.total > 0);
    if (disks.length > 0) return disks;
  } catch {
    // fallback below
  }
  return [
    {
      mount: '/',
      total: 100 * 1024 * 1024 * 1024,
      available: 50 * 1024 * 1024 * 1024,
      removable: false,
    },
  ];
}

async function readProcesses() {
  try {
    const { stdout } = await execFileAsync('ps', ['-eo', 'comm,rss,%cpu', '--no-headers'], {
      timeout: 2000,
    });
    const byName = new Map<string, { name: string; memory: number; cpu: number }>();
    for (const raw of stdout.split('\n')) {
      const line = raw.trim();
      if (!line) continue;
      const parts = line.split(/\s+/);
      if (parts.length < 3) continue;
      const cpu = parseFloat(parts[parts.length - 1]) || 0;
      const rssKb = parseInt(parts[parts.length - 2], 10) || 0;
      const name = parts.slice(0, parts.length - 2).join(' ');
      const existing = byName.get(name) || { name, memory: 0, cpu: 0 };
      existing.memory += rssKb * 1024;
      existing.cpu += cpu;
      byName.set(name, existing);
    }
    const all = Array.from(byName.values()).sort((a, b) => b.memory - a.memory);
    return {
      topProcesses: all.slice(0, 10),
      allProcesses: all.slice(0, 60),
    };
  } catch {
    return { topProcesses: [], allProcesses: [] };
  }
}

async function readMemStats() {
  const total = os.totalmem();
  let available = os.freemem();
  try {
    const meminfo = await fs.promises.readFile('/proc/meminfo', 'utf-8');
    const match = meminfo.match(/^MemAvailable:\s+(\d+)\s+kB/m);
    if (match) {
      available = Number(match[1]) * 1024;
    }
  } catch {
    // fallback to os.freemem()
  }
  const used = Math.max(0, total - available);
  return { memTotal: total, memAvailable: available, memUsed: used };
}

interface CachedTelemetry {
  cpuUsage: number;
  cpuBrand: string;
  cpuCores: number;
  cpuThreads: number;
  memUsed: number;
  memTotal: number;
  memAvailable: number;
  disks: { mount: string; total: number; available: number; removable: boolean }[];
  topProcesses: { name: string; memory: number; cpu: number }[];
  allProcesses: { name: string; memory: number; cpu: number }[];
  uptimeSecs: number;
  gpu: null;
  ramModules: never[];
  elevated: boolean;
  platform: string;
}

let cachedTelemetry: CachedTelemetry | null = null;
let lastDiskProcTick = 0;
let cachedDisks: { mount: string; total: number; available: number; removable: boolean }[] = [];
let cachedProcs: {
  topProcesses: { name: string; memory: number; cpu: number }[];
  allProcesses: { name: string; memory: number; cpu: number }[];
} = { topProcesses: [], allProcesses: [] };
const sseClients = new Set<Response>();

async function collectTelemetryTick() {
  const cpuUsage = computeCpuPercent();
  const mem = await readMemStats();
  const now = Date.now();
  // Refresh slower process/disk lists every 2 seconds (matching system_info.rs)
  if (now - lastDiskProcTick >= 2000 || cachedDisks.length === 0) {
    lastDiskProcTick = now;
    const [disks, procs] = await Promise.all([readDisks(), readProcesses()]);
    cachedDisks = disks;
    cachedProcs = procs;
  }

  cachedTelemetry = {
    cpuUsage,
    cpuBrand: STATIC_CPU_BRAND,
    cpuCores: STATIC_CPU_CORES,
    cpuThreads: STATIC_CPU_THREADS,
    memUsed: mem.memUsed,
    memTotal: mem.memTotal,
    memAvailable: mem.memAvailable,
    disks: cachedDisks,
    topProcesses: cachedProcs.topProcesses,
    allProcesses: cachedProcs.allProcesses,
    uptimeSecs: Math.floor(os.uptime()),
    gpu: null,
    ramModules: [],
    elevated: STATIC_ELEVATED,
    platform: STATIC_PLATFORM,
  };

  if (sseClients.size > 0) {
    const payload = `data: ${JSON.stringify(cachedTelemetry)}\n\n`;
    for (const client of sseClients) {
      client.write(payload);
    }
  }
}

interface ScannedFile {
  path: string;
  size: number;
}

async function mapWithConcurrency<T, R>(
  items: T[],
  limit: number,
  fn: (item: T) => Promise<R>
): Promise<R[]> {
  const results: R[] = [];
  let idx = 0;
  async function worker() {
    while (idx < items.length) {
      const current = idx++;
      results[current] = await fn(items[current]);
    }
  }
  const workers = Array.from({ length: Math.min(limit, items.length) }, () => worker());
  await Promise.all(workers);
  return results;
}

async function scanTempDir(includeRecent: boolean, signal?: AbortSignal): Promise<ScannedFile[]> {
  const root = os.tmpdir();
  const out: ScannedFile[] = [];
  const cutoff = Date.now() - 24 * 3600 * 1000;

  async function walk(dir: string, depth: number) {
    if (signal?.aborted || depth > 3 || out.length >= 250) return;
    let entries: fs.Dirent[];
    try {
      entries = await fs.promises.readdir(dir, { withFileTypes: true });
    } catch {
      return;
    }

    const dirs: string[] = [];
    const files: string[] = [];
    for (const entry of entries) {
      if (entry.isSymbolicLink()) continue;
      const full = path.join(dir, entry.name);
      if (entry.isDirectory()) dirs.push(full);
      else if (entry.isFile()) files.push(full);
    }

    await mapWithConcurrency(files.slice(0, Math.max(0, 250 - out.length)), 8, async (full) => {
      if (signal?.aborted || out.length >= 250) return;
      try {
        const stat = await fs.promises.stat(full);
        if (includeRecent || stat.mtimeMs <= cutoff) {
          out.push({ path: full, size: stat.size });
        }
      } catch {
        // ignore unreadable files
      }
    });

    for (const sub of dirs) {
      if (signal?.aborted || out.length >= 250) break;
      await walk(sub, depth + 1);
    }
  }

  await walk(root, 0);
  return out;
}

function splitVersion(v: string): [number[], string[]] {
  const clean = v.trim().replace(/^v/, '');
  const dashIdx = clean.indexOf('-');
  const coreStr = dashIdx >= 0 ? clean.slice(0, dashIdx) : clean;
  const preStr = dashIdx >= 0 ? clean.slice(dashIdx + 1) : '';
  const core = coreStr.split('.').slice(0, 3).map((x) => parseInt(x, 10) || 0);
  while (core.length < 3) core.push(0);
  const pre = preStr ? preStr.split('.') : [];
  return [core, pre];
}

function compareVersions(a: string, b: string): number {
  const [coreA, preA] = splitVersion(a);
  const [coreB, preB] = splitVersion(b);
  for (let i = 0; i < 3; i++) {
    if (coreA[i] !== coreB[i]) return coreA[i] > coreB[i] ? 1 : -1;
  }
  if (preA.length === 0 && preB.length === 0) return 0;
  if (preA.length === 0) return 1;
  if (preB.length === 0) return -1;
  const len = Math.max(preA.length, preB.length);
  for (let i = 0; i < len; i++) {
    const x = preA[i] ?? '';
    const y = preB[i] ?? '';
    const nx = Number(x);
    const ny = Number(y);
    if (!Number.isNaN(nx) && !Number.isNaN(ny) && x !== '' && y !== '') {
      if (nx !== ny) return nx > ny ? 1 : -1;
    } else if (x !== y) {
      return x > y ? 1 : -1;
    }
  }
  return 0;
}

interface ReleasePayload {
  tag_name: string;
  name: string;
  body?: string;
  html_url?: string;
  assets?: Array<{ name: string; browser_download_url: string }>;
}

let updateCache: {
  expiresAt: number;
  payload: { available: boolean; status: string; release: ReleasePayload | null };
} | null = null;

async function checkReleasesViaAtom(): Promise<ReleasePayload | null> {
  const resp = await fetch('https://github.com/GedeBayu/ferratune/releases.atom', {
    headers: { 'User-Agent': 'FerraTune' },
  });
  if (!resp.ok) throw new Error(`Atom HTTP ${resp.status}`);
  const xml = await resp.text();
  let newest: ReleasePayload | null = null;
  const matches = xml.matchAll(/\/releases\/tag\/([A-Za-z0-9._-]+)/g);
  for (const m of matches) {
    const tag = m[1];
    const ver = tag.replace(/^v/, '');
    if (compareVersions(ver, CURRENT_VERSION) > 0) {
      if (!newest || compareVersions(ver, newest.tag_name.replace(/^v/, '')) > 0) {
        newest = {
          tag_name: tag,
          name: `FerraTune ${tag}`,
          html_url: `https://github.com/GedeBayu/ferratune/releases/tag/${tag}`,
          assets: [
            {
              name: 'FerraTune.exe',
              browser_download_url: `https://github.com/GedeBayu/ferratune/releases/download/${tag}/FerraTune.exe`,
            },
          ],
        };
      }
    }
  }
  return newest;
}

async function main() {
  await collectTelemetryTick();
  setInterval(() => {
    void collectTelemetryTick();
  }, 1250);

  const app = express();
  app.use(express.json());

  app.use('/assets', express.static(path.resolve('assets'), { maxAge: '1h' }));

  app.get('/api/telemetry', async (_req: Request, res: Response) => {
    res.setHeader('Cache-Control', 'no-store');
    if (!cachedTelemetry) await collectTelemetryTick();
    res.json(cachedTelemetry);
  });

  app.get('/api/telemetry/stream', async (req: Request, res: Response) => {
    res.setHeader('Content-Type', 'text/event-stream');
    res.setHeader('Cache-Control', 'no-cache, no-transform');
    res.setHeader('Connection', 'keep-alive');
    res.flushHeaders?.();

    if (!cachedTelemetry) await collectTelemetryTick();
    if (cachedTelemetry) {
      res.write(`data: ${JSON.stringify(cachedTelemetry)}\n\n`);
    }
    sseClients.add(res);
    req.on('close', () => {
      sseClients.delete(res);
    });
  });

  app.get('/api/cleaner/scan', async (req: Request, res: Response) => {
    const controller = new AbortController();
    req.on('close', () => controller.abort());
    const includeRecent = req.query.includeRecent === '1';
    const tempFiles = await scanTempDir(includeRecent, controller.signal);
    if (controller.signal.aborted) return;

    const tempBytes = tempFiles.reduce((acc, f) => acc + f.size, 0);
    const scans: Record<
      string,
      { categoryId: string; totalBytes: number; fileCount: number; files: ScannedFile[] }
    > = {
      user_temp: {
        categoryId: 'user_temp',
        totalBytes: tempBytes,
        fileCount: tempFiles.length,
        files: tempFiles,
      },
      thumbnail_cache: { categoryId: 'thumbnail_cache', totalBytes: 0, fileCount: 0, files: [] },
      shader_cache: { categoryId: 'shader_cache', totalBytes: 0, fileCount: 0, files: [] },
      user_crash: { categoryId: 'user_crash', totalBytes: 0, fileCount: 0, files: [] },
      recycle_bin: { categoryId: 'recycle_bin', totalBytes: 0, fileCount: 0, files: [] },
      browser_cache: { categoryId: 'browser_cache', totalBytes: 0, fileCount: 0, files: [] },
      app_cache: { categoryId: 'app_cache', totalBytes: 0, fileCount: 0, files: [] },
      windows_temp: { categoryId: 'windows_temp', totalBytes: 0, fileCount: 0, files: [] },
      windows_update_cache: {
        categoryId: 'windows_update_cache',
        totalBytes: 0,
        fileCount: 0,
        files: [],
      },
      system_crash: { categoryId: 'system_crash', totalBytes: 0, fileCount: 0, files: [] },
    };

    appendLog(`Cleaner scan selesai (${tempFiles.length} berkas temp ditemukan).`);
    res.json({ scans });
  });

  app.post('/api/cleaner/clean', async (req: Request, res: Response) => {
    const categories = Array.isArray(req.body?.categories)
      ? (req.body.categories as string[])
      : [];
    const files = Array.isArray(req.body?.files) ? (req.body.files as ScannedFile[]) : [];
    const tmpRoot = await fs.promises.realpath(os.tmpdir());

    let freedBytes = 0;
    let deletedFiles = 0;
    let skippedFiles = 0;
    const notes: string[] = [];

    if (categories.includes('user_temp')) {
      await mapWithConcurrency(files, 8, async (item) => {
        if (!item?.path || typeof item.path !== 'string') return;
        try {
          const resolved = await fs.promises.realpath(item.path);
          if (!resolved.startsWith(tmpRoot + path.sep) || resolved === tmpRoot) {
            skippedFiles += 1;
            return;
          }
          const base = path.basename(resolved);
          if (base.startsWith('tsx-') || base.startsWith('v8-') || base.endsWith('.sock')) {
            skippedFiles += 1;
            return;
          }
          await fs.promises.unlink(resolved);
          freedBytes += Number(item.size) || 0;
          deletedFiles += 1;
        } catch {
          skippedFiles += 1;
        }
      });
    }

    const winOnly = categories.filter((c) => c !== 'user_temp');
    if (winOnly.length > 0) {
      notes.push(
        `Kategori Windows (${winOnly.join(', ')}) dilewati di mode pratinjau web Linux.`
      );
    }

    appendLog(
      `Cleaner: freed ${freedBytes} bytes, ${deletedFiles} deleted, ${skippedFiles} skipped`
    );
    res.json({ freedBytes, deletedFiles, skippedFiles, notes });
  });

  app.get('/api/disk/analyze', async (req: Request, res: Response) => {
    const controller = new AbortController();
    req.on('close', () => controller.abort());

    const targetParam = typeof req.query.root === 'string' ? req.query.root : '/';
    const safeRoot = targetParam === '/' ? path.resolve('.') : path.resolve(os.tmpdir());
    const folderTotals = new Map<string, { bytes: number; count: number }>();
    const largestFiles: { path: string; size: number }[] = [];
    let fileCount = 0;
    let totalBytes = 0;

    async function walk(dir: string, topName: string | null, depth: number) {
      if (controller.signal.aborted || depth > 4 || fileCount > 4000) return;
      let entries: fs.Dirent[];
      try {
        entries = await fs.promises.readdir(dir, { withFileTypes: true });
      } catch {
        return;
      }

      const dirs: { full: string; bucket: string }[] = [];
      const files: { full: string; bucket: string }[] = [];

      for (const entry of entries) {
        if (entry.isSymbolicLink() || entry.name === 'node_modules' || entry.name === '.git') {
          continue;
        }
        const full = path.join(dir, entry.name);
        const bucket = topName ?? entry.name;
        if (entry.isDirectory()) dirs.push({ full, bucket });
        else if (entry.isFile()) files.push({ full, bucket });
      }

      await mapWithConcurrency(files, 12, async ({ full, bucket }) => {
        if (controller.signal.aborted || fileCount > 4000) return;
        try {
          const st = await fs.promises.stat(full);
          fileCount += 1;
          totalBytes += st.size;
          const prev = folderTotals.get(bucket) || { bytes: 0, count: 0 };
          prev.bytes += st.size;
          prev.count += 1;
          folderTotals.set(bucket, prev);
          largestFiles.push({ path: full, size: st.size });
        } catch {
          // skip
        }
      });

      for (const sub of dirs) {
        if (controller.signal.aborted || fileCount > 4000) break;
        await walk(sub.full, sub.bucket, depth + 1);
      }
    }

    await walk(safeRoot, null, 0);
    if (controller.signal.aborted) return;

    const topFolders = Array.from(folderTotals.entries())
      .map(([name, info]) => ({ name, bytes: info.bytes, count: info.count }))
      .sort((a, b) => b.bytes - a.bytes)
      .slice(0, 10);
    largestFiles.sort((a, b) => b.size - a.size);

    res.json({
      root: targetParam,
      totalBytes,
      fileCount,
      topFolders,
      largestFiles: largestFiles.slice(0, 20),
    });
  });

  app.get('/api/updater/check', async (req: Request, res: Response) => {
    const force = req.query.force === '1';
    if (!force && updateCache && Date.now() < updateCache.expiresAt) {
      return res.json(updateCache.payload);
    }

    try {
      const resp = await fetch(
        'https://api.github.com/repos/GedeBayu/ferratune/releases?per_page=10',
        {
          headers: {
            'User-Agent': 'FerraTune',
            Accept: 'application/vnd.github+json',
          },
        }
      );
      if (resp.ok) {
        const releases = (await resp.json()) as ReleasePayload[];
        let newest: ReleasePayload | null = null;
        for (const rel of releases) {
          const ver = rel.tag_name.replace(/^v/, '');
          if (compareVersions(ver, CURRENT_VERSION) > 0) {
            if (!newest || compareVersions(ver, newest.tag_name.replace(/^v/, '')) > 0) {
              newest = rel;
            }
          }
        }
        const payload = newest
          ? { available: true, status: 'Pembaruan tersedia.', release: newest }
          : { available: false, status: 'Sudah versi terbaru.', release: null };
        updateCache = { expiresAt: Date.now() + 5 * 60_000, payload };
        return res.json(payload);
      }
      // Fallback to Atom feed on API rate-limit (403/429)
      const atomNewest = await checkReleasesViaAtom();
      const payload = atomNewest
        ? { available: true, status: 'Pembaruan tersedia.', release: atomNewest }
        : { available: false, status: 'Sudah versi terbaru.', release: null };
      updateCache = { expiresAt: Date.now() + 5 * 60_000, payload };
      return res.json(payload);
    } catch {
      try {
        const atomNewest = await checkReleasesViaAtom();
        const payload = atomNewest
          ? { available: true, status: 'Pembaruan tersedia.', release: atomNewest }
          : { available: false, status: 'Sudah versi terbaru.', release: null };
        updateCache = { expiresAt: Date.now() + 5 * 60_000, payload };
        return res.json(payload);
      } catch (err) {
        const msg = err instanceof Error ? err.message : String(err);
        return res.status(502).json({
          available: false,
          status: `Gagal memeriksa pembaruan: ${msg}`,
          release: null,
        });
      }
    }
  });

  app.get('/api/log', (_req: Request, res: Response) => {
    res.json({ lines: logRing, text: logRing.join('\n') });
  });

  app.post('/api/log', (req: Request, res: Response) => {
    const message = typeof req.body?.message === 'string' ? req.body.message : '';
    appendLog(message);
    res.json({ ok: true });
  });

  app.delete('/api/log', (_req: Request, res: Response) => {
    logRing.length = 0;
    res.json({ ok: true });
  });

  if (process.env.NODE_ENV !== 'production') {
    const { createServer: createViteServer } = await import('vite');
    const vite = await createViteServer({
      server: { middlewareMode: true },
      appType: 'spa',
    });
    app.use(vite.middlewares);
  } else {
    const distDir = path.resolve('dist');
    app.use(express.static(distDir, { maxAge: '1d' }));
    app.get('*', (_req: Request, res: Response) => {
      res.sendFile(path.join(distDir, 'index.html'));
    });
  }

  app.listen(PORT, '0.0.0.0', () => {
    console.log(`FerraTune listening on http://0.0.0.0:${PORT}`);
  });
}

main().catch((err) => {
  console.error('Fatal startup error:', err);
  process.exit(1);
});
