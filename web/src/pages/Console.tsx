import { useCallback, useEffect, useState } from "react";
import Header from "../components/Header";
import { useToast } from "../components/Toast";
import { useLang } from "../i18n";
import { accounting, balance } from "../data";
import {
  fetchDispatches,
  fetchDispatchOffers,
  transitionDispatch,
  fleetPositionsUrl,
  type DispatchResponse,
  type OfferHistoryEntry,
} from "../api";
import LiveMap from "../components/LiveMap";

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

const CANCELLABLE = new Set([
  "requested", "offered", "assigned", "on_route", "on_site", "towing",
]);

export default function Console() {
  const { t } = useLang();
  const { toast } = useToast();
  const [dispatches, setDispatches] = useState<DispatchResponse[]>([]);
  const [expanded, setExpanded] = useState<string | null>(null);
  const [offers, setOffers] = useState<OfferHistoryEntry[]>([]);
  const [loadingOffers, setLoadingOffers] = useState(false);
  const [error, setError] = useState("");

  const load = useCallback(async () => {
    try {
      setDispatches(await fetchDispatches());
      setError("");
    } catch (e: unknown) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  const toggleOffers = async (id: string) => {
    if (expanded === id) {
      setExpanded(null);
      return;
    }
    setExpanded(id);
    setLoadingOffers(true);
    try {
      setOffers(await fetchDispatchOffers(id));
    } catch {
      setOffers([]);
    } finally {
      setLoadingOffers(false);
    }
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
            <div className="kpi"><span className="lbl">{t("co.kLive")}</span><span className="n live">{dispatches.filter((d) => STATUS_CLASS[d.status] === "live").length}</span><span className="d">{t("co.kNow")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kSla")}</span><span className="n">—</span><span className="d">{t("co.kTarget")}</span></div>
          </div>

          {error && <p className="ms-error">{error}</p>}

          <div className="panel">
            <div className="panel-h"><h2>Fleet Map</h2></div>
            <LiveMap sseUrl={fleetPositionsUrl()} height={400} />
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
                        <th>{t("co.colDate")}</th>
                        <th></th>
                      </tr>
                    </thead>
                    <tbody>
                      {dispatches.map((d) => (
                        <DispatchRow
                          key={d.id}
                          d={d}
                          expanded={expanded === d.id}
                          offers={expanded === d.id ? offers : []}
                          loadingOffers={expanded === d.id && loadingOffers}
                          onToggle={() => toggleOffers(d.id)}
                          onCancel={() => cancel(d.id)}
                          t={t}
                        />
                      ))}
                    </tbody>
                  </table>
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
  t,
}: {
  d: DispatchResponse;
  expanded: boolean;
  offers: OfferHistoryEntry[];
  loadingOffers: boolean;
  onToggle: () => void;
  onCancel: () => void;
  t: (k: string) => string;
}) {
  const cls = STATUS_CLASS[d.status] ?? "off";
  const cancellable = CANCELLABLE.has(d.status);
  const date = new Date(d.dttm_created).toLocaleDateString();

  return (
    <>
      <tr className="co-row" onClick={onToggle} style={{ cursor: "pointer" }}>
        <td className="id">{d.id.slice(0, 8)}</td>
        <td className="veh">{d.vehicle.plate}</td>
        <td>
          <span className={`st ${cls}`}><span className="dot"></span>{d.status}</span>
        </td>
        <td>{date}</td>
        <td className="co-actions">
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
          <td colSpan={5}>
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
