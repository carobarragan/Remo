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
                <div className="steps">
                  <div className="step done"><div className="marker"><span className="node"></span><span className="line"></span></div><div className="body"><h3>{t("tr.st1t")}</h3><div className="t">14:02</div></div></div>
                  <div className="step done"><div className="marker"><span className="node"></span><span className="line"></span></div><div className="body"><h3>{t("tr.st2t")}</h3><div className="t">14:05 · Plancha · TOW-07</div></div></div>
                  <div className="step active"><div className="marker"><span className="node"></span><span className="line"></span></div><div className="body"><h3>{t("tr.st3t")}</h3><div className="t">{t("tr.st3d")}</div></div></div>
                  <div className="step pending"><div className="marker"><span className="node"></span><span className="line"></span></div><div className="body"><h3>{t("tr.st4t")}</h3><div className="t">{t("tr.soon")}</div></div></div>
                  <div className="step pending"><div className="marker"><span className="node"></span><span className="line"></span></div><div className="body"><h3>{t("tr.st5t")}</h3><div className="t">{t("tr.pend")}</div></div></div>
                </div>
              </div>

              <div className="panel">
                <div className="panel-h"><h2>{t("tr.driverTitle")}</h2></div>
                <div className="driver">
                  <div className="avatar" aria-hidden="true">MG</div>
                  <div className="info"><div className="nm">Martín G.</div><div className="rl m">TOW-07 · {t("tr.flatbed")}</div></div>
                  <div className="rating">4.9 ★<small>{t("tr.trips")}</small></div>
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
