interface EmptyStateProps {
  title: string;
  description: string;
  primaryLabel?: string;
  secondaryLabel?: string;
  onPrimary?: () => void;
  onSecondary?: () => void;
}

export default function EmptyState({ title, description, primaryLabel, secondaryLabel, onPrimary, onSecondary }: EmptyStateProps) {
  return (
    <div className="cs-empty">
      <div className="cs-empty-icon" />
      <h1 className="cs-empty-title">{title}</h1>
      <p className="cs-empty-desc">{description}</p>
      <div className="cs-empty-actions">
        {primaryLabel && <button className="cs-btn--primary" onClick={onPrimary}>{primaryLabel}</button>}
        {secondaryLabel && <button className="cs-btn--secondary" onClick={onSecondary}>{secondaryLabel}</button>}
      </div>
    </div>
  );
}
