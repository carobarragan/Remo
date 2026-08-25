interface DocItem {
  name: string;
  status: "ok" | "reviewing" | "error";
  detail?: string;
  onAction?: () => void;
  actionLabel?: string;
}

interface DocumentChecklistProps {
  items: DocItem[];
}

export default function DocumentChecklist({ items }: DocumentChecklistProps) {
  return (
    <div className="to-doc-checklist">
      {items.map((item) => (
        <div key={item.name} className={`to-doc-item to-doc-item--${item.status}`}>
          <span className="to-doc-icon">
            {item.status === "ok" && <span className="to-doc-check">&#10003;</span>}
            {item.status === "reviewing" && <span className="to-doc-clock">&#9201;</span>}
            {item.status === "error" && <span className="to-doc-warn">&#9888;</span>}
          </span>
          <div className="to-doc-info">
            <span className="to-doc-name">{item.name}</span>
            {item.detail && <span className="to-doc-detail">{item.detail}</span>}
          </div>
          <div className="to-doc-right">
            {item.status === "ok" && <span className="to-doc-status to-doc-status--ok">OK</span>}
            {item.status === "reviewing" && <span className="to-doc-status to-doc-status--reviewing">REVISANDO</span>}
            {item.onAction && (
              <button className="to-doc-action" onClick={item.onAction}>
                {item.actionLabel ?? "Subir"}
              </button>
            )}
          </div>
        </div>
      ))}
    </div>
  );
}
