interface RadioCardProps {
  title: string;
  description: string;
  selected: boolean;
  onClick: () => void;
}

export default function RadioCard({ title, description, selected, onClick }: RadioCardProps) {
  return (
    <button
      className={`to-radio-card${selected ? " to-radio-card--selected" : ""}`}
      onClick={onClick}
      type="button"
    >
      <div className="to-radio-card-content">
        <strong className="to-radio-card-title">{title}</strong>
        <span className="to-radio-card-desc">{description}</span>
      </div>
      {selected && <span className="to-radio-card-check">&#10003;</span>}
    </button>
  );
}
