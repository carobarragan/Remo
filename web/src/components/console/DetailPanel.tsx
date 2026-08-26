import { useEffect, useCallback } from "react";

interface DetailPanelProps {
  title: string;
  badge?: string;
  children: React.ReactNode;
  onClose: () => void;
}

export default function DetailPanel({ title, badge, children, onClose }: DetailPanelProps) {
  const handleKey = useCallback((e: KeyboardEvent) => {
    if (e.key === "Escape") onClose();
  }, [onClose]);

  useEffect(() => {
    document.addEventListener("keydown", handleKey);
    return () => document.removeEventListener("keydown", handleKey);
  }, [handleKey]);

  return (
    <aside className="cs-detail-panel">
      <div className="cs-detail-header">
        <span className="cs-detail-title">{title}</span>
        {badge && <span className="cs-detail-badge">{badge}</span>}
      </div>
      <div className="cs-detail-body">
        {children}
      </div>
    </aside>
  );
}
