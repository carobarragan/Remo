const REACTIONS = [
  { label: "Llego volando", color: "#22c55e" },
  { label: "Muy copado", color: "#22c55e" },
  { label: "Me salvo", color: "#22c55e" },
  { label: "Todo perfecto", color: "#22c55e" },
  { label: "Tardo bastante", color: "#f59e0b" },
  { label: "No me gusto el trato", color: "#ef4444" },
  { label: "Podria mejorar", color: "#f59e0b" },
];

interface Props {
  selected: string[];
  onToggle: (label: string) => void;
}

export default function ReactionCards({ selected, onToggle }: Props) {
  return (
    <div className="reaction-cards">
      {REACTIONS.map((r) => (
        <button
          key={r.label}
          className={`reaction-card ${selected.includes(r.label) ? "reaction-card--active" : ""}`}
          style={{ "--card-color": r.color } as React.CSSProperties}
          onClick={() => onToggle(r.label)}
          type="button"
        >
          {r.label}
        </button>
      ))}
    </div>
  );
}
