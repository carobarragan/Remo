interface PermissionWallProps {
  title: string;
  description: string;
  adminName?: string;
  viewLabel?: string;
  requestLabel?: string;
  onViewReadOnly?: () => void;
  onRequestAccess?: () => void;
}

export default function PermissionWall({ title, description, adminName, viewLabel, requestLabel, onViewReadOnly, onRequestAccess }: PermissionWallProps) {
  return (
    <div className="cs-wall">
      <div className="cs-wall-icon">&#128274;</div>
      <h1 className="cs-wall-title">{title}</h1>
      <p className="cs-wall-desc">{description}</p>
      <div className="cs-wall-actions">
        {onViewReadOnly && <button className="cs-btn--secondary" onClick={onViewReadOnly}>{viewLabel ?? "View"}</button>}
        {onRequestAccess && adminName && (
          <button className="cs-btn--outline" onClick={onRequestAccess}>
            {requestLabel ?? adminName}
          </button>
        )}
      </div>
    </div>
  );
}
