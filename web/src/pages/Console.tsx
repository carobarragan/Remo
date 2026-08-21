import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import { motion, AnimatePresence } from "framer-motion";
import { useToast } from "../components/Toast";
import { useLang } from "../i18n";
import { useAuth } from "../auth";
import { accounting, balance } from "../data";
import {
  fetchDispatches,
  fetchDispatchOffers,
  fetchDispatchEvents,
  transitionDispatch,
  fleetPositionsUrl,
  fetchReviewStats,
  fetchSuggestions,
  type DispatchResponse,
  type OfferHistoryEntry,
  type DispatchEventResponse,
  type ReviewStatsResponse,
  type SuggestionResponse,
} from "../api";
import LiveMap from "../components/LiveMap";
import MoodGauge from "../components/MoodGauge";
import NeuralGrid from "../components/NeuralGrid";

const ease = [0.16, 1, 0.3, 1] as const;

const STATUS_CLASS: Record<string, string> = {
  requested: "live", offered: "live", assigned: "live",
  on_route: "live", on_site: "live", towing: "live",
  delivered: "ok", entered_shop: "ok", exited_shop: "ok",
  cancelled: "off", unserviceable: "off",
};

const STATUS_PRIORITY: Record<string, number> = {
  requested: 0, offered: 1, assigned: 2, on_route: 3,
  on_site: 4, towing: 5, delivered: 6, entered_shop: 7,
  exited_shop: 8, cancelled: 9, unserviceable: 10,
};

const CANCELLABLE = new Set([
  "requested", "offered", "assigned", "on_route", "on_site", "towing",
]);

/** Next forward transition per status (excludes cancel). */
const NEXT_STATUS: Record<string, string> = {
  requested: "offered",
  assigned: "on_route",
  on_route: "on_site",
  on_site: "towing",
  towing: "delivered",
  delivered: "entered_shop",
  entered_shop: "exited_shop",
};

const NEXT_LABEL: Record<string, string> = {
  offered: "Ofrecer",
  on_route: "En camino",
  on_site: "En sitio",
  towing: "Remolcando",
  delivered: "Entregado",
  entered_shop: "En taller",
  exited_shop: "Retirado",
};

function elapsed(ms: number): string {
  const diff = Math.max(0, Date.now() - ms);
  const mins = Math.floor(diff / 60_000);
  if (mins < 60) return `${mins}m`;
  const hrs = Math.floor(mins / 60);
  return `${hrs}h ${mins % 60}m`;
}

/* ── Animated counter ── */
function AnimN({ value, className }: { value: number; className?: string }) {
  const [display, setDisplay] = useState(0);
  const prevRef = useRef(0);

  useEffect(() => {
    const from = prevRef.current;
    const to = value;
    prevRef.current = value;
    if (from === to) { setDisplay(to); return; }
    const duration = 1200;
    const start = performance.now();
    let raf: number;
    function tick(now: number) {
      const p = Math.min((now - start) / duration, 1);
      const e = 1 - Math.pow(1 - p, 4);
      setDisplay(Math.round(from + (to - from) * e));
      if (p < 1) raf = requestAnimationFrame(tick);
    }
    raf = requestAnimationFrame(tick);
    return () => cancelAnimationFrame(raf);
  }, [value]);

  return <span className={className}>{display}</span>;
}

/* ── SVG Icons ── */
function IconLocate() {
  return (
    <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <circle cx="12" cy="12" r="3" /><path d="M12 2v4M12 18v4M2 12h4M18 12h4" />
    </svg>
  );
}

function IconSignal() {
  return (
    <svg width="12" height="12" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
      <path d="M2 20h.01M7 20v-4M12 20v-8M17 20V8M22 20V4" />
    </svg>
  );
}

/* ── Reveal on scroll ── */
function Reveal({ children, delay = 0, className }: { children: React.ReactNode; delay?: number; className?: string }) {
  return (
    <motion.div
      className={className}
      initial={{ opacity: 0, y: 28 }}
      whileInView={{ opacity: 1, y: 0 }}
      viewport={{ once: true, margin: "-40px" }}
      transition={{ duration: 0.7, delay, ease }}
    >
      {children}
    </motion.div>
  );
}

export default function Console() {
  const { t } = useLang();
  const { toast } = useToast();
  const { logout } = useAuth();
  const nav = useNavigate();
  const [dispatches, setDispatches] = useState<DispatchResponse[]>([]);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [offers, setOffers] = useState<OfferHistoryEntry[]>([]);
  const [events, setEvents] = useState<DispatchEventResponse[]>([]);
  const [loadingOffers, setLoadingOffers] = useState(false);
  const [error, setError] = useState("");
  const [unitCount, setUnitCount] = useState(0);
  const [focusUnit, setFocusUnit] = useState<string | undefined>();
  const [, setTick] = useState(0);
  const [reviewStats, setReviewStats] = useState<ReviewStatsResponse | null>(null);
  const [topSuggestions, setTopSuggestions] = useState<SuggestionResponse[]>([]);
  const [now] = useState(() => new Date());
  const [mobileNav, setMobileNav] = useState(false);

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
  useEffect(() => {
    const id = setInterval(() => setTick((t) => t + 1), 30_000);
    return () => clearInterval(id);
  }, []);

  const sorted = useMemo(() =>
    [...dispatches].sort((a, b) => {
      const pa = STATUS_PRIORITY[a.status] ?? 99;
      const pb = STATUS_PRIORITY[b.status] ?? 99;
      return pa !== pb ? pa - pb : b.dttm_created - a.dttm_created;
    }), [dispatches]);

  const incidents = useMemo(() =>
    dispatches
      .filter((d) => STATUS_CLASS[d.status] === "live" && d.incident_lat != null && d.incident_lon != null)
      .map((d) => ({ id: d.id, lat: d.incident_lat!, lon: d.incident_lon!, label: `${d.vehicle.plate} \u00b7 ${d.status}` })),
    [dispatches]);

  const toggleOffers = async (id: string) => {
    if (expanded === id) { setExpanded(null); return; }
    setExpanded(id);
    setLoadingOffers(true);
    try {
      const [o, e] = await Promise.all([
        fetchDispatchOffers(id).catch(() => [] as OfferHistoryEntry[]),
        fetchDispatchEvents(id).catch(() => [] as DispatchEventResponse[]),
      ]);
      setOffers(o);
      setEvents(e);
    } catch {
      setOffers([]);
      setEvents([]);
    } finally { setLoadingOffers(false); }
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

  const advance = async (id: string, to: string) => {
    try {
      await transitionDispatch(id, to);
      toast(`Estado → ${to.replace(/_/g, " ")}`);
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

  const doLogout = () => { logout(); nav("/login"); };

  const liveCount = dispatches.filter((d) => STATUS_CLASS[d.status] === "live").length;
  const pendingCount = dispatches.filter((d) => d.status === "requested" || d.status === "offered").length;

  return (
    <div className="co-shell">
      {/* ── Custom console header ── */}
      <motion.header
        className="co-header"
        initial={{ opacity: 0, y: -10 }}
        animate={{ opacity: 1, y: 0 }}
        transition={{ duration: 0.5, ease }}
      >
        <div className="co-header__inner">
          <div className="co-header__left">
            <Link to="/" className="co-header__brand">
              <img src="/logo.png" alt="Remo" className="co-header__logo" />
            </Link>
            <div className="co-header__divider" />
            <span className="co-header__tag">Mission Control</span>
            <div className="co-header__status">
              <span className={`co-header__dot${liveCount > 0 ? " co-header__dot--live" : ""}`} />
              <span className="co-header__status-text">
                {liveCount > 0 ? `${liveCount} EN VIVO` : "STANDBY"}
              </span>
            </div>
          </div>
          <div className="co-header__right">
            <span className="co-header__clock">
              {now.toLocaleDateString("es-AR", { day: "2-digit", month: "short", year: "numeric" }).toUpperCase()}
            </span>
            <nav className={`co-header__nav${mobileNav ? " co-header__nav--open" : ""}`} aria-label="Navegacion principal">
              <Link to="/request" className="co-header__link">Pedir Grua</Link>
              <Link to="/tracking" className="co-header__link">Tracking</Link>
              <Link to="/feedback" className="co-header__link">Opiniones</Link>
            </nav>
            <button
              type="button"
              className="co-header__hamburger"
              onClick={() => setMobileNav((v) => !v)}
              aria-label="Menu de navegacion"
              aria-expanded={mobileNav}
            >
              <svg width="18" height="18" viewBox="0 0 18 18" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round">
                <path d="M3 5h12M3 9h12M3 13h12" />
              </svg>
            </button>
            <button type="button" className="co-header__logout" onClick={doLogout} aria-label="Cerrar sesion">Salir</button>
          </div>
        </div>
      </motion.header>

      <main className="co-main">
        {/* ── Hero section ── */}
        <section className="co-hero">
          <NeuralGrid />
          <div className="co-hero__wrap">
            <motion.div
              className="co-hero__text"
              initial={{ opacity: 0, y: 20 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.7, delay: 0.1, ease }}
            >
              <h1 className="co-hero__title">
                Centro de<br />Operaciones
              </h1>
              <p className="co-hero__sub">
                Despachos, flota y metricas en tiempo real
              </p>
            </motion.div>

            {/* ── KPIs ── */}
            <motion.div
              className="co-kpis"
              initial={{ opacity: 0, y: 20 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.7, delay: 0.25, ease }}
            >
              <div className="co-kpi">
                <span className="co-kpi__label">Despachos</span>
                <AnimN value={dispatches.length} className="co-kpi__value" />
              </div>
              <div className={`co-kpi${liveCount > 0 ? " co-kpi--active" : ""}`}>
                <span className="co-kpi__label">En curso</span>
                <AnimN value={liveCount} className="co-kpi__value co-kpi__value--live" />
              </div>
              <div className="co-kpi">
                <span className="co-kpi__label">Sin asignar</span>
                <AnimN value={pendingCount} className={`co-kpi__value${pendingCount > 0 ? " co-kpi__value--urgent" : ""}`} />
              </div>
              <div className="co-kpi">
                <span className="co-kpi__label">Gruas conectadas</span>
                <AnimN value={unitCount} className="co-kpi__value" />
                <span className="co-kpi__indicator"><IconSignal /> EN LINEA</span>
              </div>
            </motion.div>
          </div>
        </section>

        {error && (
          <div className="co-wrap">
            <div className="co-error">{error}</div>
          </div>
        )}

        {/* ── Map ── */}
        <div className="co-wrap">
          <Reveal>
            <section className="co-panel co-panel--map">
              <div className="co-panel__header">
                <div className="co-panel__title-group">
                  <h2 className="co-panel__title">Flota en vivo</h2>
                  <span className="co-panel__badge">
                    <span className={`co-panel__dot${unitCount > 0 ? " co-panel__dot--on" : ""}`} />
                    {unitCount > 0 ? `${unitCount} unidades` : "sin unidades"}
                  </span>
                </div>
                <span className="co-panel__meta">MAPA EN TIEMPO REAL</span>
              </div>
              <div className="co-panel__body co-panel__body--flush">
                <LiveMap
                  sseUrl={fleetPositionsUrl()}
                  height={420}
                  incidents={incidents}
                  onUnitCount={setUnitCount}
                  focusUnit={focusUnit}
                />
              </div>
            </section>
          </Reveal>
        </div>

        {/* ── Main grid ── */}
        <div className="co-wrap">
          <div className="co-grid">
            {/* ── Dispatch log ── */}
            <Reveal className="co-grid__main">
              <section className="co-panel">
                <div className="co-panel__header">
                  <div className="co-panel__title-group">
                    <h2 className="co-panel__title">Registro de despachos</h2>
                    <span className="co-panel__count">{dispatches.length}</span>
                  </div>
                  <span className="co-panel__meta">DISPATCH LOG</span>
                </div>
                <div className="co-panel__body co-panel__body--flush">
                  <div className="co-tbl-scroll">
                    <table className="co-tbl">
                      <thead>
                        <tr>
                          <th>ID</th>
                          <th>Vehiculo</th>
                          <th>Estado</th>
                          <th>Tiempo</th>
                          <th>Fecha</th>
                          <th></th>
                        </tr>
                      </thead>
                      <tbody>
                        <AnimatePresence>
                          {sorted.map((d, i) => (
                            <DispatchRow
                              key={d.id}
                              d={d}
                              index={i}
                              expanded={expanded === d.id}
                              offers={expanded === d.id ? offers : []}
                              events={expanded === d.id ? events : []}
                              loadingOffers={expanded === d.id && loadingOffers}
                              onToggle={() => toggleOffers(d.id)}
                              onCancel={() => cancel(d.id)}
                              onAdvance={(to: string) => advance(d.id, to)}
                              onLocate={() => handleRowLocate(d)}
                              t={t}
                            />
                          ))}
                        </AnimatePresence>
                      </tbody>
                    </table>
                    {sorted.length === 0 && (
                      <div className="co-tbl__empty">Sin despachos activos</div>
                    )}
                  </div>
                </div>
              </section>
            </Reveal>

            {/* ── Sidebar ── */}
            <div className="co-grid__side">
              {/* Accounting */}
              <Reveal delay={0.1}>
                <section className="co-panel">
                  <div className="co-panel__header">
                    <h2 className="co-panel__title">Balance</h2>
                    <span className="co-panel__meta">FINANCIALS</span>
                  </div>
                  <div className="co-panel__body">
                    {accounting.map((a) => (
                      <div className="co-acct" key={a.name}>
                        <div className="co-acct__row">
                          <span className="co-acct__name">{a.name}<small>{t(a.countKey)}</small></span>
                          <span className="co-acct__amount">{a.cost}</span>
                        </div>
                        <div className="co-acct__bar"><i style={{ width: `${a.pct}%` }} /></div>
                      </div>
                    ))}
                  </div>
                  <div className="co-balance">
                    <div className="co-balance__item co-balance__item--ok">
                      <span className="co-balance__label">Liquidado</span>
                      <span className="co-balance__value">{balance.settled}</span>
                    </div>
                    <div className="co-balance__item co-balance__item--bad">
                      <span className="co-balance__label">Pendiente</span>
                      <span className="co-balance__value">{balance.pending}</span>
                    </div>
                  </div>
                </section>
              </Reveal>

              {/* Reviews */}
              {reviewStats && (
                <Reveal delay={0.2}>
                  <section className="co-panel">
                    <div className="co-panel__header">
                      <h2 className="co-panel__title">Satisfaccion</h2>
                      <span className="co-panel__meta">FEEDBACK</span>
                    </div>
                    <div className="co-panel__body">
                      <MoodGauge
                        percentage={
                          reviewStats.total > 0
                            ? Math.round((reviewStats.positive / reviewStats.total) * 100)
                            : 0
                        }
                      />
                      <p className="co-feedback__summary">
                        {reviewStats.total} opiniones · avg {reviewStats.avg_score.toFixed(1)}/5
                      </p>

                      {reviewStats.top_tags.length > 0 && (
                        <div className="co-tags">
                          {reviewStats.top_tags.slice(0, 4).map((tag) => {
                            const maxCount = reviewStats.top_tags[0]?.count ?? 1;
                            const pct = Math.round((tag.count / maxCount) * 100);
                            return (
                              <div className="co-tag" key={tag.tag}>
                                <span className="co-tag__name">{tag.tag}</span>
                                <div className="co-tag__bar"><i style={{ width: `${pct}%` }} /></div>
                                <span className="co-tag__count">{tag.count}</span>
                              </div>
                            );
                          })}
                        </div>
                      )}

                      {topSuggestions.length > 0 && (
                        <div className="co-suggestions">
                          <span className="co-suggestions__title">Sugerencias</span>
                          {topSuggestions.map((s) => (
                            <div key={s.id} className="co-suggestion">
                              <span className="co-suggestion__text">{s.message}</span>
                              <span className="co-suggestion__votes">{s.votes}</span>
                            </div>
                          ))}
                        </div>
                      )}
                    </div>
                  </section>
                </Reveal>
              )}
            </div>
          </div>
        </div>
      </main>

      <footer className="co-footer">
        <div className="co-wrap co-footer__inner">
          <span className="co-footer__text">Remo Operations Console</span>
          <span className="co-footer__version">v1.0 · 2026</span>
        </div>
      </footer>
    </div>
  );
}

/* ── Dispatch row ── */
function DispatchRow({
  d, index, expanded, offers, events, loadingOffers, onToggle, onCancel, onAdvance, onLocate, t,
}: {
  d: DispatchResponse; index: number; expanded: boolean;
  offers: OfferHistoryEntry[]; events: DispatchEventResponse[]; loadingOffers: boolean;
  onToggle: () => void; onCancel: () => void; onAdvance: (to: string) => void; onLocate: () => void;
  t: (k: string) => string;
}) {
  const cls = STATUS_CLASS[d.status] ?? "off";
  const stateMap: Record<string, string> = { live: "active", ok: "done", off: "expired" };
  const stateClass = stateMap[cls] ?? "expired";
  const cancellable = CANCELLABLE.has(d.status);
  const nextStatus = NEXT_STATUS[d.status];
  const nextLabel = nextStatus ? NEXT_LABEL[nextStatus] : null;
  const isLive = cls === "live";
  const date = new Date(d.dttm_created).toLocaleDateString("es-AR", { day: "2-digit", month: "short" });

  return (
    <>
      <motion.tr
        className={`co-row co-row--${stateClass}`}
        onClick={onToggle}
        initial={{ opacity: 0, x: -8 }}
        animate={{ opacity: 1, x: 0 }}
        transition={{ duration: 0.3, delay: index * 0.03, ease }}
        layout
      >
        <td className="co-row__id">{d.id.slice(0, 8)}</td>
        <td className="co-row__veh">
          <strong>{d.vehicle.plate}</strong>
          <small>{d.vehicle.class}</small>
        </td>
        <td>
          <span className={`co-badge co-badge--${cls}`}>
            <span className="co-badge__dot" />
            {d.status.replace(/_/g, " ")}
          </span>
        </td>
        <td className="co-row__elapsed">{isLive ? elapsed(d.dttm_created) : "\u2014"}</td>
        <td className="co-row__date">{date}</td>
        <td className="co-row__actions">
          {d.assigned_unit_id && (
            <button className="co-btn-icon" title="Ver en mapa" onClick={(e) => { e.stopPropagation(); onLocate(); }}>
              <IconLocate />
            </button>
          )}
          {nextLabel && (
            <button className="co-btn-advance" onClick={(e) => { e.stopPropagation(); onAdvance(nextStatus); }}>
              {nextLabel}
            </button>
          )}
          {cancellable && (
            <button className="co-btn-cancel" onClick={(e) => { e.stopPropagation(); onCancel(); }}>
              {t("co.cancel")}
            </button>
          )}
        </td>
      </motion.tr>
      <AnimatePresence>
        {expanded && (
          <motion.tr
            className="co-expand-row"
            initial={{ opacity: 0 }}
            animate={{ opacity: 1 }}
            exit={{ opacity: 0 }}
            transition={{ duration: 0.25 }}
          >
            <td colSpan={6}>
              <div className="co-expand">
                {/* ── Assigned unit + operator ── */}
                {(d.assigned_unit_plate || d.assigned_operator_email) && (
                  <div className="co-detail-section">
                    {d.assigned_unit_plate && (
                      <div className="co-detail-row">
                        <span className="co-detail-label">{t("co.detailUnit")}</span>
                        <span className="co-detail-value m">{d.assigned_unit_plate}</span>
                      </div>
                    )}
                    {d.assigned_operator_email && (
                      <div className="co-detail-row">
                        <span className="co-detail-label">{t("co.detailOperator")}</span>
                        <span className="co-detail-value">{d.assigned_operator_email}</span>
                      </div>
                    )}
                  </div>
                )}

                {/* ── Timeline ── */}
                <span className="co-expand__title">{t("co.detailEvents")}</span>
                {loadingOffers && <p className="co-expand__msg">{t("co.offersLoading")}</p>}
                {!loadingOffers && events.length === 0 && <p className="co-expand__msg">{t("co.detailNoEvents")}</p>}
                {!loadingOffers && events.length > 0 && (
                  <div className="co-timeline">
                    {events.map((ev, i) => (
                      <div key={i} className="co-timeline-item">
                        <span className="co-timeline-dot" />
                        <div className="co-timeline-content">
                          <span className="co-timeline-status">{ev.from_status.replace(/_/g, " ")} → {ev.to_status.replace(/_/g, " ")}</span>
                          <span className="co-timeline-meta">{ev.actor_role} · {new Date(ev.dttm_created).toLocaleString("es-AR")}</span>
                        </div>
                      </div>
                    ))}
                  </div>
                )}

                {/* ── Photos ── */}
                {d.photos && d.photos.length > 0 && (
                  <>
                    <span className="co-expand__title">{t("co.detailPhotos")}</span>
                    <div className="co-photos">
                      {d.photos.map((p: any, i: number) => (
                        <div key={i} className="co-photo-thumb">
                          {p.data ? (
                            <img src={`data:${p.mime_type};base64,${p.data}`} alt={p.description || "foto"} />
                          ) : (
                            <span className="co-photo-desc">{p.description || "Foto"}</span>
                          )}
                        </div>
                      ))}
                    </div>
                  </>
                )}

                {/* ── Offers ── */}
                <span className="co-expand__title">{t("co.offersTitle")}</span>
                {loadingOffers && <p className="co-expand__msg">{t("co.offersLoading")}</p>}
                {!loadingOffers && offers.length === 0 && <p className="co-expand__msg">{t("co.offersNone")}</p>}
                {!loadingOffers && offers.length > 0 && (
                  <table className="co-expand__tbl">
                    <thead>
                      <tr><th>{t("co.offerUnit")}</th><th>{t("co.offerOutcome")}</th><th>{t("co.offerAt")}</th><th>{t("co.offerResp")}</th></tr>
                    </thead>
                    <tbody>
                      {offers.map((o) => (
                        <tr key={o.offer_id}>
                          <td>{o.unit_id.slice(0, 8)}</td>
                          <td><span className={`co-outcome co-outcome--${o.outcome}`}>{o.outcome}</span></td>
                          <td>{new Date(o.offered_at).toLocaleTimeString()}</td>
                          <td>{o.responded_at ? new Date(o.responded_at).toLocaleTimeString() : "\u2014"}</td>
                        </tr>
                      ))}
                    </tbody>
                  </table>
                )}
              </div>
            </td>
          </motion.tr>
        )}
      </AnimatePresence>
    </>
  );
}
