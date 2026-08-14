import { useCallback, useEffect, useMemo, useState } from "react";
import Header from "../components/Header";
import { useToast } from "../components/Toast";
import { useLang } from "../i18n";
import { accounting, balance } from "../data";
import {
  fetchDispatches,
  fetchDispatchOffers,
  transitionDispatch,
  fleetPositionsUrl,
  fetchReviewStats,
  fetchSuggestions,
  type DispatchResponse,
  type OfferHistoryEntry,
  type ReviewStatsResponse,
  type SuggestionResponse,
} from "../api";
import LiveMap from "../components/LiveMap";
import MoodGauge from "../components/MoodGauge";

const STATUS_CLASS: Record<string, string> = {
  requested: "live",
  offered: "live",
  assigned: "live",
  on_route: "live",
  on_site: "live",
  towing: "live",
  delivered: "ok",
  entered_shop: "ok",
  exited_shop: "ok",
  cancelled: "off",
  unserviceable: "off",
};

const STATUS_PRIORITY: Record<string, number> = {
  requested: 0,
  offered: 1,
  assigned: 2,
  on_route: 3,
  on_site: 4,
  towing: 5,
  delivered: 6,
  entered_shop: 7,
  exited_shop: 8,
  cancelled: 9,
  unserviceable: 10,
};

const CANCELLABLE = new Set([
  "requested", "offered", "assigned", "on_route", "on_site", "towing",
]);

function elapsed(ms: number): string {
  const diff = Math.max(0, Date.now() - ms);
  const mins = Math.floor(diff / 60_000);
  if (mins < 60) return `${mins}m`;
  const hrs = Math.floor(mins / 60);
  return `${hrs}h ${mins % 60}m`;
}

export default function Console() {
  const { t } = useLang();
  const { toast } = useToast();
  const [dispatches, setDispatches] = useState<DispatchResponse[]>([]);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [offers, setOffers] = useState<OfferHistoryEntry[]>([]);
  const [loadingOffers, setLoadingOffers] = useState(false);
  const [error, setError] = useState("");
  const [unitCount, setUnitCount] = useState(0);
  const [focusUnit, setFocusUnit] = useState<string | undefined>();
  const [, setTick] = useState(0);
  const [reviewStats, setReviewStats] = useState<ReviewStatsResponse | null>(null);
  const [topSuggestions, setTopSuggestions] = useState<SuggestionResponse[]>([]);

  const load = useCallback(async () => {
    try {
      setDispatches(await fetchDispatches());
      setError("");
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  useEffect(() => {
    fetchReviewStats(30).then(setReviewStats).catch(() => {});
    fetchSuggestions().then((s) => setTopSuggestions(s.slice(0, 5))).catch(() => {});
  }, []);

  // Tick every 30s to refresh elapsed times
  useEffect(() => {
    const id = setInterval(() => setTick((t) => t + 1), 30_000);
    return () => clearInterval(id);
  }, []);

  // Sort dispatches: active first (by urgency), then completed/cancelled
  const sorted = useMemo(() =>
    [...dispatches].sort((a, b) => {
      const pa = STATUS_PRIORITY[a.status] ?? 99;
      const pb = STATUS_PRIORITY[b.status] ?? 99;
      if (pa !== pb) return pa - pb;
      return b.dttm_created - a.dttm_created;
    }), [dispatches]);

  // Incidents for the map
  const incidents = useMemo(() =>
    dispatches
      .filter((d) => STATUS_CLASS[d.status] === "live" && d.incident_lat != null && d.incident_lon != null)
      .map((d) => ({ id: d.id, lat: d.incident_lat!, lon: d.incident_lon!, label: `${d.vehicle.plate} · ${d.status}` })),
    [dispatches]);

  const toggleOffers = async (id: string) => {
    if (expanded === id) { setExpanded(null); return; }
    setExpanded(id);
    setLoadingOffers(true);
    try { setOffers(await fetchDispatchOffers(id)); }
    catch { setOffers([]); }
    finally { setLoadingOffers(false); }
  };

  const cancel = async (id: string) => {
    try {
      await transitionDispatch(id, "cancelled");
      toast(t("co.cancelled"));
      load();
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : String(e), "error");
    }
  };

  const handleRowLocate = (d: DispatchResponse) => {
    if (d.assigned_unit_id) {
      setFocusUnit(d.assigned_unit_id);
      setTimeout(() => setFocusUnit(undefined), 500);
    }
  };

  const liveCount = dispatches.filter((d) => STATUS_CLASS[d.status] === "live").length;
  const pendingCount = dispatches.filter((d) => d.status === "requested" || d.status === "offered").length;

  return (
    <div className="page-console">
      <Header
        tag="CONSOLE"
        leftExtra={
          <span className="head-left">
            <span>{t("co.orgLabel")}</span> · <span className="who">Grúas del Plata S.A.</span>
          </span>
        }
        rightExtra={<span className="head-extra">{t("co.period")}</span>}
      />
      <main>
        <div className="wrap">
          <div className="page-top">
            <div>
              <h1>{t("co.title")}</h1>
              <p className="sub">{t("co.subtitle")}</p>
            </div>
          </div>

          <div className="kpis">
            <div className="kpi"><span className="lbl">{t("co.kTotal")}</span><span className="n">{dispatches.length || "—"}</span><span className="d">{t("co.kNow")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kLive")}</span><span className="n live">{liveCount}</span><span className="d">{t("co.kNow")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kUnassigned")}</span><span className={`n${pendingCount > 0 ? " urgent" : ""}`}>{pendingCount}</span><span className="d">{t("co.kNow")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kUnits")}</span><span className="n">{unitCount || "—"}</span><span className="d">{t("co.kNow")}</span></div>
          </div>

          {error && <p className="ms-error">{error}</p>}

          <div className="panel">
            <div className="panel-h">
              <h2>{t("co.fleetMap")}</h2>
              <span className="meta">
                {unitCount > 0
                  ? `${unitCount} ${t("co.fleetUnits")}`
                  : t("co.fleetNone")}
              </span>
            </div>
            <LiveMap
              sseUrl={fleetPositionsUrl()}
              height={400}
              incidents={incidents}
              onUnitCount={setUnitCount}
              focusUnit={focusUnit}
            />
          </div>

          <div className="grid">
            <div className="col">
              <div className="panel">
                <div className="panel-h"><h2>{t("co.dispTitle")}</h2><span className="meta">{dispatches.length} {t("co.kTotal").toLowerCase()}</span></div>
                <div className="tbl-scroll">
                  <table className="tbl">
                    <thead>
                      <tr>
                        <th>{t("co.colId")}</th>
                        <th>{t("co.colVeh")}</th>
                        <th>{t("co.colSt")}</th>
                        <th>{t("co.colElapsed")}</th>
                        <th>{t("co.colDate")}</th>
                        <th></th>
                      </tr>
                    </thead>
                    <tbody>
                      {sorted.map((d) => (
                        <DispatchRow
                          key={d.id}
                          d={d}
                          expanded={expanded === d.id}
                          offers={expanded === d.id ? offers : []}
                          loadingOffers={expanded === d.id && loadingOffers}
                          onToggle={() => toggleOffers(d.id)}
                          onCancel={() => cancel(d.id)}
                          onLocate={() => handleRowLocate(d)}
                          t={t}
                        />
                      ))}
                    </tbody>
                  </table>
                  {sorted.length === 0 && (
                    <div style={{ padding: "20px 16px", fontFamily: "var(--font-mono)", fontSize: "0.82rem", color: "var(--faint)" }}>
                      Sin despachos activos
                    </div>
                  )}
                </div>
              </div>
            </div>

            <div className="panel">
              <div className="panel-h"><h2>{t("co.acctTitle")}</h2><span className="meta">{t("co.acctMeta")}</span></div>
              <div>
                {accounting.map((a) => (
                  <div className="acct-row" key={a.name}>
                    <span className="who">{a.name} <small>{t(a.countKey)}</small></span>
                    <span className="amt">{a.cost}</span>
                    <div className="acct-bar"><i style={{ width: `${a.pct}%` }}></i></div>
                  </div>
                ))}
              </div>
              <div className="balance">
                <div className="settled"><span className="lbl">{t("co.balSettled")}</span><div className="n">{balance.settled}</div></div>
                <div className="pend"><span className="lbl">{t("co.balPending")}</span><div className="n">{balance.pending}</div></div>
              </div>
            </div>
          </div>
          {/* ── Opiniones section ───────────────────────────────── */}
          {reviewStats && (
          <div className="mood-section">
            <h3>{t("fb.moodTitle")}</h3>
            <MoodGauge
              percentage={
                reviewStats.total > 0
                  ? Math.round((reviewStats.positive / reviewStats.total) * 100)
                  : 0
              }
            />
            <p className="sub" style={{ textAlign: "center", marginBottom: "1rem" }}>
              {reviewStats.total} {t("co.kTotal").toLowerCase()} · avg {reviewStats.avg_score.toFixed(1)}/5
            </p>

            {reviewStats.top_tags.length > 0 && (
              <>
                <h3>{t("fb.tagsTitle")}</h3>
                <div className="tag-bars">
                  {reviewStats.top_tags.slice(0, 6).map((tag) => {
                    const maxCount = reviewStats.top_tags[0]?.count ?? 1;
                    const pct = Math.round((tag.count / maxCount) * 100);
                    return (
                      <div className="tag-bar" key={tag.tag}>
                        <span className="tag-bar__label">{tag.tag}</span>
                        <div
                          className="tag-bar__fill"
                          style={{ width: `${pct}%`, background: "var(--accent)" }}
                        />
                        <span className="tag-bar__count">{tag.count}</span>
                      </div>
                    );
                  })}
                </div>
              </>
            )}

            {topSuggestions.length > 0 && (
              <>
                <h3 style={{ marginTop: "1.5rem" }}>{t("fb.topSuggestions")}</h3>
                <div style={{ marginTop: ".75rem" }}>
                  {topSuggestions.map((s) => (
                    <div key={s.id} style={{ display: "flex", justifyContent: "space-between", alignItems: "center", padding: ".5rem 0", borderBottom: "1px solid var(--line)" }}>
                      <span style={{ fontSize: ".9rem" }}>{s.message}</span>
                      <span className="m" style={{ fontSize: ".8rem", color: "var(--muted)", minWidth: 40, textAlign: "right" }}>{s.votes} votos</span>
                    </div>
                  ))}
                </div>
              </>
            )}
          </div>
          )}
        </div>
      </main>

      <footer>
        <div className="wrap foot">
          <p className="note">{t("co.foot")}</p>
          <span className="sig">Remo — Operations Console · 2026</span>
        </div>
      </footer>
    </div>
  );
}

function DispatchRow({
  d,
  expanded,
  offers,
  loadingOffers,
  onToggle,
  onCancel,
  onLocate,
  t,
}: {
  d: DispatchResponse;
  expanded: boolean;
  offers: OfferHistoryEntry[];
  loadingOffers: boolean;
  onToggle: () => void;
  onCancel: () => void;
  onLocate: () => void;
  t: (k: string) => string;
}) {
  const cls = STATUS_CLASS[d.status] ?? "off";
  const PULSE_CLASS: Record<string, string> = {
    live: "active",
    ok: "done",
    bad: "urgent",
    off: "expired",
  };
  const stateClass = PULSE_CLASS[cls] ?? "expired";
  const cancellable = CANCELLABLE.has(d.status);
  const isLive = cls === "live";
  const date = new Date(d.dttm_created).toLocaleDateString();

  return (
    <>
      <tr key={d.id} className={`co-row state-bar state-bar--${stateClass}`} onClick={onToggle} style={{ cursor: "pointer" }}>
        <td className="id">{d.id.slice(0, 8)}</td>
        <td className="veh">{d.vehicle.plate}</td>
        <td>
          <span className="st">{d.status}</span>
        </td>
        <td className="elapsed">{isLive ? elapsed(d.dttm_created) : "—"}</td>
        <td>{date}</td>
        <td className="co-actions">
          {d.assigned_unit_id && (
            <button
              className="ms-btn co-locate-btn"
              title="Ver en mapa"
              onClick={(e) => { e.stopPropagation(); onLocate(); }}
            >
              📍
            </button>
          )}
          {cancellable && (
            <button
              className="ms-btn ms-btn--reject co-cancel-btn"
              onClick={(e) => { e.stopPropagation(); onCancel(); }}
            >
              {t("co.cancel")}
            </button>
          )}
        </td>
      </tr>
      {expanded && (
        <tr className="co-offers-row">
          <td colSpan={6}>
            <div className="co-offers">
              <strong>{t("co.offersTitle")}</strong>
              {loadingOffers && <p className="co-offers__loading">{t("co.offersLoading")}</p>}
              {!loadingOffers && offers.length === 0 && (
                <p className="co-offers__empty">{t("co.offersNone")}</p>
              )}
              {!loadingOffers && offers.length > 0 && (
                <table className="co-offers__tbl">
                  <thead>
                    <tr>
                      <th>{t("co.offerUnit")}</th>
                      <th>{t("co.offerOutcome")}</th>
                      <th>{t("co.offerAt")}</th>
                      <th>{t("co.offerResp")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {offers.map((o) => (
                      <tr key={o.offer_id}>
                        <td>{o.unit_id.slice(0, 8)}</td>
                        <td><span className={`co-outcome co-outcome--${o.outcome}`}>{o.outcome}</span></td>
                        <td>{new Date(o.offered_at).toLocaleTimeString()}</td>
                        <td>{o.responded_at ? new Date(o.responded_at).toLocaleTimeString() : "—"}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          </td>
        </tr>
      )}
    </>
  );
}
