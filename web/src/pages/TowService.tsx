import { useState, useEffect, useCallback } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useTowOperator } from "../contexts/TowOperatorContext";
import { fetchDispatch, transitionDispatch } from "../api";
import PhotoGrid from "../components/PhotoGrid";
import DeliveryCodeInput from "../components/DeliveryCodeInput";
import CountdownTimer from "../components/CountdownTimer";
import RadioCard from "../components/RadioCard";
import { useToast } from "../components/Toast";
import type { DispatchResponse } from "../api";

const PHOTO_SLOTS = [
  { label: "FRENTE", key: "front" },
  { label: "LATERAL", key: "side" },
  { label: "ATRAS", key: "back" },
  { label: "TABLERO", key: "dash" },
];

const CANT_REASONS = [
  { id: "broken", titleKey: "to.reasonBroken", descKey: "to.reasonBrokenSub" },
  { id: "wrong_car", titleKey: "to.reasonWrongCar", descKey: "to.reasonWrongCarSub" },
  { id: "no_access", titleKey: "to.reasonNoAccess", descKey: "to.reasonNoAccessSub" },
  { id: "unsafe", titleKey: "to.reasonUnsafe", descKey: "to.reasonUnsafeSub" },
];

const WAIT_SECONDS = 600; // 10 minutes mandatory wait

export default function TowService() {
  const { id } = useParams<{ id: string }>();
  const nav = useNavigate();
  const { t } = useLang();
  const { toast } = useToast();
  const { setDispatch } = useTowOperator();

  const [dispatch, setLocalDispatch] = useState<DispatchResponse | null>(null);
  const [transitioning, setTransitioning] = useState(false);

  // on_site state
  const [photos, setPhotos] = useState<Record<string, string>>({});
  const [code, setCode] = useState("");

  // vehicle_not_found state
  const [view, setView] = useState<"normal" | "not_found" | "cant_continue">("normal");
  const [waitStart] = useState(() => new Date(Date.now() + WAIT_SECONDS * 1000).toISOString());
  const [waitExpired, setWaitExpired] = useState(false);
  const [callAttempts, setCallAttempts] = useState(0);

  // cant_continue state
  const [selectedReason, setSelectedReason] = useState<string | null>(null);

  const refresh = useCallback(async () => {
    if (!id) return;
    try {
      const d = await fetchDispatch(id);
      setLocalDispatch(d);
      // Auto-navigate on terminal states
      const terminal = new Set(["delivered", "entered_shop", "exited_shop"]);
      if (terminal.has(d.status)) nav(`/operator/receipt/${id}`, { replace: true });
    } catch { /* ignore */ }
  }, [id, nav]);

  useEffect(() => {
    refresh();
    const interval = setInterval(refresh, 5_000);
    return () => clearInterval(interval);
  }, [refresh]);

  async function handleTransition(to: string) {
    if (!id || transitioning) return;
    setTransitioning(true);
    try {
      const updated = await transitionDispatch(id, to);
      setLocalDispatch(updated);
      setDispatch(updated);
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    } finally {
      setTransitioning(false);
    }
  }

  function handleCapture(key: string, dataUrl: string) {
    setPhotos((prev) => ({ ...prev, [key]: dataUrl }));
  }

  function openNav(app: "google" | "waze") {
    if (!dispatch?.incident_lat || !dispatch?.incident_lon) return;
    const url = app === "google"
      ? `https://www.google.com/maps/dir/?api=1&destination=${dispatch.incident_lat},${dispatch.incident_lon}`
      : `https://waze.com/ul?ll=${dispatch.incident_lat},${dispatch.incident_lon}&navigate=yes`;
    window.open(url, "_blank");
  }

  if (!dispatch) return <div className="to-page"><div className="to-mono">Cargando...</div></div>;

  const photoCount = Object.keys(photos).length;
  const canStartTow = photoCount >= 4 && code.length === 4;
  const status = dispatch.status;

  // ── Vehicle not found view ──
  if (view === "not_found") {
    return (
      <div className="to-page to-service">
        <div className="to-service-status">
          <span className="to-dot to-dot--red" />
          <span className="to-mono">{t("to.vehicleNotFound")}</span>
        </div>
        <h1 className="to-service-title">{t("to.notFoundTitle")}</h1>
        <p className="to-service-sub">{t("to.notFoundSub")}</p>

        <div className="to-card">
          <div className="to-section-label">{t("to.proofOfArrival")}</div>
          <div className="to-nf-proof">
            <span className="to-nf-gps-badge">{t("to.gpsOk")}</span>
          </div>
          {dispatch.incident_lat != null && (
            <div className="to-mono" style={{ marginTop: 8 }}>
              {dispatch.incident_lat.toFixed(4)} / {dispatch.incident_lon?.toFixed(4)}
            </div>
          )}
        </div>

        <button className="to-cta--secondary" onClick={() => setCallAttempts((c) => c + 1)} style={{ marginBottom: 12 }}>
          {t("to.callClient").replace("{name}", dispatch.assigned_operator_name ?? "")} &middot; {callAttempts} {t("to.attempts")}
        </button>
        <button className="to-cta--secondary" style={{ marginBottom: 16 }}>
          {t("to.notifyDispatch")}
        </button>

        <div className="to-warning">{t("to.waitWarning")}</div>

        <div className="to-nf-timer">
          <CountdownTimer
            expiresAt={waitStart}
            format="mmss"
            onExpire={() => setWaitExpired(true)}
            className="to-nf-timer-display"
          />
          <span className="to-nf-timer-label">{t("to.mandatoryWait")}</span>
        </div>

        <button className="to-cta--secondary" disabled={!waitExpired} style={{ marginTop: 16 }}>
          {t("to.closeFalse")}
        </button>
      </div>
    );
  }

  // ── Can't continue view ──
  if (view === "cant_continue") {
    return (
      <div className="to-page to-service">
        <div className="to-service-status">
          <span className="to-mono">{t("to.service")} #{dispatch.id.slice(0, 4)}</span>
        </div>
        <div className="to-service-status" style={{ marginTop: 8 }}>
          <span className="to-dot to-dot--red" />
          <span className="to-mono">{t("to.cantContinue")}</span>
        </div>
        <h1 className="to-service-title">{t("to.cantContinueTitle")}</h1>
        <p className="to-service-sub">{t("to.cantContinueSub")}</p>

        {CANT_REASONS.map((r) => (
          <RadioCard
            key={r.id}
            title={t(r.titleKey)}
            description={t(r.descKey)}
            selected={selectedReason === r.id}
            onClick={() => setSelectedReason(r.id)}
          />
        ))}

        <button
          className="to-cta--danger"
          disabled={!selectedReason}
          onClick={() => handleTransition("cancelled")}
          style={{ marginTop: 16 }}
        >
          {t("to.releaseService")}
        </button>
      </div>
    );
  }

  // ── On route view ──
  if (status === "assigned" || status === "on_route") {
    return (
      <div className="to-page to-service">
        {/* Navigation card */}
        <div className="to-service-nav-card">
          <div className="to-service-nav-icon">↱</div>
          <div className="to-service-nav-buttons">
            <button className="to-cta--secondary" onClick={() => openNav("google")} style={{ flex: 1 }}>
              {t("to.navGoogle")}
            </button>
            <button className="to-cta--secondary" onClick={() => openNav("waze")} style={{ flex: 1 }}>
              {t("to.navWaze")}
            </button>
          </div>
        </div>

        <div className="to-service-status">
          <span className="to-dot to-dot--orange to-dot--pulse" />
          <span className="to-mono">{t("to.goingToLocation")}</span>
          <span className="to-mono" style={{ marginLeft: "auto" }}>{t("to.service")} #{dispatch.id.slice(0, 4)}</span>
        </div>

        {/* Client info */}
        {dispatch.assigned_operator_name && (
          <div className="to-service-client">
            <strong>{dispatch.assigned_operator_name}</strong>
            <div className="to-mono">{dispatch.vehicle.plate} . {dispatch.vehicle.class}</div>
          </div>
        )}

        {/* Client note placeholder */}
        <div className="to-warning" style={{ borderLeftColor: "var(--warn)" }}>
          {t("to.clientNote")}
        </div>

        {/* Action buttons */}
        <div className="to-service-actions">
          <a href="tel:" className="to-cta--secondary" style={{ flex: 1, display: "flex", alignItems: "center", justifyContent: "center", textDecoration: "none" }}>
            &#128222;
          </a>
        </div>

        <div style={{ marginTop: "auto", paddingTop: 24 }}>
          {status === "assigned" && (
            <button className="to-cta" onClick={() => handleTransition("on_route")} disabled={transitioning}>
              {t("to.goingToLocation")}
            </button>
          )}
          {status === "on_route" && (
            <button className="to-cta" onClick={() => handleTransition("on_site")} disabled={transitioning}>
              {t("to.arrivedBtn")}
            </button>
          )}
        </div>
      </div>
    );
  }

  // ── On site view ──
  if (status === "on_site") {
    return (
      <div className="to-page to-service">
        <div className="to-service-status">
          <span className="to-mono">{t("to.service")} #{dispatch.id.slice(0, 4)} . {t("to.atLocation")}</span>
        </div>
        <h1 className="to-service-title">{t("to.beforeLoading")}</h1>

        <PhotoGrid
          slots={PHOTO_SLOTS}
          photos={photos}
          onCapture={handleCapture}
          count={photoCount}
          total={4}
        />

        <div style={{ marginTop: 24 }}>
          <div className="to-section-label">{t("to.clientCode")}</div>
          <DeliveryCodeInput value={code} onChange={setCode} />
          <p className="to-service-code-hint">
            {t("to.askCode").replace("{name}", dispatch.assigned_operator_name ?? "")}
          </p>
        </div>

        <div style={{ marginTop: "auto", paddingTop: 24 }}>
          <button className="to-cta" disabled={!canStartTow || transitioning} onClick={() => handleTransition("towing")}>
            {t("to.startTow")}
          </button>
          <button
            className="to-service-report-link"
            onClick={() => setView("cant_continue")}
          >
            {t("to.reportProblem")}
          </button>
        </div>
      </div>
    );
  }

  // ── Towing view ──
  if (status === "towing") {
    return (
      <div className="to-page to-service">
        <div className="to-service-status">
          <span className="to-dot to-dot--green" />
          <span className="to-mono">{t("to.inTransit")}</span>
          <span className="to-mono" style={{ marginLeft: "auto" }}>{t("to.service")} #{dispatch.id.slice(0, 4)}</span>
        </div>
        <div className="to-service-towing-kpi">
          <span className="to-service-towing-km">—</span>
          <span className="to-service-towing-label">{t("to.kmRemaining")}</span>
        </div>
        <div style={{ marginTop: "auto", paddingTop: 24 }}>
          <button className="to-cta" onClick={() => handleTransition("delivered")} disabled={transitioning}>
            Llegue al destino
          </button>
        </div>
      </div>
    );
  }

  return <div className="to-page"><div className="to-mono">Estado: {status}</div></div>;
}
