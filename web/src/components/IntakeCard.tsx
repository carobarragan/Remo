import { motion, AnimatePresence } from "framer-motion";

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
  drivetrain: "Traccion",
  transmission: "Transmision",
  low_clearance: "Bajo perfil",
  location: "Ubicacion",
  summary: "Problema",
  address: "Direccion",
};

const fieldVariant = {
  hidden: { opacity: 0, x: -12 },
  visible: { opacity: 1, x: 0 },
};

export default function IntakeCard({ fields, request, onConfirm, confirming }: Props) {
  const entries = Object.entries(fields).filter(([, v]) => v !== null);

  if (entries.length === 0) return null;

  return (
    <motion.div
      className="intake-card"
      initial={{ opacity: 0, y: 16 }}
      animate={{ opacity: 1, y: 0 }}
      transition={{ duration: 0.35, ease: [0.16, 1, 0.3, 1] }}
    >
      <div className="intake-card__header">
        <span className="intake-card__title">Datos del vehiculo</span>
        <span className="intake-card__status">
          <span className="intake-card__status-dot" />
          {request ? "Completo" : "Recopilando"}
        </span>
      </div>

      <div className="intake-card__fields">
        <AnimatePresence>
          {entries.map(([key, value], i) => (
            <motion.div
              key={key}
              className="intake-card__field"
              variants={fieldVariant}
              initial="hidden"
              animate="visible"
              transition={{ duration: 0.3, delay: i * 0.06, ease: [0.16, 1, 0.3, 1] }}
            >
              <span className="intake-card__check">&#10003;</span>
              <span className="intake-card__label">{FIELD_LABELS[key] || key}</span>
              <span className="intake-card__value">{value}</span>
            </motion.div>
          ))}
        </AnimatePresence>
      </div>

      {request && (
        <motion.button
          className="intake-card__confirm"
          onClick={onConfirm}
          disabled={confirming}
          initial={{ opacity: 0 }}
          animate={{ opacity: 1 }}
          transition={{ delay: 0.2 }}
          whileTap={{ scale: 0.96 }}
        >
          {confirming ? "Despachando..." : "Confirmar despacho"}
        </motion.button>
      )}
    </motion.div>
  );
}
