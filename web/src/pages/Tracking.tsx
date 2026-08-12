import { useState } from "react";
import Header from "../components/Header";
import TrackingMap from "../components/TrackingMap";
import { useLang } from "../i18n";

export default function Tracking() {
  const { t } = useLang();
  const [eta, setEta] = useState(12);

  return (
    <div className="page-tracking">
      <Header tag="TRACKING" rightExtra={<span className="head-extra m">{t("tr.trip")}</span>} />
      <main>
        <div className="wrap">
          <div className="status">
            <div>
              <span className="pill"><span className="live" aria-hidden="true"></span>{t("tr.pill")}</span>
              <h1>{t("tr.headline")}</h1>
            </div>
            <div className="eta-box">
              <div className="big">{eta} <span style={{ fontSize: "1.2rem" }}>{t("tr.min")}</span></div>
              <div className="cap">{t("tr.arrival")}</div>
            </div>
          </div>

          <div className="layout">
            <div className="panel">
              <div className="panel-h">
                <h2>{t("tr.mapTitle")}</h2>
                <div className="legend">
                  <span className="lg-tow"><i></i>{t("tr.lgTow")}</span>
                  <span className="lg-you"><i></i>{t("tr.lgYou")}</span>
                </div>
              </div>
              <TrackingMap onEta={setEta} />
            </div>

            <div className="stack">
              <div className="panel">
                <div className="panel-h"><h2>{t("tr.stepsTitle")}</h2></div>
                <div className="timeline">
                  <div className="timeline-bar">
                    <div className="timeline-fill timeline-fill--active" style={{ width: "55%" }} />
                    <span className="timeline-mark" style={{ left: "0%" }} />
                    <span className="timeline-mark" style={{ left: "25%" }} />
                    <span className="timeline-mark" style={{ left: "50%" }} />
                    <span className="timeline-mark" style={{ left: "75%" }} />
                    <span className="timeline-mark" style={{ left: "100%" }} />
                  </div>
                  <div className="timeline-labels">
                    <span className="m">{t("tr.st3t")}</span>
                    <span className="m" style={{ color: "var(--accent-txt)" }}>ETA {eta} {t("tr.min")}</span>
                  </div>
                  <div className="timeline-steps">
                    <div className="timeline-step timeline-step--done"><span className="m">14:02</span> {t("tr.st1t")}</div>
                    <div className="timeline-step timeline-step--done"><span className="m">14:05</span> {t("tr.st2t")}</div>
                    <div className="timeline-step timeline-step--active"><span className="m">—</span> {t("tr.st3t")}</div>
                    <div className="timeline-step"><span className="m">—</span> {t("tr.st4t")}</div>
                    <div className="timeline-step"><span className="m">—</span> {t("tr.st5t")}</div>
                  </div>
                </div>
              </div>

              <div className="panel">
                <div className="panel-h"><h2>{t("tr.driverTitle")}</h2></div>
                <div className="driver">
                  <div className="avatar" aria-hidden="true">MG</div>
                  <div className="info"><div className="nm">Martín G.</div><div className="rl m">TOW-07 · {t("tr.flatbed")}</div></div>
                  <div className="rating">4.9 / 5<small>{t("tr.trips")}</small></div>
                </div>
                <div className="actions">
                  <button type="button" className="primary"><span aria-hidden="true">✆</span> {t("tr.call")}</button>
                  <button type="button"><span aria-hidden="true">✉</span> {t("tr.msg")}</button>
                </div>
              </div>

              <div className="panel">
                <div className="panel-h"><h2>{t("tr.detTitle")}</h2></div>
                <div>
                  <div className="drow"><span className="k">{t("tr.detVeh")}</span><span className="v">Ford Ka<small>AB 123 CD · nafta</small></span></div>
                  <div className="drow"><span className="k">{t("tr.detLoc")}</span><span className="v">Obelisco, CABA<small className="m">−34.6037, −58.3816</small></span></div>
                  <div className="drow"><span className="k">{t("tr.detIns")}</span><span className="v">La Caja<small>{t("tr.detCov")}</small></span></div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </main>

      <footer>
        <div className="wrap foot">
          <p className="note">{t("tr.foot")}</p>
          <span className="sig">Remo — Live Tracking · 2026</span>
        </div>
      </footer>
    </div>
  );
}
