import { useState, useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useDriver } from "../contexts/DriverContext";
import {
  fetchOffersStatus, fetchDispatch, transitionDispatch,
  type OfferStatusResponse,
} from "../api";

export default function DriverSearch() {
  const { t } = useLang();
  const nav = useNavigate();
  const { dispatch, setDispatch } = useDriver();

  const [operators, setOperators] = useState<OfferStatusResponse[]>([]);
  const [cancelling, setCancelling] = useState(false);

  useEffect(() => {
    if (!dispatch) return;
    const poll = setInterval(async () => {
      try {
        const [statuses, updated] = await Promise.all([
          fetchOffersStatus(dispatch.id),
          fetchDispatch(dispatch.id),
        ]);
        setOperators(statuses);
        setDispatch(updated);

        const assigned = ["assigned", "on_route", "on_site", "towing", "delivered"];
        if (assigned.includes(updated.status)) {
          clearInterval(poll);
          nav(`/tracking/${updated.id}`, { replace: true });
        }
      } catch { /* retry next tick */ }
    }, 5000);
    return () => clearInterval(poll);
  }, [dispatch?.id]);

  async function handleCancel() {
    if (!dispatch || cancelling) return;
    setCancelling(true);
    try {
      await transitionDispatch(dispatch.id, "cancelled");
      setDispatch(null);
      nav("/home", { replace: true });
    } catch { /* ignore */ }
    finally { setCancelling(false); }
  }

  return (
    <div className="dr-page">
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
        <a href="tel:911" className="dr-sos">SOS</a>
      </header>

      <div className="dr-search">
        <div className="dr-search-pulse">
          <span style={{ fontSize: "2rem" }}>📡</span>
        </div>

        <h1 className="dr-search-title">{t("dr.search.title")}</h1>
        <p className="dr-search-subtitle">
          {operators.length > 0
            ? t("dr.search.notified").replace("{n}", String(operators.length))
            : t("dr.search.subtitle")}
        </p>

        {operators.length > 0 && (
          <div className="dr-search-operators">
            {operators.map((op, i) => (
              <div key={i} className="dr-search-operator-row">
                <span className="dr-search-operator-name">{op.unit_plate} · {op.tow_type}</span>
                <span className="dr-search-operator-status">
                  {op.status === "pending" ? t("dr.search.statusPending") : op.status}
                </span>
              </div>
            ))}
          </div>
        )}

        <div className="dr-search-tip">
          <strong>{t("dr.search.meanwhile")}</strong>
          {t("dr.search.tip")}
        </div>

        <div className="dr-search-actions">
          <button className="dr-cta--secondary" onClick={handleCancel} disabled={cancelling}>
            {t("dr.search.cancel")}
          </button>
        </div>
      </div>
    </div>
  );
}
