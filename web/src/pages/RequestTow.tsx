import { useState, useEffect, type FormEvent } from "react";
import { Link } from "react-router-dom";
import { MapContainer, TileLayer, Marker, useMapEvents, useMap } from "react-leaflet";
import L from "leaflet";
import "leaflet/dist/leaflet.css";
import Header from "../components/Header";
import { useLang } from "../i18n";
import { createDispatch, fetchCandidates, getToken, type CandidateResponse, type DispatchResponse } from "../api";

// Fix default marker icon (leaflet + bundlers issue)
import markerIcon2x from "leaflet/dist/images/marker-icon-2x.png";
import markerIcon from "leaflet/dist/images/marker-icon.png";
import markerShadow from "leaflet/dist/images/marker-shadow.png";
L.Icon.Default.mergeOptions({ iconRetinaUrl: markerIcon2x, iconUrl: markerIcon, shadowUrl: markerShadow });

interface Form {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  incident_lat: number;
  incident_lon: number;
}

const CLASSES = ["car", "motorcycle", "heavy_vehicle"];
const FUELS = ["combustion", "electric", "plugin_hybrid"];
const DRIVETRAINS = ["fwd", "rwd", "awd"];
const TRANSMISSIONS = ["manual", "automatic"];

function ClickHandler({ onMove }: { onMove: (lat: number, lon: number) => void }) {
  useMapEvents({ click: (e) => onMove(e.latlng.lat, e.latlng.lng) });
  return null;
}

function FlyTo({ lat, lon }: { lat: number; lon: number }) {
  const map = useMap();
  useEffect(() => { map.flyTo([lat, lon], map.getZoom()); }, [lat, lon, map]);
  return null;
}

export default function RequestTow() {
  const { t } = useLang();
  const [form, setForm] = useState<Form>({
    plate: "AB 123 CD",
    class: "car",
    fuel: "electric",
    drivetrain: "awd",
    transmission: "automatic",
    low_clearance: false,
    incident_lat: -34.6037,
    incident_lon: -58.3816,
  });
  const [busy, setBusy] = useState(false);
  const [result, setResult] = useState<DispatchResponse | null>(null);
  const [candidates, setCandidates] = useState<CandidateResponse[]>([]);
  const [candLoading, setCandLoading] = useState(false);
  const [err, setErr] = useState("");
  const [candErr, setCandErr] = useState("");
  const [gpsLoading, setGpsLoading] = useState(false);
  const [gpsErr, setGpsErr] = useState("");
  const hasToken = !!getToken();

  const set = <K extends keyof Form>(k: K, v: Form[K]) => setForm((f) => ({ ...f, [k]: v }));

  function useMyLocation() {
    if (!navigator.geolocation) { setGpsErr(t("rq.gpsError")); return; }
    setGpsLoading(true);
    setGpsErr("");
    navigator.geolocation.getCurrentPosition(
      (pos) => {
        set("incident_lat", parseFloat(pos.coords.latitude.toFixed(4)));
        set("incident_lon", parseFloat(pos.coords.longitude.toFixed(4)));
        setGpsLoading(false);
      },
      () => { setGpsErr(t("rq.gpsError")); setGpsLoading(false); }
    );
  }

  function onMapClick(lat: number, lon: number) {
    set("incident_lat", parseFloat(lat.toFixed(4)));
    set("incident_lon", parseFloat(lon.toFixed(4)));
  }

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setErr("");
    setResult(null);
    setCandidates([]);
    setCandErr("");
    try {
      const dispatch = await createDispatch(form);
      setResult(dispatch);
      setCandLoading(true);
      try {
        setCandidates(await fetchCandidates(dispatch.id));
      } catch {
        setCandErr(t("rq.candError"));
      } finally {
        setCandLoading(false);
      }
    } catch (ex) {
      setErr(ex instanceof Error ? ex.message : String(ex));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="page-request">
      <Header tag="REQUEST" />

      <main>
        <div className="rq-hero wrap">
          <div className="rq-hero-text">
            <p className="lbl">{t("rq.demoNote")}</p>
            <h1>{t("rq.title")}</h1>
            <p className="sub">{t("rq.subtitle")}</p>
          </div>
          {!hasToken && (
            <p className="rq-banner">
              {t("rq.needLogin")} <Link to="/login">{t("rq.needLoginLink")}</Link>
            </p>
          )}
        </div>

        <div className="rq-body wrap">
          <form className="rq-form" onSubmit={submit}>
            {/* 01 — Vehicle */}
            <div className="rq-section" style={{ "--i": 0 } as React.CSSProperties}>
              <div className="rq-sec-head">
                <span className="rq-sec-no m">01</span>
                <span className="rq-sec-nm lbl">{t("rq.plate")}</span>
              </div>
              <div className="rq-field-full">
                <input value={form.plate} onChange={(e) => set("plate", e.target.value)} placeholder="AA 000 BB" />
              </div>
            </div>

            <div className="rq-section" style={{ "--i": 1 } as React.CSSProperties}>
              <div className="rq-sec-head">
                <span className="rq-sec-no m">02</span>
                <span className="rq-sec-nm lbl">{t("rq.class")}</span>
              </div>
              <div className="rq-grid4">
                <div className="rq-field">
                  <label className="lbl">{t("rq.class")}</label>
                  <select value={form.class} onChange={(e) => set("class", e.target.value)}>
                    {CLASSES.map((o) => <option key={o} value={o}>{o}</option>)}
                  </select>
                </div>
                <div className="rq-field">
                  <label className="lbl">{t("rq.fuel")}</label>
                  <select value={form.fuel} onChange={(e) => set("fuel", e.target.value)}>
                    {FUELS.map((o) => <option key={o} value={o}>{o}</option>)}
                  </select>
                </div>
                <div className="rq-field">
                  <label className="lbl">{t("rq.drivetrain")}</label>
                  <select value={form.drivetrain} onChange={(e) => set("drivetrain", e.target.value)}>
                    {DRIVETRAINS.map((o) => <option key={o} value={o}>{o}</option>)}
                  </select>
                </div>
                <div className="rq-field">
                  <label className="lbl">{t("rq.transmission")}</label>
                  <select value={form.transmission} onChange={(e) => set("transmission", e.target.value)}>
                    {TRANSMISSIONS.map((o) => <option key={o} value={o}>{o}</option>)}
                  </select>
                </div>
              </div>
              <label className="rq-check">
                <input type="checkbox" checked={form.low_clearance} onChange={(e) => set("low_clearance", e.target.checked)} />
                {t("rq.low")}
              </label>
            </div>

            {/* 03 — Location */}
            <div className="rq-section rq-section-loc" style={{ "--i": 2 } as React.CSSProperties}>
              <div className="rq-sec-head">
                <span className="rq-sec-no m">03</span>
                <span className="rq-sec-nm lbl">{t("rq.loc")}</span>
              </div>
              <div className="rq-loc-bar">
                <button type="button" className="rq-gps-btn" onClick={useMyLocation} disabled={gpsLoading}>
                  <svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                    <circle cx="12" cy="12" r="4"/><path d="M12 2v4M12 18v4M2 12h4M18 12h4"/>
                  </svg>
                  {gpsLoading ? t("rq.gpsLoading") : t("rq.gps")}
                </button>
                <span className="rq-coords m">
                  {form.incident_lat.toFixed(4)}, {form.incident_lon.toFixed(4)}
                </span>
              </div>
              {gpsErr && <p className="msg error">{gpsErr}</p>}
              <p className="rq-map-hint">{t("rq.mapHint")}</p>
            </div>

            <button type="submit" className="rq-submit" disabled={busy}>
              {busy ? (
                <span className="rq-spinner" />
              ) : (
                <svg width="16" height="16" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round">
                  <path d="M5 12h14M12 5l7 7-7 7"/>
                </svg>
              )}
              {busy ? t("rq.sending") : t("rq.submit")}
            </button>
          </form>

          <div className="rq-map-col">
            <div className="rq-map-wrap">
              <div className="rq-map-head">
                <span className="lbl">{t("rq.loc")}</span>
                <span className="rq-map-live">
                  <span className="rq-dot-pulse" />
                  <span className="lbl">GPS</span>
                </span>
              </div>
              <div className="rq-map">
                <MapContainer center={[form.incident_lat, form.incident_lon]} zoom={14} scrollWheelZoom={true} style={{ height: "100%", width: "100%" }}>
                  <TileLayer
                    attribution='&copy; <a href="https://www.openstreetmap.org/copyright">OSM</a>'
                    url="https://{s}.tile.openstreetmap.org/{z}/{x}/{y}.png"
                  />
                  <Marker position={[form.incident_lat, form.incident_lon]} />
                  <ClickHandler onMove={onMapClick} />
                  <FlyTo lat={form.incident_lat} lon={form.incident_lon} />
                </MapContainer>
              </div>
            </div>
          </div>
        </div>

        {err && <div className="wrap"><p className="msg error">{err}</p></div>}

        {result && (
          <div className="rq-results wrap">
            <div className="rq-result-card rq-anim-up">
              <div className="rq-result-head">
                <div>
                  <span className="rq-result-badge">{result.status}</span>
                  <h2>{t("rq.resultTitle")}</h2>
                </div>
                <span className="rq-result-id m">{result.id}</span>
              </div>
              <div className="rq-result-body">
                <div className="rq-result-row">
                  <span className="rq-rk">{t("rq.reqTow")}</span>
                  <span className="rq-chips">
                    {result.vehicle.required_tow_types.map((x) => <span className="rq-chip" key={x}>{x}</span>)}
                  </span>
                </div>
                <div className="rq-result-row">
                  <span className="rq-rk">{t("rq.caps")}</span>
                  <span className="rq-chips">
                    {result.vehicle.capabilities_needed.length
                      ? result.vehicle.capabilities_needed.map((x) => <span className="rq-chip" key={x}>{x}</span>)
                      : <span className="rq-muted">—</span>}
                  </span>
                </div>
              </div>
            </div>

            <div className="rq-cand-card rq-anim-up" style={{ "--delay": "0.12s" } as React.CSSProperties}>
              <div className="rq-cand-head">
                <h2>{t("rq.candTitle")}</h2>
                {!candLoading && candidates.length > 0 && (
                  <span className="rq-cand-count m">{candidates.length}</span>
                )}
              </div>
              {candLoading && (
                <div className="rq-cand-loading">
                  <span className="rq-spinner" />
                  <span>{t("rq.candLoading")}</span>
                </div>
              )}
              {!candLoading && candErr && <p className="msg error">{candErr}</p>}
              {!candLoading && !candErr && candidates.length === 0 && <p className="rq-cand-empty">{t("rq.candNone")}</p>}
              {!candLoading && candidates.length > 0 && (
                <div className="rq-cand-list">
                  {candidates.map((c, i) => (
                    <div key={c.unit_id} className={`rq-cand-row ${i === 0 ? "rq-cand-best" : ""}`} style={{ "--j": i } as React.CSSProperties}>
                      <span className="rq-cand-rank m">{String(i + 1).padStart(2, "0")}</span>
                      <div className="rq-cand-info">
                        <span className="rq-cand-plate m">{c.plate}</span>
                        <span className="rq-chip">{c.tow_type}</span>
                      </div>
                      <span className="rq-cand-eta m">
                        {c.eta_seconds >= 60 ? `${Math.round(c.eta_seconds / 60)} ${t("rq.candMin")}` : `${c.eta_seconds} ${t("rq.candSec")}`}
                      </span>
                    </div>
                  ))}
                </div>
              )}
            </div>
          </div>
        )}
      </main>
    </div>
  );
}
