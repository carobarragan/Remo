import { useCallback, useEffect, useRef, useState } from "react";
import Header from "../components/Header";
import { useLang } from "../i18n";
import { fetchPendingOffers, respondToOffer, type PendingOffer } from "../api";
import { useToast } from "../components/Toast";

const POLL_MS = 3_000;
const OFFER_TTL = 45;

export default function MyServices() {
  const { t } = useLang();
  const { toast } = useToast();
  const [offers, setOffers] = useState<PendingOffer[]>([]);
  const [error, setError] = useState("");
  const [responding, setResponding] = useState<string | null>(null);
  const timer = useRef<ReturnType<typeof setInterval>>();
  const knownIds = useRef<Set<string>>(new Set());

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

  const handle = async (offerId: string, action: "accept" | "reject") => {
    setResponding(offerId);
    try {
      await respondToOffer(offerId, action);
      setOffers((prev) => prev.filter((o) => o.offer_id !== offerId));
      toast(t(action === "accept" ? "ms.accepted" : "ms.rejected"));
    } catch (e: unknown) {
      const msg = e instanceof Error ? e.message : String(e);
      setError(msg);
      toast(msg, "error");
    } finally {
      setResponding(null);
    }
  };

  return (
    <div className="page-myservices">
      <Header tag="SERVICES" />
      <main>
        <div className="wrap" style={{ paddingTop: "4rem" }}>
          <h1>{t("ms.title")}</h1>
          <p className="sub">{t("ms.subtitle")}</p>

          {error && <p className="ms-error">{error}</p>}

          {offers.length === 0 && !error && (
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
                onAccept={() => handle(o.offer_id, "accept")}
                onReject={() => handle(o.offer_id, "reject")}
                t={t}
              />
            ))}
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
