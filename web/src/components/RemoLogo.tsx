interface RemoLogoProps {
  size?: number;
  className?: string;
}

/**
 * Remo isotipo — stylized tow truck with personality.
 * Rounded, chunky, friendly but professional. Faces right,
 * tow hook extends from the back (left) to drag the letters.
 *
 * viewBox: 0 0 88 56.
 */
export default function RemoLogo({
  size = 48,
  className = "",
}: RemoLogoProps) {
  const h = size;
  const w = h * (88 / 56);
  return (
    <div className={`remo-logo${className ? ` ${className}` : ""}`}>
      <svg
        width={w}
        height={h}
        viewBox="0 0 88 56"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-label="Remo"
        role="img"
      >
        {/* === Exhaust puff — tiny circles for motion/life === */}
        <circle cx="6" cy="22" r="2.5" fill="currentColor" opacity="0.15" />
        <circle cx="2" cy="19" r="1.8" fill="currentColor" opacity="0.1" />

        {/* === Flatbed — rounded, chunky === */}
        <path
          d="M 14,28 L 14,24 Q 14,21 17,21 L 53,21 Q 56,21 56,24 L 56,28 Z"
          fill="currentColor"
          opacity="0.85"
        />
        {/* Bed surface texture lines */}
        <line x1="20" y1="23" x2="20" y2="27" stroke="currentColor" strokeWidth="0.6" opacity="0.2" />
        <line x1="30" y1="23" x2="30" y2="27" stroke="currentColor" strokeWidth="0.6" opacity="0.2" />
        <line x1="40" y1="23" x2="40" y2="27" stroke="currentColor" strokeWidth="0.6" opacity="0.2" />
        <line x1="50" y1="23" x2="50" y2="27" stroke="currentColor" strokeWidth="0.6" opacity="0.2" />

        {/* Side rail — raised edges on flatbed */}
        <path
          d="M 15,21 L 15,18 Q 15,17 16,17 L 17,17"
          stroke="currentColor" strokeWidth="2" strokeLinecap="round" fill="none"
        />
        <path
          d="M 55,21 L 55,18 Q 55,17 54,17 L 53,17"
          stroke="currentColor" strokeWidth="2" strokeLinecap="round" fill="none"
        />

        {/* === Cab — rounded, big windshield, character === */}
        <path
          d="M 56,34 L 56,18 Q 56,14 60,14 L 62,14 L 68,8 Q 70,6 73,6 L 76,6 Q 80,6 80,10 L 80,34 Z"
          fill="currentColor"
        />
        {/* Windshield — big, angled, with highlight */}
        <path
          d="M 59,16 L 65,9 Q 66,8 68,8 L 74,8 Q 76,8 76,10 L 76,16 Q 76,17 75,17 L 60,17 Q 59,17 59,16 Z"
          fill="currentColor"
          opacity="0.6"
        />
        {/* Windshield glare */}
        <path
          d="M 62,10 L 66,10"
          stroke="currentColor"
          strokeWidth="1"
          strokeLinecap="round"
          opacity="0.3"
        />
        {/* Side window */}
        <rect x="58" y="19" width="6" height="5" rx="1.5" fill="currentColor" opacity="0.5" />
        {/* Door handle */}
        <line x1="66" y1="23" x2="69" y2="23" stroke="currentColor" strokeWidth="1.2" strokeLinecap="round" opacity="0.4" />

        {/* === Chassis — connects cab to bed, rounded === */}
        <path
          d="M 10,28 Q 8,28 8,30 L 8,34 Q 8,36 10,36 L 82,36 Q 84,36 84,34 L 84,30 Q 84,28 82,28 Z"
          fill="currentColor"
          opacity="0.7"
        />

        {/* === Tow arm — extends from rear, bold orange === */}
        <path
          d="M 14,30 L 6,30"
          stroke="#F5A623"
          strokeWidth="3"
          strokeLinecap="round"
        />
        {/* Hook — chunky J shape */}
        <path
          d="M 6,30 L 3,30 Q -1,30 -1,34 Q -1,37 2,37 L 4,37"
          stroke="#F5A623"
          strokeWidth="2.5"
          strokeLinecap="round"
          fill="none"
        />

        {/* === Wheels — chunky with hubcaps and tire treads === */}
        {/* Rear wheel */}
        <circle cx="24" cy="42" r="8.5" fill="currentColor" />
        <circle cx="24" cy="42" r="6" fill="currentColor" opacity="0.4" />
        <circle cx="24" cy="42" r="3" fill="currentColor" opacity="0.7" />
        <circle cx="24" cy="42" r="1.2" fill="#F5A623" />

        {/* Front wheel */}
        <circle cx="72" cy="42" r="8.5" fill="currentColor" />
        <circle cx="72" cy="42" r="6" fill="currentColor" opacity="0.4" />
        <circle cx="72" cy="42" r="3" fill="currentColor" opacity="0.7" />
        <circle cx="72" cy="42" r="1.2" fill="#F5A623" />

        {/* === Front details === */}
        {/* Bumper */}
        <path
          d="M 82,26 Q 86,26 86,30 L 86,33 Q 86,35 84,35"
          stroke="currentColor"
          strokeWidth="2.5"
          strokeLinecap="round"
          fill="none"
          opacity="0.6"
        />
        {/* Headlight */}
        <circle cx="84" cy="22" r="2.5" fill="#F5A623" opacity="0.9" />
        {/* Headlight beam hint */}
        <line x1="86" y1="22" x2="88" y2="21" stroke="#F5A623" strokeWidth="0.8" opacity="0.3" />

        {/* Tail light */}
        <rect x="9" y="29" width="2.5" height="4" rx="1" fill="#ef4444" opacity="0.8" />

        {/* === Ground shadow hint === */}
        <ellipse cx="48" cy="52" rx="30" ry="2" fill="currentColor" opacity="0.08" />
      </svg>
    </div>
  );
}
