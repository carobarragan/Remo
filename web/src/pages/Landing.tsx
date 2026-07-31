import { Link } from "react-router-dom";
import Header from "../components/Header";
import { useLang } from "../i18n";

export default function Landing() {
  const { t } = useLang();
  return (
    <div className="page-landing">
      <Header tag="DISPATCH" />
      <main id="top">
        <section className="hero">
          <div className="wrap">
            <div className="doc-meta">
              <span>{t("ln.meta")}</span>
              <span className="m">−34.6037, −58.3816 · AMBA</span>
            </div>

            <h1>{t("ln.title")}</h1>

            <div className="hero-foot">
              <p className="lead">{t("ln.sub")}</p>
              <div className="cta-row">
                <Link className="btn btn-primary" to="/request">
                  {t("ln.cta1")}<span className="arrow" aria-hidden="true">→</span>
                </Link>
                <a className="btn btn-ghost" href="#engine">{t("ln.cta2")}</a>
              </div>
            </div>

            <div className="strip" aria-label="Live dispatch preview">
              <div className="strip-top">
                <span className="lbl">{t("ln.stripTitle")}</span>
                <span className="st-r">
                  <span className="live" aria-hidden="true"></span>
                  <span className="lbl">{t("ln.stripStatus")}</span>
                </span>
              </div>
              <div className="track" role="img" aria-label="Route from incident to assigned unit">
                <svg viewBox="0 0 1000 46" preserveAspectRatio="none" aria-hidden="true">
                  <path className="route" d="M28 23 C 260 23, 300 14, 520 16 S 850 20, 972 21" />
                  <circle className="p-ring" cx="28" cy="23" r="8" />
                  <circle className="p-ink" cx="28" cy="23" r="3.6" />
                  <circle className="beacon" cx="972" cy="21" r="9" />
                  <circle className="p-acc" cx="972" cy="21" r="4.4" />
                </svg>
              </div>
              <div className="cells">
                <div className="cell">
                  <span className="lbl">{t("ln.cInc")}</span>
                  <span className="val m">−34.6037, −58.3816</span>
                  <span className="sub">{t("ln.cIncSub")}</span>
                </div>
                <div className="cell">
                  <span className="lbl">{t("ln.cVeh")}</span>
                  <span className="val">{t("ln.cVehVal")}</span>
                  <span className="sub">{t("ln.cVehSub")}</span>
                </div>
                <div className="cell">
                  <span className="lbl">{t("ln.cUnit")}</span>
                  <span className="val">{t("ln.cUnitVal")}</span>
                  <span className="sub">{t("ln.cUnitSub")}</span>
                </div>
                <div className="cell eta">
                  <span className="lbl">ETA</span>
                  <span className="val">4 min</span>
                  <span className="sub">{t("ln.cEtaSub")}</span>
                </div>
              </div>
            </div>
          </div>
        </section>

        <section className="blk" id="flow">
          <div className="wrap blk-in">
            <div className="rail"><span className="sec-no">§01</span><span className="sec-nm">{t("ln.railFlow")}</span></div>
            <div className="content">
              <h2>{t("ln.flowTitle")}</h2>
              <div className="rows">
                <div className="row"><span className="rn">01</span><div><h3>{t("ln.s1t")}</h3><p>{t("ln.s1d")}</p></div></div>
                <div className="row"><span className="rn">02</span><div><h3>{t("ln.s2t")}</h3><p>{t("ln.s2d")}</p></div></div>
                <div className="row"><span className="rn">03</span><div><h3>{t("ln.s3t")}</h3><p>{t("ln.s3d")}</p></div></div>
              </div>
            </div>
          </div>
        </section>

        <section className="blk" id="engine">
          <div className="wrap blk-in">
            <div className="rail"><span className="sec-no">§02</span><span className="sec-nm">{t("ln.railEngine")}</span></div>
            <div className="content">
              <h2>{t("ln.engineTitle")}</h2>
              <p className="lead">{t("ln.engineBody")}</p>
              <div className="rows">
                <div className="row"><span className="rk" aria-hidden="true"></span><div><h3>{t("ln.f1t")}</h3><p>{t("ln.f1d")}</p></div></div>
                <div className="row"><span className="rk" aria-hidden="true"></span><div><h3>{t("ln.f2t")}</h3><p>{t("ln.f2d")}</p></div></div>
                <div className="row"><span className="rk" aria-hidden="true"></span><div><h3>{t("ln.f3t")}</h3><p>{t("ln.f3d")}</p></div></div>
              </div>
              <div className="stats">
                <div className="stat"><div className="n">≤20</div><div className="t">{t("ln.st1")}</div></div>
                <div className="stat"><div className="n">1</div><div className="t">{t("ln.st2")}</div></div>
                <div className="stat"><div className="n">4</div><div className="t">{t("ln.st3")}</div></div>
              </div>
            </div>
          </div>
        </section>

        <section className="blk" id="coverage">
          <div className="wrap blk-in">
            <div className="rail"><span className="sec-no">§03</span><span className="sec-nm">{t("ln.railCov")}</span></div>
            <div className="content">
              <h2>{t("ln.covTitle")}</h2>
              <p className="lead">{t("ln.covBody")}</p>
              <div className="coords" aria-label="Test coordinates">
                <div className="coord"><span className="place">{t("ln.c1")}</span><span className="ll">−34.6037, −58.3816</span></div>
                <div className="coord"><span className="place">{t("ln.c2")}</span><span className="ll">−34.4870, −58.5240</span></div>
                <div className="coord"><span className="place">{t("ln.c3")}</span><span className="ll">−34.6510, −58.3630</span></div>
                <div className="coord"><span className="place">{t("ln.c4")}</span><span className="ll">−34.6530, −58.6190</span></div>
              </div>
            </div>
          </div>
        </section>
      </main>

      <footer>
        <div className="wrap foot">
          <p className="note">{t("ln.foot")}</p>
          <span className="sig">Remo — Dispatch Engine · 2026</span>
        </div>
      </footer>
    </div>
  );
}
