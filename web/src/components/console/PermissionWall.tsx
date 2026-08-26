interface PermissionWallProps {
  title: string;
  description: string;
  adminName?: string;
  onViewReadOnly?: () => void;
  onRequestAccess?: () => void;
}

export default function PermissionWall({ title, description, adminName, onViewReadOnly, onRequestAccess }: PermissionWallProps) {
  return (
    <div className="cs-wall">
      <div className="cs-wall-icon">&#128274;</div>
      <h1 className="cs-wall-title">{title}</h1>
      <p className="cs-wall-desc">{description}</p>
      <div className="cs-wall-actions">
        {onViewReadOnly && <button className="cs-btn--secondary" onClick={onViewReadOnly}>Ver sin editar</button>}
        {onRequestAccess && adminName && (
          <button className="cs-btn--outline" onClick={onRequestAccess}>
            Pedir acceso a {adminName}
          </button>
        )}
      </div>
    </div>
  );
}
