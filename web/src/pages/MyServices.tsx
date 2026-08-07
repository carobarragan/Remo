import { useCallback, useEffect, useRef, useState } from "react";
import Header from "../components/Header";
import { useLang } from "../i18n";
import {
  fetchPendingOffers,
  respondToOffer,
  transitionDispatch,
  setAvailability,
  fetchMyHistory,
  type PendingOffer,
  type HistoryEntry,
} from "../api";
import { useToast } from "../components/Toast";

const POLL_MS = 3_000;
const OFFER_TTL = 45;

// Placeholder unit ID — in production, extract from auth token or profile endpoint
const UNIT_ID_PLACEHOLDER = "my-unit";

export default function MyServices() {
  const { t } = useLang();
  const { toast } = useToast();

  // --- Availability toggle ---
  const [available, setAvailableState] = useState(true);

  async function toggleAvailability() {
    const next = !available;
    setAvailableState(next);
    try {
      await setAvailability(UNIT_ID_PLACEHOLDER, next);
    } catch {
      // revert on error
      setAvailableState(!next);
    }
  }

  // --- Offer polling ---
  const [offers, setOffers] = useState<PendingOffer[]>([]);
  const [error, setError] = useState("");
  const [responding, setResponding] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setInterval>>();
  const knownIds = useRef<Set<string>>(new Set());

  // --- Active service (accepted dispatch) ---
  const [activeDispatchId, setActiveDispatchId] = useState<string | null>(null);
  const [activeStatus, setActiveStatus] = useState<string>("assigned");
  const [activeLat, setActiveLat] = useState<number | null>(null);
  const [activeLon, setActiveLon] = useState<number | null>(null);
  const [transitioning, setTransitioning] = useState(false);

  // --- History ---
  const [history, setHistory] = useState<HistoryEntry[]>([]);

  const load = useCallback(async () => {
    try {
      const data = await fetchPendingOffers();
      const hasNew = data.some((o) => !knownIds.current.has(o.offer_id));
      if (hasNew && knownIds.current.size > 0) {
        notify();
      }
      knownIds.current = new Set(data.map((o) => o.offer_id));
      setOffers(data);
      setError("");
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => {
    load();
    timer.current = setInterval(load, POLL_MS);
    return () => clearInterval(timer.current);
  }, [load]);

  useEffect(() => {
    fetchMyHistory()
      .then(setHistory)
      .catch(() => {/* silently ignore history errors */});
  }, []);

  const handle = async (offerId: string, action: "accept" | "reject", offer: PendingOffer) => {
    setResponding(offerId);
    try {
      const result = await respondToOffer(offerId, action);
      setOffers((prev) => prev.filter((o) => o.offer_id !== offerId));
      toast(t(action === "accept" ? "ms.accepted" : "ms.rejected"));
      if (action === "accept") {
        setActiveDispatchId(result.dispatch_id);
        setActiveStatus("assigned");
        setActiveLat(offer.incident_lat);
        setActiveLon(offer.incident_lon);
      }
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      toast(msg, "error");
    } finally {
      setResponding(null);
    }
  };

  const handleTransition = async (to: string) => {
    if (!activeDispatchId) return;
    setTransitioning(true);
    try {
      const updated = await transitionDispatch(activeDispatchId, to);
      setActiveStatus(updated.status);
      if (updated.status === "completed" || updated.status === "cancelled") {
        setActiveDispatchId(null);
        // Refresh history
        fetchMyHistory().then(setHistory).catch(() => {});
      }
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      toast(msg, "error");
    } finally {
      setTransitioning(false);
    }
  };

  function openNavigation(lat: number, lon: number, app: "google" | "waze") {
    const url =
      app === "google"
        ? `https://www.google.com/maps/dir/?api=1&destination=${lat},${lon}`
        : `https://waze.com/ul?ll=${lat},${lon}&navigate=yes`;
    window.open(url, "_blank");
  }

  // --- Stats from history ---
  const totalCompleted = history.filter((h) => h.status === "completed").length;
  const scored = history.filter((h) => h.review_score != null);
  const avgRating =
    scored.length > 0
      ? (scored.reduce((sum, h) => sum + (h.review_score ?? 0), 0) / scored.length).toFixed(1)
      : "—";

  return (
    <div className="page-myservices">
      <Header tag="SERVICES" />
      <main>
        <div className="wrap" style={{ paddingTop: "4rem" }}>
          <h1>{t("ms.title")}</h1>
          <p className="sub">{t("ms.subtitle")}</p>

          {/* Availability toggle */}
          <div className="ms-availability">
            <span>{available ? t("ms.available") : t("ms.unavailable")}</span>
            <button
              className={`ms-toggle${available ? " ms-toggle--on" : ""}`}
              onClick={toggleAvailability}
              aria-label={available ? t("ms.available") : t("ms.unavailable")}
            >
              <span className="ms-toggle__dot" />
            </button>
          </div>

          {error && <p className="ms-error">{error}</p>}

          {/* Active service section */}
          {activeDispatchId && (
            <div className="ms-active-service">
              <h2>{t("ms.activeService")}</h2>
              {activeLat != null && activeLon != null && (
                <>
                  <p style={{ color: "var(--text2)", fontSize: ".9rem" }}>
                    {activeLat.toFixed(4)}, {activeLon.toFixed(4)}
                  </p>
                  <div className="ms-nav-btns">
                    <button
                      className="ms-nav-btn ms-nav-btn--google"
                      onClick={() => openNavigation(activeLat, activeLon, "google")}
                    >
                      {t("ms.navGoogle")}
                    </button>
                    <button
                      className="ms-nav-btn ms-nav-btn--waze"
                      onClick={() => openNavigation(activeLat, activeLon, "waze")}
                    >
                      {t("ms.navWaze")}
                    </button>
                  </div>
                </>
              )}
              <div className="ms-transition-btns">
                <button
                  className="ms-transition-btn"
                  disabled={transitioning || activeStatus !== "assigned"}
                  onClick={() => handleTransition("en_route")}
                >
                  {t("ms.enCamino")}
                </button>
                <button
                  className="ms-transition-btn"
                  disabled={transitioning || activeStatus !== "en_route"}
                  onClick={() => handleTransition("on_site")}
                >
                  {t("ms.enSitio")}
                </button>
                <button
                  className="ms-transition-btn"
                  disabled={transitioning || activeStatus !== "on_site"}
                  onClick={() => handleTransition("completed")}
                >
                  {t("ms.completado")}
                </button>
              </div>
            </div>
          )}

          {/* Pending offers */}
          {offers.length === 0 && !error && !activeDispatchId && (
            <div className="ms-empty-state">
              <svg className="ms-empty-state__icon" viewBox="0 0 64 64" width="64" height="64" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                <rect x="8" y="20" width="48" height="32" rx="4" />
                <path d="M8 28h48" />
                <circle cx="32" cy="40" r="4" />
                <path d="M24 20l8-10 8 10" />
              </svg>
              <p className="ms-empty-state__text">{t("ms.empty")}</p>
              <p className="ms-empty-state__hint">{t("ms.emptyHint")}</p>
            </div>
          )}

          <div className="ms-cards">
            {offers.map((o) => (
              <OfferCard
                key={o.offer_id}
                offer={o}
                responding={responding === o.offer_id}
                onAccept={() => handle(o.offer_id, "accept", o)}
                onReject={() => handle(o.offer_id, "reject", o)}
                t={t}
              />
            ))}
          </div>

          {/* History section */}
          <div className="ms-history">
            <h2>{t("ms.historyTitle")}</h2>

            {/* Statistics cards */}
            <div className="ms-stats">
              <div className="ms-stat-card">
                <div className="ms-stat-value">{totalCompleted}</div>
                <div className="ms-stat-label">{t("ms.statsTotal")}</div>
              </div>
              <div className="ms-stat-card">
                <div className="ms-stat-value">{avgRating}</div>
                <div className="ms-stat-label">{t("ms.statsAvg")}</div>
              </div>
            </div>

            {history.length === 0 ? (
              <p style={{ color: "var(--text2)", fontSize: ".9rem" }}>—</p>
            ) : (
              history.map((h) => (
                <div key={h.id} className="ms-history-item">
                  <span className="ms-history-plate">{h.vehicle_plate}</span>
                  <span className="ms-history-date">
                    {new Date(h.created_at).toLocaleDateString()}
                  </span>
                  <span style={{ fontSize: ".8rem", color: "var(--text2)" }}>{h.status}</span>
                </div>
              ))
            )}
          </div>
        </div>
      </main>
    </div>
  );
}

function OfferCard({
  offer,
  responding,
  onAccept,
  onReject,
  t,
}: {
  offer: PendingOffer;
  responding: boolean;
  onAccept: () => void;
  onReject: () => void;
  t: (k: string) => string;
}) {
  const [remaining, setRemaining] = useState(() => secondsLeft(offer.expires_at));

  useEffect(() => {
    const id = setInterval(() => {
      setRemaining(secondsLeft(offer.expires_at));
    }, 1_000);
    return () => clearInterval(id);
  }, [offer.expires_at]);

  const expired = remaining <= 0;
  const pct = Math.min(100, (remaining / OFFER_TTL) * 100);
  const urgent = remaining <= 10 && !expired;

  return (
    <div className={`ms-card${expired ? " ms-card--expired" : ""}${urgent ? " ms-card--urgent" : ""}`}>
      <div className="ms-card__header">
        <span className="ms-card__label">{t("ms.dispatch")}</span>
        <code className="ms-card__id">{offer.dispatch_id.slice(0, 8)}</code>
      </div>

      <div className="ms-card__details">
        <span className="ms-card__plate">{offer.vehicle_plate}</span>
        {offer.incident_lat != null && offer.incident_lon != null && (
          <span className="ms-card__location">
            {offer.incident_lat.toFixed(4)}, {offer.incident_lon.toFixed(4)}
          </span>
        )}
      </div>

      <div className="ms-card__timer">
        <span className={`ms-card__countdown${urgent ? " ms-card__countdown--warn" : ""}`}>
          {expired ? t("ms.expired") : `${remaining}s`}
        </span>
        <div className="ms-bar">
          <div
            className={`ms-bar__fill${urgent ? " ms-bar__fill--warn" : ""}`}
            style={{ width: `${pct}%` }}
          />
        </div>
      </div>

      <div className="ms-card__actions">
        <button
          className="ms-btn ms-btn--accept"
          disabled={responding || expired}
          onClick={onAccept}
        >
          {t("ms.accept")}
        </button>
        <button
          className="ms-btn ms-btn--reject"
          disabled={responding || expired}
          onClick={onReject}
        >
          {t("ms.reject")}
        </button>
      </div>
    </div>
  );
}

function secondsLeft(expiresAt: string): number {
  const diff = new Date(expiresAt).getTime() - Date.now();
  return Math.max(0, Math.ceil(diff / 1_000));
}

function notify() {
  // vibrate if supported (mobile)
  if (navigator.vibrate) navigator.vibrate([200, 100, 200]);
  // short beep via Web Audio API
  try {
    const ctx = new AudioContext();
    const osc = ctx.createOscillator();
    const gain = ctx.createGain();
    osc.frequency.value = 880;
    gain.gain.value = 0.15;
    osc.connect(gain).connect(ctx.destination);
    osc.start();
    osc.stop(ctx.currentTime + 0.15);
    setTimeout(() => ctx.close(), 300);
  } catch { /* audio not available */ }
}
