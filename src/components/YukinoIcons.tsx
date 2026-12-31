import { memo, useMemo } from 'react';

export const SnowflakeIcon = memo(function SnowflakeIcon({
  size = 16,
  color = '#7FD4FF',
}: {
  size?: number;
  color?: string;
}) {
  const branches = useMemo(() => {
    const r = size * 0.42;
    const cx = size / 2;
    const cy = size / 2;
    return Array.from({ length: 6 }, (_, i) => {
      const a = (Math.PI * 2 * i) / 6;
      const dx = Math.cos(a);
      const dy = Math.sin(a);
      const tipX = cx + dx * r;
      const tipY = cy + dy * r;
      const baseX = cx + dx * r * 0.62;
      const baseY = cy + dy * r * 0.62;
      const b1X = baseX + Math.cos(a - 0.7) * r * 0.38;
      const b1Y = baseY + Math.sin(a - 0.7) * r * 0.38;
      const b2X = baseX + Math.cos(a + 0.7) * r * 0.38;
      const b2Y = baseY + Math.sin(a + 0.7) * r * 0.38;
      return (
        <g key={i}>
          <line x1={cx} y1={cy} x2={tipX} y2={tipY} stroke={color} strokeWidth={1.4} strokeLinecap="round" />
          <line x1={baseX} y1={baseY} x2={b1X} y2={b1Y} stroke={color} strokeWidth={1.3} strokeLinecap="round" />
          <line x1={baseX} y1={baseY} x2={b2X} y2={b2Y} stroke={color} strokeWidth={1.3} strokeLinecap="round" />
        </g>
      );
    });
  }, [size, color]);

  return (
    <svg width={size} height={size} viewBox={`0 0 ${size} ${size}`} aria-hidden="true">
      {branches}
    </svg>
  );
});

export const ModuleIcon = memo(function ModuleIcon({
  index,
  active,
}: {
  index: number;
  active: boolean;
}) {
  const color = active ? '#F5F9FF' : '#A9BCD6';
  switch (index) {
    case 0:
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <circle cx="0" cy="0" r="10" fill="none" stroke={color} strokeWidth="2" />
          <circle cx="0" cy="0" r="4.5" fill="none" stroke={color} strokeWidth="2" />
        </svg>
      );
    case 1:
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <polygon
            points="0,-11 3,-3 11,0 3,3 0,11 -3,3 -11,0 -3,-3"
            fill="none"
            stroke={color}
            strokeWidth="2"
            strokeLinejoin="round"
          />
        </svg>
      );
    case 2:
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <line x1="0" y1="-11" x2="0" y2="-2" stroke={color} strokeWidth="2" strokeLinecap="round" />
          <path
            d="M 5.5 -6.5 A 9 9 0 1 1 -5.5 -6.5"
            fill="none"
            stroke={color}
            strokeWidth="2"
            strokeLinecap="round"
          />
        </svg>
      );
    case 3:
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <polygon
            points="3,-12 -6,2 -1,2 -3,12 6,-2 1,-2"
            fill="none"
            stroke={color}
            strokeWidth="2"
            strokeLinejoin="round"
          />
        </svg>
      );
    case 4:
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <rect x="-7.5" y="-11" width="15" height="22" rx="7.5" fill="none" stroke={color} strokeWidth="2" />
          <line x1="0" y1="-11" x2="0" y2="-3" stroke={color} strokeWidth="2" />
        </svg>
      );
    case 5:
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <line x1="-8" y1="-8" x2="-8" y2="8" stroke={color} strokeWidth="3" strokeLinecap="round" />
          <line x1="0" y1="-11" x2="0" y2="11" stroke={color} strokeWidth="3" strokeLinecap="round" />
          <line x1="8" y1="-5" x2="8" y2="5" stroke={color} strokeWidth="3" strokeLinecap="round" />
        </svg>
      );
    case 6:
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <rect x="-12" y="-7.5" width="24" height="15" rx="4" fill="none" stroke={color} strokeWidth="2" />
          <circle cx="-7" cy="-2.5" r="1.6" fill={color} />
          <circle cx="0" cy="-2.5" r="1.6" fill={color} />
          <circle cx="7" cy="-2.5" r="1.6" fill={color} />
          <line x1="-6" y1="3.5" x2="6" y2="3.5" stroke={color} strokeWidth="2" strokeLinecap="round" />
        </svg>
      );
    case 8:
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <rect x="-10.5" y="-10.5" width="8.5" height="8.5" rx="2.2" fill="none" stroke={color} strokeWidth="2" />
          <rect x="2" y="-10.5" width="8.5" height="8.5" rx="2.2" fill="none" stroke={color} strokeWidth="2" />
          <rect x="-10.5" y="2" width="8.5" height="8.5" rx="2.2" fill="none" stroke={color} strokeWidth="2" />
          <polygon points="4,2.8 10,6.2 4,9.6" fill="none" stroke={color} strokeWidth="2" strokeLinejoin="round" />
        </svg>
      );
    default: {
      const teeth = Array.from({ length: 8 }, (_, i) => {
        const a = (i * Math.PI * 2) / 8;
        return (
          <line
            key={i}
            x1={Math.cos(a) * 8}
            y1={Math.sin(a) * 8}
            x2={Math.cos(a) * 11.5}
            y2={Math.sin(a) * 11.5}
            stroke={color}
            strokeWidth="2"
            strokeLinecap="round"
          />
        );
      });
      return (
        <svg width="24" height="24" viewBox="-14 -14 28 28" aria-hidden="true">
          <circle cx="0" cy="0" r="5" fill="none" stroke={color} strokeWidth="2" />
          {teeth}
        </svg>
      );
    }
  }
});

export const AreaGlowChart = memo(function AreaGlowChart({
  history,
  height = 56,
}: {
  history: number[];
  height?: number;
}) {
  const w = 300;
  const h = height;

  const { pts, areaPoints } = useMemo(() => {
    if (history.length < 2) return { pts: '', areaPoints: '' };
    const p = history
      .map((v, i) => {
        const x = (w * i) / (history.length - 1);
        const clamped = Math.max(0, Math.min(100, v));
        const y = h - (h * clamped) / 100;
        return `${x.toFixed(1)},${y.toFixed(1)}`;
      })
      .join(' ');
    return { pts: p, areaPoints: `0,${h} ${p} ${w},${h}` };
  }, [history, h]);

  if (history.length < 2) {
    return (
      <svg width="100%" height={height} viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none">
        {[1, 2, 3].map((i) => (
          <line
            key={i}
            x1={0}
            y1={(h * i) / 4}
            x2={w}
            y2={(h * i) / 4}
            stroke="rgba(127, 212, 255, 0.14)"
            strokeWidth="1"
          />
        ))}
      </svg>
    );
  }

  return (
    <svg width="100%" height={height} viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none">
      <defs>
        <linearGradient id="iceAreaGrad" x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor="#7FD4FF" stopOpacity="0.28" />
          <stop offset="100%" stopColor="#7FD4FF" stopOpacity="0.0" />
        </linearGradient>
      </defs>
      {[1, 2, 3].map((i) => (
        <line
          key={i}
          x1={0}
          y1={(h * i) / 4}
          x2={w}
          y2={(h * i) / 4}
          stroke="rgba(127, 212, 255, 0.14)"
          strokeWidth="1"
        />
      ))}
      <polygon points={areaPoints} fill="url(#iceAreaGrad)" />
      <polyline
        points={pts}
        fill="none"
        stroke="rgba(127, 212, 255, 0.28)"
        strokeWidth="5"
        strokeLinejoin="round"
      />
      <polyline
        points={pts}
        fill="none"
        stroke="#7FD4FF"
        strokeWidth="2"
        strokeLinejoin="round"
      />
    </svg>
  );
});

export const ArcReactorCore = memo(function ArcReactorCore({
  score,
  onClick,
}: {
  score: number;
  onClick: () => void;
}) {
  const color = score >= 80 ? '#7FD4FF' : score >= 55 ? '#FFD47F' : '#FF9E9E';
  const { outerTicks, innerDots } = useMemo(() => {
    const ticks = Array.from({ length: 36 }, (_, i) => {
      const a = (i * Math.PI * 2) / 36;
      const r1 = 78;
      const r2 = i % 3 === 0 ? 68 : 72;
      return (
        <line
          key={i}
          x1={Math.cos(a) * r1}
          y1={Math.sin(a) * r1}
          x2={Math.cos(a) * r2}
          y2={Math.sin(a) * r2}
          stroke={color}
          strokeOpacity="0.55"
          strokeWidth="2"
        />
      );
    });

    const dots = Array.from({ length: 24 }, (_, i) => {
      const a = (i * Math.PI * 2) / 24;
      return (
        <circle
          key={i}
          cx={Math.cos(a) * 60}
          cy={Math.sin(a) * 60}
          r="1.8"
          fill={color}
          fillOpacity="0.45"
        />
      );
    });

    return { outerTicks: ticks, innerDots: dots };
  }, [color]);

  return (
    <button
      type="button"
      onClick={onClick}
      title="Klik untuk rincian skor"
      style={{
        background: 'transparent',
        border: 'none',
        cursor: 'pointer',
        padding: 0,
      }}
    >
      <svg width="168" height="168" viewBox="-84 -84 168 168">
        <g>{outerTicks}</g>
        <g>{innerDots}</g>
        <circle cx="0" cy="0" r="52" fill="none" stroke={color} strokeOpacity="0.16" strokeWidth="7" />
        <circle cx="0" cy="0" r="52" fill="none" stroke={color} strokeWidth="2" />
        <text
          x="0"
          y="-4"
          textAnchor="middle"
          dominantBaseline="central"
          fill="#F5F9FF"
          fontSize="40"
          fontWeight="600"
        >
          {score}
        </text>
        <text
          x="0"
          y="25"
          textAnchor="middle"
          dominantBaseline="central"
          fill="#A9BCD6"
          fontSize="13"
        >
          / 100
        </text>
      </svg>
    </button>
  );
});
