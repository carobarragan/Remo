import { useState, useEffect } from "react";

interface CountdownTimerProps {
  expiresAt: string;
  ttl?: number;
  onExpire?: () => void;
  className?: string;
  format?: "seconds" | "mmss";
}

export default function CountdownTimer({ expiresAt, ttl: _ttl = 45, onExpire, className, format = "seconds" }: CountdownTimerProps) {
  const [remaining, setRemaining] = useState(() => secondsLeft(expiresAt));

  useEffect(() => {
    const id = setInterval(() => {
      const left = secondsLeft(expiresAt);
      setRemaining(left);
      if (left <= 0 && onExpire) onExpire();
    }, 1_000);
    return () => clearInterval(id);
  }, [expiresAt, onExpire]);

  const expired = remaining <= 0;
  const display = format === "mmss"
    ? `${String(Math.floor(remaining / 60)).padStart(2, "0")}:${String(remaining % 60).padStart(2, "0")}`
    : `${remaining}`;

  return (
    <span className={`to-timer${expired ? " to-timer--expired" : ""} ${className ?? ""}`}>
      {expired ? "0:00" : display}
    </span>
  );
}

function secondsLeft(expiresAt: string): number {
  const diff = new Date(expiresAt).getTime() - Date.now();
  return Math.max(0, Math.ceil(diff / 1_000));
}
