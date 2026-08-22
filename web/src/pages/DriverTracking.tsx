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
  const [eta] = useState(8);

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

  return (
    <div className="dr-page dr-track">
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
        <span className={`dr-dot--${current === "on_route" ? "orange" : "green"}`}>●</span>
      </header>

      <div className="dr-track-map">
        <div style={{ height: "100%", display: "flex", alignItems: "center", justifyContent: "center", color: "var(--muted)", fontSize: "0.813rem" }}>
          Mapa en vivo (Leaflet)
        </div>
      </div>

      <div className="dr-track-panel">
        <div className="dr-track-eta">
          <span className="dr-track-eta-number">{eta}</span>
          <span className="dr-track-eta-label">{t("dr.track.eta")}</span>
        </div>

        <div className="dr-progress">
          <div className="dr-progress__bar" style={{ width: `${progressPct}%` }} />
        </div>

        <div style={{ display: "flex", justifyContent: "space-between", fontSize: "0.75rem", color: "var(--ink-secondary)" }}>
          {STEPS.map((s, i) => (
            <span key={s} style={{ fontWeight: i <= activeStep ? 600 : 400, color: i <= activeStep ? "var(--accent-txt)" : undefined }}>
              {s === "assigned" ? t("dr.track.assigned") : s === "on_route" ? t("dr.track.onRoute") : t("dr.track.onSite")}
            </span>
          ))}
        </div>

        {dispatch && (
          <div className="dr-track-operator-card">
            <div style={{ flex: 1 }}>
              <strong>{dispatch.assigned_operator_name ?? dispatch.assigned_operator_email ?? "Operador"}</strong>
              <br />
              <span>{dispatch.assigned_unit_tow_type ?? "Plancha"} · {dispatch.assigned_unit_plate ?? ""}</span>
            </div>
          </div>
        )}

        <div className="dr-track-actions">
          <button className="dr-track-action-btn" onClick={() => nav(`/delivery/${id}`)}>
            {t("dr.track.share")}
          </button>
          <button className="dr-track-action-btn">
            {t("dr.track.chat")}
          </button>
        </div>
      </div>
    </div>
  );
}
