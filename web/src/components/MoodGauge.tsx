interface Props {
  percentage: number; // 0-100, positive review %
}

export default function MoodGauge({ percentage }: Props) {
  const clamped = Math.max(0, Math.min(100, percentage));
  const color = clamped > 70 ? "#22c55e" : clamped >= 40 ? "#f59e0b" : "#ef4444";

  // SVG semicircle arc math
  // Center at (100, 100), radius 80, sweep from 180deg to 0deg (left to right)
  const cx = 100;
  const cy = 100;
  const r = 80;
  // Start angle: 180deg (left), end angle: 0deg (right) — clockwise = positive sweep
  // fraction of arc filled
  const startAngle = Math.PI; // 180deg in radians
  const endAngle = 0;
  const fillAngle = startAngle - (startAngle - endAngle) * (clamped / 100); // sweeping from left

  function polar(angle: number, radius = r) {
    return {
      x: cx + radius * Math.cos(angle),
      y: cy - radius * Math.sin(angle),
    };
  }

  const start = polar(startAngle);
  const end = polar(fillAngle);
  const largeArc = clamped > 50 ? 1 : 0;

  const trackStart = polar(startAngle);
  const trackEnd = polar(endAngle);

  return (
    <div className="mood-gauge">
      <svg viewBox="0 0 200 110" width="200" height="110">
        {/* Track */}
        <path
          d={`M ${trackStart.x} ${trackStart.y} A ${r} ${r} 0 0 1 ${trackEnd.x} ${trackEnd.y}`}
          fill="none"
          stroke="var(--line)"
          strokeWidth="14"
          strokeLinecap="round"
        />
        {/* Fill */}
        {clamped > 0 && (
          <path
            d={`M ${start.x} ${start.y} A ${r} ${r} 0 ${largeArc} 1 ${end.x} ${end.y}`}
            fill="none"
            stroke={color}
            strokeWidth="14"
            strokeLinecap="round"
          />
        )}
        {/* Percentage label */}
        <text
          x={cx}
          y={cy + 8}
          textAnchor="middle"
          fontSize="28"
          fontWeight="700"
          fill="var(--ink)"
        >
          {Math.round(clamped)}%
        </text>
      </svg>
    </div>
  );
}
