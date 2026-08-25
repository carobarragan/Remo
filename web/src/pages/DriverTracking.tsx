import { useState, useEffect } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useDriver } from "../contexts/DriverContext";
import { fetchDispatch } from "../api";

type Step = "assigned" | "on_route" | "on_site";

const STEPS: Step[] = ["assigned", "on_route", "on_site"];

function stepIndex(status: string): number {
  const idx = STEPS.indexOf(status as Step);
  return idx >= 0 ? idx : 0;
}

export default function DriverTracking() {
  const { t } = useLang();
  const { id } = useParams<{ id: string }>();
  const nav = useNavigate();
  const { dispatch, setDispatch } = useDriver();
  const [eta] = useState(12);

  useEffect(() => {
    if (!id) return;
    const poll = setInterval(async () => {
      try {
        const updated = await fetchDispatch(id);
        setDispatch(updated);
        const deliveryStatuses = ["on_site", "towing", "delivered", "entered_shop", "exited_shop"];
        if (deliveryStatuses.includes(updated.status)) {
          clearInterval(poll);
          nav(`/delivery/${id}`, { replace: true });
        }
      } catch { /* retry */ }
    }, 5000);
    return () => clearInterval(poll);
  }, [id]);

  const current = dispatch?.status ?? "assigned";
  const activeStep = stepIndex(current);
  const progressPct = ((activeStep + 1) / STEPS.length) * 100;

  const operatorName = dispatch?.assigned_operator_name ?? "Operador";
  const towType = dispatch?.assigned_unit_tow_type ?? "Plancha";
  const unitPlate = dispatch?.assigned_unit_plate ?? "";

  return (
    <div className="dr-page dr-track">
      {/* Header: ← CHAT | SOS */}
      <div className="dr-track-header">
        <button className="dr-track-back" onClick={() => nav(`/tracking/${id}/chat`)}>
          ← CHAT
        </button>
        <a href="tel:911" className="dr-sos">SOS</a>
      </div>

      {/* Map placeholder */}
      <div className="dr-track-map">
        MAPA EN VIVO
      </div>

      {/* Panel */}
      <div className="dr-track-panel">
        {/* Status: ● EN CAMINO */}
        <div className="dr-status">
          <span className="dr-status-dot dr-status-dot--green" />
          {t("dr.track.onRoute").toUpperCase()}
        </div>

        {/* Big ETA */}
        <div className="dr-track-eta">
          <span className="dr-kpi">{eta}</span>
          <span className="dr-kpi-label">{t("dr.track.eta")}</span>
        </div>

        <hr className="dr-track-divider" />

        {/* Progress bar + labels */}
        <div className="dr-track-progress">
          <div className="dr-track-progress-bar">
            <div className="dr-track-progress-fill" style={{ width: `${progressPct}%` }} />
          </div>
          <div className="dr-track-progress-labels">
            {STEPS.map((s, i) => (
              <span
                key={s}
                className={`dr-track-progress-label ${i <= activeStep ? "dr-track-progress-label--active" : ""}`}
              >
                {s === "assigned" ? t("dr.track.assigned").toUpperCase()
                  : s === "on_route" ? t("dr.track.onRoute").toUpperCase()
                  : t("dr.track.onSite").toUpperCase()}
              </span>
            ))}
          </div>
        </div>

        {/* Operator card */}
        <div className="dr-track-operator">
          <div className="dr-track-operator-avatar">👤</div>
          <div className="dr-track-operator-info">
            <span className="dr-track-operator-name">{operatorName}</span>
            <span className="dr-track-operator-detail">
              {towType.toUpperCase()} · {unitPlate}
            </span>
          </div>
          <div className="dr-track-operator-actions">
            <a href={`tel:+54911`} className="dr-track-operator-btn">📞</a>
            <button className="dr-track-operator-btn dr-track-operator-btn--filled">🔍</button>
          </div>
        </div>

        {/* Insurance card */}
        <div className="dr-track-insurance">
          <div className="dr-track-insurance-info">
            <span className="dr-track-insurance-title">La Caja cubre este viaje</span>
            <span className="dr-track-insurance-detail">Hasta 50 km. Excedente $ 1.900/km.</span>
          </div>
          <span className="dr-track-insurance-price">$ 0</span>
        </div>

        {/* Bottom action */}
        <button className="dr-cta--secondary" onClick={() => {}}>
          {t("dr.track.share")}
        </button>
      </div>
    </div>
  );
}
