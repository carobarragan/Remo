import { useState, useEffect } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { fetchDispatch, type DispatchResponse } from "../api";

export default function TowReceipt() {
  const { id } = useParams<{ id: string }>();
  const { t } = useLang();
  const nav = useNavigate();
  const [dispatch, setDispatch] = useState<DispatchResponse | null>(null);

  useEffect(() => {
    if (id) fetchDispatch(id).then(setDispatch).catch(() => {});
  }, [id]);

  if (!dispatch) return <div className="to-page"><div className="to-mono">Cargando...</div></div>;

  // Placeholder pricing
  const serviceCost = 60800;
  const covered = serviceCost;
  const total = 0;

  return (
    <div className="to-page to-receipt">
      <button className="to-receipt-back" onClick={() => nav("/operator")}>
        &#8249;
      </button>

      <div className="to-receipt-breakdown">
        <div className="to-receipt-row">
          <span>{t("to.serviceCost")}</span>
          <span>$ {serviceCost.toLocaleString("es-AR")}</span>
        </div>
        <div className="to-receipt-row to-receipt-row--green">
          <span>{t("to.coveredBy").replace("{name}", "La Caja")}</span>
          <span>- $ {covered.toLocaleString("es-AR")}</span>
        </div>
        <div className="to-receipt-divider" />
        <div className="to-receipt-row to-receipt-row--total">
          <span>{t("to.youPaid")}</span>
          <span className="to-receipt-total">$ {total.toLocaleString("es-AR")}</span>
        </div>
      </div>

      <button className="to-cta" style={{ marginTop: 24 }}>
        {t("to.downloadReceipt")}
      </button>
      <button className="to-cta--secondary" style={{ marginTop: 12 }}>
        {t("to.downloadAll")}
      </button>
      <button className="to-service-report-link" style={{ marginTop: 8 }}>
        {t("to.reportServiceProblem")}
      </button>
    </div>
  );
}
