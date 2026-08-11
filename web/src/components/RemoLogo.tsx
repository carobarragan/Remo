interface RemoLogoProps {
  size?: number;
  showName?: boolean;
  className?: string;
}

/**
 * Remo isotipo — a hand-drawn-weight R built from three strokes:
 *   1. Stem: thick vertical, offset left, baseline to cap
 *   2. Bowl: cubic Bézier arc from stem top, curving out and back to mid-stem
 *   3. Leg: accent-colored diagonal kicking out from the bowl junction,
 *      slightly curved so it feels like a diverging road, not a ruler line
 *
 * viewBox: 0 0 64 64
 * All strokes use round caps/joins for warmth.
 */
export default function RemoLogo({
  size = 48,
  showName = false,
  className = "",
}: RemoLogoProps) {
  // Stroke weight scales with size so the R reads at all sizes
  const weight = 5.5;

  return (
    <div className={`remo-logo${className ? ` ${className}` : ""}`}>
      <svg
        width={size}
        height={size}
        viewBox="0 0 64 64"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-label="Remo"
        role="img"
      >
        {/*
          Stem — the backbone of the R.
          Runs from y=8 (cap height) to y=56 (baseline).
          x=16 places it decisively left-of-center.
        */}
        <line
          x1="16"
          y1="8"
          x2="16"
          y2="56"
          stroke="currentColor"
          strokeWidth={weight}
          strokeLinecap="round"
        />

        {/*
          Bowl — cubic Bézier from stem top (16,8) sweeping right and
          returning to the mid-stem junction (16,34).
          Control points:
            CP1 (48, 8)  — pulls the arc firmly rightward at the top
            CP2 (48,34)  — closes the curve back toward the junction
          This gives a full, round bowl with visible weight on the outer curve.
        */}
        <path
          d="M 16,8 C 48,8 48,34 16,34"
          stroke="currentColor"
          strokeWidth={weight}
          strokeLinecap="round"
          strokeLinejoin="round"
          fill="none"
        />

        {/*
          Leg — the accent diagonal, starting at the bowl junction (16,34)
          and kicking to the bottom-right (50,56).
          A slight cubic curve (control point at 28,38) gives it momentum —
          it starts close to vertical then accelerates outward, like a
          route diverging from a main road.
        */}
        <path
          d="M 16,34 C 24,36 36,44 50,56"
          stroke="#F5A623"
          strokeWidth={weight}
          strokeLinecap="round"
          strokeLinejoin="round"
          fill="none"
        />
      </svg>

      {showName && (
        <span className="remo-wordmark">REMO</span>
      )}
    </div>
  );
}
