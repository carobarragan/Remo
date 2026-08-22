import { useState, useEffect } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useDriver } from "../contexts/DriverContext";
import {
  fetchOffersStatus, fetchDispatch, transitionDispatch,
  type OfferStatusResponse,
} from "../api";

type SearchState = "searching" | "all_busy" | "reassigning" | "offline";

export default function DriverSearch() {
  const { t } = useLang();
  const nav = useNavigate();
  const { dispatch, vehicle, setDispatch } = useDriver();

  const [operators, setOperators] = useState<OfferStatusResponse[]>([]);
  const [cancelling, setCancelling] = useState(false);
  const [searchState, setSearchState] = useState<SearchState>("searching");
  const [searchRadius, setSearchRadius] = useState(25);
  const [, setCancelledBy] = useState<string | null>(null);
  const [, setOnline] = useState(navigator.onLine);

  // Detect offline
  useEffect(() => {
    const goOffline = () => { setOnline(false); setSearchState("offline"); };
    const goOnline = () => { setOnline(true); setSearchState("searching"); };
    window.addEventListener("offline", goOffline);
    window.addEventListener("online", goOnline);
    if (!navigator.onLine) goOffline();
    return () => {
      window.removeEventListener("offline", goOffline);
      window.removeEventListener("online", goOnline);
    };
  }, []);

  // Poll for offers
  useEffect(() => {
    if (!dispatch || searchState === "offline") return;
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
          return;
        }

        // Check if operator cancelled (status went back to requested/offered after being assigned)
        if (updated.status === "offered" && statuses.some((s) => s.status === "cancelled")) {
          const cancelled = statuses.find((s) => s.status === "cancelled");
          setCancelledBy(cancelled?.operator_name ?? "El operador");
          setSearchState("reassigning");
          return;
        }

        // Check if all operators rejected/timed out
        const allRejected = statuses.length > 0 && statuses.every((s) => s.status === "rejected" || s.status === "expired");
        if (allRejected) {
          setSearchState("all_busy");
          return;
        }

        setSearchState("searching");
      } catch {
        /* retry next tick */
      }
    }, 5000);
    return () => clearInterval(poll);
  }, [dispatch?.id, searchState]);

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

  function handleExpand() {
    setSearchRadius(60);
    setSearchState("searching");
    // TODO: backend call to expand search radius
  }

  // ── Offline state ──────────────────────────────────────────────────
  if (searchState === "offline") {
    return (
      <div className="dr-page dr-search-page">
        <header className="dr-header">
          <div className="dr-status">
            <span className="dr-status-dot dr-status-dot--orange" />
            SIN CONEXION &middot; GUARDANDO TODO
          </div>
        </header>

        <div className="dr-search">
          <h1 className="dr-search-title">Tu pedido esta listo para salir</h1>
          <p className="dr-search-subtitle">
            Lo mandamos solo apenas vuelva la senal. No hace falta que hagas nada.
          </p>

          <div className="dr-search-offline-card">
            <div className="dr-search-offline-label">GUARDADO EN EL TELEFONO</div>
            <div className="dr-search-offline-row">
              <span>Vehiculo</span>
              <span>{vehicle ? `${vehicle.vehicle_class} · ${vehicle.plate}` : "—"}</span>
            </div>
            <div className="dr-search-offline-row">
              <span>Ubicacion</span>
              <span>{dispatch ? `${dispatch.incident_lat?.toFixed(4)} / ${dispatch.incident_lon?.toFixed(4)}` : "—"}</span>
            </div>
            <div className="dr-search-offline-row">
              <span>Fotos</span>
              <span>2 en cola</span>
            </div>
          </div>

          <div className="dr-search-sms-card">
            <strong>Sin datos tambien funciona</strong>
            <p>Manda un SMS con tu patente al <span className="dr-search-sms-number">2 8 4 4</span> y despachamos igual.</p>
            <a href={`sms:2844?body=${vehicle?.plate ?? ""}`} className="dr-cta--secondary">
              Abrir SMS con el texto listo
            </a>
          </div>

          <div className="dr-search-bottom-actions">
            <a href="tel:0800555REMO" className="dr-cta--secondary" style={{ width: "100%" }}>
              Llamar al 0800 &middot; 555 &middot; REMO
            </a>
            <p className="dr-search-bottom-hint">La llamada funciona con una sola barra de senal.</p>
          </div>
        </div>
      </div>
    );
  }

  // ── All busy state ─────────────────────────────────────────────────
  if (searchState === "all_busy") {
    return (
      <div className="dr-page dr-search-page">
        <header className="dr-header">
          <div className="dr-status">
            <span className="dr-status-dot dr-status-dot--red" />
            PEDIDO #{dispatch?.id?.slice(0, 4).toUpperCase()}
          </div>
          <a href="tel:911" className="dr-sos">SOS</a>
        </header>

        <div className="dr-search">
          <div className="dr-search-error-badge">NINGUNA GRUA ACEPTO</div>
          <h1 className="dr-search-title">Las {operators.length || 6} gruas cercanas estan ocupadas</h1>
          <p className="dr-search-subtitle">
            Seguimos buscando. Podes ampliar la zona para que lleguen ofertas de mas lejos.
          </p>

          <div className="dr-search-radius-card">
            <div className="dr-search-radius-header">
              <span>ZONA DE BUSQUEDA</span>
              <span className="dr-search-radius-value">{searchRadius} KM</span>
            </div>
            <p className="dr-search-radius-hint">
              Si la amplias a 60 km hay 4 gruas mas, pero la espera sube a ~40 min.
            </p>
            <button className="dr-cta" onClick={handleExpand}>
              Ampliar a 60 km
            </button>
          </div>

          <button className="dr-search-talk-card" onClick={() => nav("/request/chat?mode=free")}>
            <div>
              <strong>Hablar con un operador</strong>
              <span>Una persona, ahora</span>
            </div>
            <span className="dr-search-talk-arrow">&rarr;</span>
          </button>

          <button className="dr-search-notify-card">
            <div>
              <strong>Avisame cuando haya una</strong>
              <span>Te llega una notificacion</span>
            </div>
            <span className="dr-search-talk-arrow">&rarr;</span>
          </button>

          <div className="dr-search-bottom-actions">
            <a href="tel:911" className="dr-sos" style={{ width: "100%" }}>Estoy en peligro &middot; SOS</a>
            <button className="dr-search-cancel" onClick={handleCancel} disabled={cancelling}>
              Cancelar pedido
            </button>
          </div>
        </div>
      </div>
    );
  }

  // ── Reassigning state ──────────────────────────────────────────────
  if (searchState === "reassigning") {
    return (
      <div className="dr-page dr-search-page">
        <header className="dr-header">
          <span className="dr-logo">REMO</span>
          <a href="tel:911" className="dr-sos">SOS</a>
        </header>

        <div className="dr-search">
          <div className="dr-search-cancelled-banner">
            <div className="dr-search-cancelled-label">MARTIN CANCELO</div>
            <p>Se le rompio la unidad en el camino. No es culpa tuya y no perdes el lugar.</p>
          </div>

          <div className="dr-search-error-badge" style={{ color: "var(--accent-txt)" }}>
            REASIGNANDO AUTOMATICAMENTE
          </div>
          <h1 className="dr-search-title">Ya le ofrecimos tu viaje a otras {operators.filter((o) => o.status !== "cancelled").length || 5}</h1>

          <div className="dr-search-operators">
            {operators.filter((o) => o.status !== "cancelled").map((op, i) => (
              <div key={i} className="dr-search-operator-row">
                <span className="dr-search-operator-name">{op.operator_name || op.unit_plate}</span>
                <span className={`dr-search-operator-status ${op.status === "viewing" ? "dr-search-operator-status--viewing" : ""}`}>
                  {op.status === "viewing" ? "VIENDO LA OFERTA" : "AVISADA"}
                </span>
              </div>
            ))}
            {operators.filter((o) => o.status !== "cancelled").length === 0 && (
              <>
                <div className="dr-search-operator-row">
                  <span className="dr-search-operator-name">Ruben Sosa</span>
                  <span className="dr-search-operator-status dr-search-operator-status--viewing">VIENDO LA OFERTA</span>
                </div>
                <div className="dr-search-operator-row">
                  <span className="dr-search-operator-name">Julieta Alvarez</span>
                  <span className="dr-search-operator-status">AVISADA</span>
                </div>
              </>
            )}
          </div>

          <div className="dr-search-tip">
            <strong>{t("dr.search.meanwhile")}</strong>
            {t("dr.search.tip")}
          </div>

          <div className="dr-search-bottom-actions">
            <button className="dr-cta" onClick={() => nav("/request/chat?mode=free")}>
              Hablar con un operador
            </button>
            <a href="tel:911" className="dr-sos" style={{ width: "100%" }}>Estoy en peligro &middot; SOS</a>
          </div>
        </div>
      </div>
    );
  }

  // ── Normal searching state ─────────────────────────────────────────
  return (
    <div className="dr-page dr-search-page">
      <header className="dr-header">
        <div className="dr-status">
          <span className="dr-status-dot dr-status-dot--green" />
          PEDIDO #{dispatch?.id?.slice(0, 4).toUpperCase()}
        </div>
        <a href="tel:911" className="dr-sos">SOS</a>
      </header>

      <div className="dr-search">
        <div className="dr-search-pulse">
          <span style={{ fontSize: "2rem" }}>📡</span>
        </div>

        <h1 className="dr-search-title">
          {operators.length > 0
            ? t("dr.search.notified").replace("{n}", String(operators.length))
            : t("dr.search.title")}
        </h1>
        <p className="dr-search-subtitle">{t("dr.search.subtitle")}</p>

        {operators.length > 0 && (
          <div className="dr-search-operators">
            {operators.map((op, i) => (
              <div key={i} className="dr-search-operator-row">
                <span className="dr-search-operator-name">{op.operator_name || op.unit_plate} &middot; {op.tow_type}</span>
                <span className={`dr-search-operator-status ${op.status === "viewing" ? "dr-search-operator-status--viewing" : ""}`}>
                  {op.status === "pending" ? t("dr.search.statusPending") : op.status === "viewing" ? t("dr.search.statusViewing") : op.status.toUpperCase()}
                </span>
              </div>
            ))}
          </div>
        )}

        <div className="dr-search-tip">
          <strong>{t("dr.search.meanwhile")}</strong>
          {t("dr.search.tip")}
        </div>

        <div className="dr-search-bottom-actions">
          <button className="dr-cta--secondary" onClick={() => nav("/request/chat?mode=free")} style={{ width: "100%" }}>
            {t("dr.search.talkOperator")}
          </button>
          <a href="tel:911" className="dr-sos" style={{ width: "100%" }}>Estoy en peligro &middot; SOS</a>
          <button className="dr-search-cancel" onClick={handleCancel} disabled={cancelling}>
            {t("dr.search.cancel")}
          </button>
        </div>
      </div>
    </div>
  );
}
