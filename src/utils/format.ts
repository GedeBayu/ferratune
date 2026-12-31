export function fmtBytes(bytes: number): string {
  const GB = 1_073_741_824;
  const MB = 1_048_576;
  if (bytes >= GB) {
    return `${(bytes / GB).toFixed(1)} GB`;
  }
  if (bytes >= MB) {
    return `${Math.round(bytes / MB)} MB`;
  }
  return `${Math.round(bytes / 1024)} KB`;
}

export function fmtUptime(secs: number): string {
  const h = Math.floor(secs / 3600);
  const m = Math.floor((secs % 3600) / 60);
  if (h >= 24) {
    return `${Math.floor(h / 24)} hari ${h % 24} jam`;
  }
  return `${h} jam ${m} menit`;
}

export function pct(part: number, total: number): number {
  if (total <= 0) return 0;
  return (part / total) * 100;
}
