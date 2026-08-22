import { useEffect } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useDriver } from "../contexts/DriverContext";
import { fetchDispatch } from "../api";

export default function DriverDelivery() {
  const { t } = useLang();
  const { id } = useParams<{ id: string }>();
  const nav = useNavigate();
  const { dispatch, setDispatch } = useDriver();

  useEffect(() => {
    if (!id) return;
    const poll = setInterval(async () => {
      try {
        const updated = await fetchDispatch(id);
        setDispatch(updated);
        if (updated.status === "entered_shop" || updated.status === "exited_shop") {
          clearInterval(poll);
          nav(`/review/${id}`, { replace: true });
        }
      } catch { /* retry */ }
    }, 5000);
    return () => clearInterval(poll);
  }, [id]);

  const isTowing = dispatch?.status === "towing";
  const code = dispatch?.delivery_code ?? "----";
  const operatorName = dispatch?.assigned_operator_name ?? "el gruista";

  return (
    <div className="dr-page dr-delivery">
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
        <a href="tel:911" className="dr-sos">SOS</a>
      </header>

      {!isTowing ? (
        /* ── On-site: delivery code ── */
        <div className="dr-delivery-code-section">
          {/* Status */}
          <div className="dr-status">
            <span className="dr-status-dot dr-status-dot--orange" />
            {t("dr.delivery.arrived").toUpperCase()}
          </div>

          <h1 className="dr-delivery-title">
            {operatorName} {t("dr.delivery.atLocation")}
          </h1>

          {/* Code card */}
          <div className="dr-delivery-code-card">
            <span className="dr-delivery-code-label">CODIGO DE ENTREGA</span>
            <span className="dr-delivery-code">
              {code.split("").join(" ")}
            </span>
          </div>

          <p className="dr-delivery-code-hint">
            {t("dr.delivery.codeInstruction")}
          </p>

          {/* Actions */}
          <div className="dr-delivery-actions">
            <a href={`tel:+54911`} className="dr-cta--secondary">
              {t("dr.delivery.call")} {operatorName}
            </a>
            <a href="tel:911" className="dr-sos" style={{ display: "flex", alignItems: "center", justifyContent: "center", padding: "0.75rem" }}>
              SOS
            </a>
          </div>

          <button className="dr-cta">
            Confirmar carga
          </button>
        </div>
      ) : (
        /* ── Towing: in transit ── */
        <>
          <div className="dr-delivery-transit-header">
            {/* Status */}
            <div className="dr-status">
              <span className="dr-status-dot dr-status-dot--orange" />
              {t("dr.delivery.inTransit").toUpperCase()}
            </div>

            {/* Big KPI */}
            <div className="dr-delivery-eta">
              <span className="dr-kpi">18</span>
              <span className="dr-kpi-label">{t("dr.delivery.kmToShop")}</span>
            </div>
          </div>

          {/* Timeline */}
          <div className="dr-delivery-timeline">
            <div className="dr-delivery-timeline-item">
              <div className="dr-delivery-timeline-dot dr-delivery-timeline-dot--filled" />
              <span className="dr-delivery-timeline-title">
                {t("dr.delivery.loadedAt")} Ruta 2, km 47
              </span>
              <br />
              <span className="dr-delivery-timeline-time">14:31</span>
            </div>
            <div className="dr-delivery-timeline-item">
              <div className="dr-delivery-timeline-dot dr-delivery-timeline-dot--empty" />
              <span className="dr-delivery-timeline-title">
                {t("dr.delivery.arrivalAt")} Taller Sur
              </span>
              <br />
              <span className="dr-delivery-timeline-time">{t("dr.delivery.estimated")} 15:04</span>
            </div>
          </div>

          {/* Destination card */}
          <div className="dr-delivery-destination">
            <div className="dr-delivery-destination-icon">🏭</div>
            <div className="dr-delivery-destination-info">
              <span className="dr-delivery-destination-name">Taller Sur</span>
              <span className="dr-delivery-destination-detail">
                Av. Lastra 890 · Abierto hasta 19h
              </span>
            </div>
          </div>

          {/* Bottom actions */}
          <div className="dr-track-bottom" style={{ marginTop: "auto" }}>
            <button className="dr-track-bottom-btn" onClick={() => {}}>
              {t("dr.track.share")}
            </button>
            <button className="dr-track-bottom-btn" onClick={() => {}}>
              Chat
            </button>
          </div>
        </>
      )}
    </div>
  );
}
