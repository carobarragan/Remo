interface RemoLogoProps {
  size?: number;
  className?: string;
}

/**
 * Remo isotipo — a tow hook abstracted into a minimal geometric mark.
 * A curved hook shape that reads as both a tow hook and a stylized path,
 * with an accent dot at the tip (the destination / the catch point).
 *
 * viewBox: 0 0 64 64. Round caps for warmth.
 */
export default function RemoLogo({
  size = 48,
  className = "",
}: RemoLogoProps) {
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
        {/* Hook arm — sweeps from top-left down and curves right,
            like a tow hook or a route curving to destination */}
        <path
          d="M 14,10 L 14,36 C 14,50 28,56 40,56"
          stroke="currentColor"
          strokeWidth="5.5"
          strokeLinecap="round"
          strokeLinejoin="round"
          fill="none"
        />
        {/* Hook tip — curls up at the end, the actual hook catch */}
        <path
          d="M 40,56 C 50,56 54,48 54,40"
          stroke="#F5A623"
          strokeWidth="5.5"
          strokeLinecap="round"
          fill="none"
        />
        {/* Accent dot — the catch point / destination */}
        <circle cx="54" cy="34" r="4" fill="#F5A623" />
      </svg>
    </div>
  );
}
