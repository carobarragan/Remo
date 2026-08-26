import { useMemo } from "react";
import { useLang } from "../i18n";
import { useTowOperator } from "../contexts/TowOperatorContext";
import DocumentChecklist from "../components/DocumentChecklist";

export default function TowLegajo() {
  const { t } = useLang();
  const { unit, history } = useTowOperator();

  const completed = useMemo(() => history.filter((h) => h.status === "exited_shop"), [history]);
  const totalServices = completed.length;
  const scored = completed.filter((h) => h.review_score != null);
  const avgRating = scored.length > 0
    ? (scored.reduce((sum, h) => sum + (h.review_score ?? 0), 0) / scored.length).toFixed(1)
    : "—";

  // Placeholder paper data — will come from GET /operator/profile
  const papers = [
    { name: t("to.proLicense"), status: "ok" as const, detail: "VENCE 03/2027" },
    { name: t("to.unitInsurance"), status: "ok" as const, detail: "VENCE 11/2026" },
    { name: t("to.vtv"), status: "error" as const, detail: "VENCE EN 9 DIAS", onAction: () => {}, actionLabel: t("to.upload") },
  ];

  return (
    <div className="to-page to-legajo">
      <div className="to-mono" style={{ marginBottom: 16 }}>{t("to.myLegajo")}</div>

      {/* Profile card */}
      <div className="to-legajo-profile">
        <div className="to-legajo-avatar" />
        <div>
          <h1 className="to-legajo-name">Martin Quiroga</h1>
          <div className="to-mono">GRUAS CHASCOMUS . {totalServices} SERVICIOS</div>
        </div>
      </div>

      {/* Stats */}
      <div className="to-stats">
        <div className="to-stat">
          <div className="to-stat-label">{t("to.rating")}</div>
          <div className="to-stat-value">{avgRating} <span style={{ color: "var(--accent-hi)", fontSize: 20 }}>★</span></div>
        </div>
        <div className="to-stat">
          <div className="to-stat-label">{t("to.avgArrival")}</div>
          <div className="to-stat-value" style={{ color: "var(--accent-hi)" }}>22 min</div>
        </div>
      </div>

      {/* Papers */}
      <div className="to-section-label" style={{ marginTop: 24 }}>{t("to.papers")}</div>
      <DocumentChecklist items={papers} />

      <div className="to-warning">{t("to.vtvWarning")}</div>

      {/* Unit card */}
      {unit && (
        <>
          <div className="to-section-label">{t("to.myUnit")}</div>
          <div className="to-card">
            <div className="to-legajo-unit">
              <div className="to-legajo-unit-img" />
              <div>
                <strong>{unit.tow_type} . {unit.plate}</strong>
                <div className="to-mono">HASTA 2.800 KG . CABRESTANTE</div>
              </div>
            </div>
          </div>
        </>
      )}

      <button className="to-cta--secondary" style={{ marginTop: 24 }}>
        {t("to.viewSettlements")}
      </button>
    </div>
  );
}
