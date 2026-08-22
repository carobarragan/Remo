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

  return (
    <div className="dr-page dr-delivery">
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
        <span className="dr-dot--green">●</span>
      </header>

      {!isTowing ? (
        <>
          <div className="dr-delivery-code-section">
            <h1 style={{ fontFamily: "var(--font-display)", fontSize: "1.375rem", margin: 0 }}>
              {t("dr.delivery.arrived")}
            </h1>
            <p style={{ color: "var(--ink-secondary)", fontSize: "0.875rem", margin: 0 }}>
              {dispatch?.assigned_unit_plate ?? ""} {t("dr.delivery.atLocation")}
            </p>
            <div className="dr-delivery-code">{code}</div>
            <p className="dr-delivery-code-hint">{t("dr.delivery.codeInstruction")}</p>
          </div>

          {dispatch?.assigned_operator_name && (
            <button className="dr-cta--secondary">
              {t("dr.delivery.call")} {dispatch.assigned_operator_name}
            </button>
          )}
        </>
      ) : (
        <>
          <h1 style={{ fontFamily: "var(--font-display)", fontSize: "1.375rem", margin: 0 }}>
            {t("dr.delivery.inTransit")}
          </h1>

          <div className="dr-delivery-transit">
            <div className="dr-delivery-transit-row">
              <span>{t("dr.delivery.loadedAt")}</span>
              <span>{new Date().toLocaleTimeString("es-AR", { hour: "2-digit", minute: "2-digit" })}</span>
            </div>
            <div className="dr-delivery-transit-row">
              <span>{t("dr.delivery.arrivalAt")}</span>
              <span>{t("dr.delivery.estimated")}</span>
            </div>
          </div>

          <div className="dr-progress">
            <div className="dr-progress__bar" style={{ width: "40%" }} />
          </div>
        </>
      )}
    </div>
  );
}
