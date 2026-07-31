import Header from "../components/Header";
import { useLang } from "../i18n";
import { dispatchRows, accounting, balance } from "../data";
import type { RowStatus } from "../types";

export default function Console() {
  const { t } = useLang();
  const statusLabel = (s: RowStatus): string =>
    ({ live: t("co.sLive"), ok: t("co.sDone"), late: t("co.sLate"), off: t("co.sCancel") }[s]);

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
            <div className="kpi"><span className="lbl">{t("co.kTotal")}</span><span className="n">342</span><span className="d"><span className="up">▲ 8%</span> {t("co.kVs")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kLive")}</span><span className="n live">5</span><span className="d">{t("co.kNow")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kEta")}</span><span className="n">27′</span><span className="d"><span className="up">▼ 3′</span> {t("co.kFaster")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kSla")}</span><span className="n">94%</span><span className="d">{t("co.kTarget")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kCost")}</span><span className="n">$8,64 M</span><span className="d">{t("co.kArs")}</span></div>
            <div className="kpi"><span className="lbl">{t("co.kBal")}</span><span className="n">$1,24 M</span><span className="d">{t("co.kPending")}</span></div>
          </div>

          <div className="grid">
            <div className="col">
              <div className="panel">
                <div className="panel-h"><h2>{t("co.volTitle")}</h2><span className="meta">{t("co.volMeta")}</span></div>
                <div className="chart">
                  <svg viewBox="0 0 620 132" preserveAspectRatio="none" role="img" aria-label="Daily dispatch volume, last 14 days">
                    <line x1="0" y1="112" x2="620" y2="112" stroke="var(--line)" strokeWidth="1" />
                    <line x1="0" y1="74" x2="620" y2="74" stroke="var(--line)" strokeWidth="1" />
                    <line x1="0" y1="36" x2="620" y2="36" stroke="var(--line)" strokeWidth="1" />
                    <path d="M0,86 L44,72 L89,90 L133,60 L177,66 L221,44 L266,52 L310,38 L354,58 L398,30 L442,46 L487,34 L531,50 L575,26 L620,40 L620,112 L0,112 Z" fill="var(--grid-fill)" />
                    <polyline points="0,86 44,72 89,90 133,60 177,66 221,44 266,52 310,38 354,58 398,30 442,46 487,34 531,50 575,26 620,40" fill="none" stroke="var(--accent)" strokeWidth="2" strokeLinejoin="round" strokeLinecap="round" />
                    <circle cx="575" cy="26" r="3.4" fill="var(--accent)" />
                  </svg>
                </div>
                <div className="chart-foot"><span>{t("co.volFrom")}</span><span>{t("co.volPeak")}</span><span>{t("co.volToday")}</span></div>
              </div>

              <div className="panel">
                <div className="panel-h"><h2>{t("co.dispTitle")}</h2><span className="meta">{t("co.dispMeta")}</span></div>
                <div className="tbl-scroll">
                  <table className="tbl">
                    <thead>
                      <tr>
                        <th>{t("co.colId")}</th>
                        <th>{t("co.colVeh")}</th>
                        <th>{t("co.colIns")}</th>
                        <th>{t("co.colEta")}</th>
                        <th>{t("co.colSt")}</th>
                        <th className="num">{t("co.colCost")}</th>
                      </tr>
                    </thead>
                    <tbody>
                      {dispatchRows.map((r) => (
                        <tr key={r.id}>
                          <td className="id">{r.id}</td>
                          <td className="veh">{r.veh}<small>{r.sub}</small></td>
                          <td>{r.insurer}</td>
                          <td className="num">
                            {r.status === "off" ? (
                              "—"
                            ) : r.act === null ? (
                              `${r.est} / —`
                            ) : (
                              <span className={r.sla === "bad" ? "sla-bad" : "sla-ok"}>{r.est} / {r.act}</span>
                            )}
                          </td>
                          <td>
                            <span className={`st ${r.status}`}><span className="dot"></span>{statusLabel(r.status)}</span>
                          </td>
                          <td className="num">{r.cost}</td>
                        </tr>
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
