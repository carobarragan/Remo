import { useMemo } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useAuth } from "../auth";
import { useTowOperator } from "../contexts/TowOperatorContext";
import CountdownTimer from "../components/CountdownTimer";
import { useToast } from "../components/Toast";

export default function TowHome() {
  const { t } = useLang();
  const nav = useNavigate();
  const { user } = useAuth();
  const { toast } = useToast();
  const { unit, available, offers, setAvailable, acceptOffer, rejectOffer, setDispatch, history } = useTowOperator();

  // Stats: today's completed services count
  const todayCount = useMemo(() => {
    const today = new Date().toDateString();
    return history.filter(
      (h) => new Date(h.dttm_created).toDateString() === today && h.status === "exited_shop"
    ).length;
  }, [history]);

  // Stats: this week's earnings (placeholder pricing ARS 15200/service)
  const weekTotal = useMemo(() => {
    const now = new Date();
    const weekAgo = new Date(now.getTime() - 7 * 24 * 60 * 60 * 1000);
    return history
      .filter((h) => new Date(h.dttm_created) >= weekAgo && h.status === "exited_shop")
      .length * 15200;
  }, [history]);

  const currentOffer = offers[0] ?? null;

  async function handleAccept() {
    if (!currentOffer) return;
    try {
      const result = await acceptOffer(currentOffer.offer_id);
      setDispatch({ id: result.dispatch_id } as any);
      nav(`/operator/service/${result.dispatch_id}`);
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  }

  async function handlePass() {
    if (!currentOffer) return;
    try {
      await rejectOffer(currentOffer.offer_id);
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  }

  function handleOfferTap() {
    if (currentOffer) nav("/operator/offer");
  }

  return (
    <div className="to-page to-home">
      {/* Header */}
      <div className="to-header">
        <span className="to-header-brand">{t("to.brand")}</span>
        <span className="to-header-name">{user?.userId?.slice(0, 8) ?? ""}</span>
      </div>

      {/* Availability toggle */}
      <div className="to-avail">
        <button
          className={`to-avail-toggle${available ? " to-avail-toggle--on" : ""}`}
          onClick={() => setAvailable(!available)}
          aria-label={available ? t("to.available") : t("to.unavailable")}
        >
          <span className="to-avail-toggle__dot" />
        </button>
        <div>
          <div className="to-avail-label">
            {available ? t("to.available") : t("to.unavailable")}
          </div>
          {available && unit && (
            <div className="to-avail-sub">
              {t("to.receivingOffers")} . {unit.plate}
            </div>
          )}
        </div>
      </div>

      {/* Offer card — shown only when a pending offer exists */}
      {currentOffer && (
        <div className="to-offer-card" onClick={handleOfferTap} role="button" tabIndex={0}
          onKeyDown={(e) => e.key === "Enter" && handleOfferTap()}>
          <div className="to-offer-card-header">
            <span className="to-offer-badge">{t("to.offerNew")}</span>
            <CountdownTimer
              expiresAt={currentOffer.expires_at}
              className="to-offer-timer"
              format="seconds"
            />
          </div>
          <div className="to-offer-card-body">
            <div className="to-offer-vehicle">
              <span className="to-offer-vehicle-name">{currentOffer.vehicle_plate}</span>
            </div>
            {currentOffer.incident_lat != null && currentOffer.incident_lon != null && (
              <div className="to-offer-location">
                <span className="to-offer-pickup-dot" />
                <span>
                  {currentOffer.incident_lat.toFixed(4)}, {currentOffer.incident_lon.toFixed(4)}
                </span>
              </div>
            )}
          </div>
          <div className="to-offer-card-actions">
            <button
              className="to-ghost"
              onClick={(e) => { e.stopPropagation(); handlePass(); }}
            >
              {t("to.pass")}
            </button>
            <button
              className="to-cta to-offer-accept-btn"
              onClick={(e) => { e.stopPropagation(); handleAccept(); }}
            >
              {t("to.accept")}
            </button>
          </div>
        </div>
      )}

      {/* Daily stats */}
      <div className="to-stats">
        <div className="to-stat">
          <div className="to-stat-label">{t("to.today")}</div>
          <div className="to-stat-value">{todayCount}</div>
          <div className="to-stat-sub">{t("to.services")}</div>
        </div>
        <div className="to-stat">
          <div className="to-stat-label">{t("to.toCollect")}</div>
          <div className="to-stat-value to-stat-value--green">
            $ {weekTotal.toLocaleString("es-AR")}
          </div>
          <div className="to-stat-sub">{t("to.thisWeek")}</div>
        </div>
      </div>
    </div>
  );
}
