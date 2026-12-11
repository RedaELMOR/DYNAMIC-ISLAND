interface Props {
  data: number[];
  color: string;
  id: string;
}

export function Sparkline({ data, color, id }: Props) {
  const points = data.length >= 2 ? data : [0, 0];
  const w = 160;
  const h = 24;
  const step = w / Math.max(1, points.length - 1);

  const coords = points.map((v, i) => {
    const x = i * step;
    const clamped = Math.max(0, Math.min(100, v));
    const y = h - (clamped / 100) * (h - 4) - 2;
    return `${x.toFixed(1)},${y.toFixed(1)}`;
  });

  const linePath = `M ${coords.join(" L ")}`;
  const areaPath = `${linePath} L ${w},${h} L 0,${h} Z`;

  return (
    <svg className="sparkline" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none">
      <defs>
        <linearGradient id={id} x1="0" y1="0" x2="0" y2="1">
          <stop offset="0%" stopColor={color} stopOpacity="0.32" />
          <stop offset="100%" stopColor={color} stopOpacity="0" />
        </linearGradient>
      </defs>
      <path d={areaPath} fill={`url(#${id})`} />
      <path
        d={linePath}
        fill="none"
        stroke={color}
        strokeWidth="1.6"
        strokeLinecap="round"
        strokeLinejoin="round"
      />
    </svg>
  );
}
