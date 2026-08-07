interface ServiceRequest {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  incident_lat: number;
  incident_lon: number;
  summary?: string;
}

interface Props {
  fields: Record<string, string | null>;
  request: ServiceRequest | null;
  onConfirm: () => void;
  confirming?: boolean;
}

const FIELD_LABELS: Record<string, string> = {
  plate: "Patente",
  class: "Tipo",
  fuel: "Combustible",
  drivetrain: "Tracción",
  transmission: "Transmisión",
  low_clearance: "Bajo perfil",
  location: "Ubicación",
  summary: "Problema",
  address: "Dirección",
};

export default function IntakeCard({ fields, request, onConfirm, confirming }: Props) {
  const entries = Object.entries(fields).filter(([, v]) => v !== null);

  if (entries.length === 0) return null;

  return (
    <div className="intake-card">
      <div className="intake-card__fields">
        {entries.map(([key, value]) => (
          <div key={key} className="intake-card__field intake-card__field--fade-in">
            <span className="intake-card__check">&#10003;</span>
            <span className="intake-card__label">{FIELD_LABELS[key] || key}</span>
            <span className="intake-card__value">{value}</span>
          </div>
        ))}
      </div>
      {request && (
        <button
          className="intake-card__confirm"
          onClick={onConfirm}
          disabled={confirming}
        >
          {confirming ? "Despachando..." : "Confirmar despacho"}
        </button>
      )}
    </div>
  );
}
