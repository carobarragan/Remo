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
    try {
      const dispatch = await createDispatch(form);
      setResult(dispatch);
      setCandLoading(true);
      try {
        setCandidates(await fetchCandidates(dispatch.id));
      } catch {
        /* candidates are optional — dispatch was already created */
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
        <div className="req-wrap">
          <p className="lbl">{t("rq.demoNote")}</p>
          <h1>{t("rq.title")}</h1>
          <p className="sub">{t("rq.subtitle")}</p>

          {!hasToken && (
            <p className="banner">
              {t("rq.needLogin")} <Link to="/login">{t("rq.needLoginLink")}</Link>
            </p>
          )}

          <form onSubmit={submit}>
            <div className="field">
              <label className="lbl">{t("rq.plate")}</label>
              <input value={form.plate} onChange={(e) => set("plate", e.target.value)} />
            </div>
            <div className="grid2">
              <div className="field">
                <label className="lbl">{t("rq.class")}</label>
                <select value={form.class} onChange={(e) => set("class", e.target.value)}>
                  {CLASSES.map((o) => <option key={o} value={o}>{o}</option>)}
                </select>
              </div>
              <div className="field">
                <label className="lbl">{t("rq.fuel")}</label>
                <select value={form.fuel} onChange={(e) => set("fuel", e.target.value)}>
                  {FUELS.map((o) => <option key={o} value={o}>{o}</option>)}
                </select>
              </div>
              <div className="field">
                <label className="lbl">{t("rq.drivetrain")}</label>
                <select value={form.drivetrain} onChange={(e) => set("drivetrain", e.target.value)}>
                  {DRIVETRAINS.map((o) => <option key={o} value={o}>{o}</option>)}
                </select>
              </div>
              <div className="field">
                <label className="lbl">{t("rq.transmission")}</label>
                <select value={form.transmission} onChange={(e) => set("transmission", e.target.value)}>
                  {TRANSMISSIONS.map((o) => <option key={o} value={o}>{o}</option>)}
                </select>
              </div>
            </div>
            <label className="check">
              <input type="checkbox" checked={form.low_clearance} onChange={(e) => set("low_clearance", e.target.checked)} />
              {t("rq.low")}
            </label>

            <div className="loc-section">
              <label className="lbl">{t("rq.loc")}</label>
              <div className="loc-actions">
                <button type="button" className="btn btn-gps" onClick={useMyLocation} disabled={gpsLoading}>
                  {gpsLoading ? t("rq.gpsLoading") : t("rq.gps")}
                </button>
                <span className="loc-coords">
                  {form.incident_lat.toFixed(4)}, {form.incident_lon.toFixed(4)}
                </span>
              </div>
              {gpsErr && <p className="msg error">{gpsErr}</p>}
              <p className="map-hint">{t("rq.mapHint")}</p>
              <div className="loc-map">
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

            <button type="submit" className="btn btn-primary" disabled={busy}>{busy ? t("rq.sending") : t("rq.submit")}</button>
          </form>

          {err && <p className="msg error">{err}</p>}

          {result && (
            <div className="result">
              <div className="panel-h"><h2>{t("rq.resultTitle")}</h2><span className="meta m">{result.id}</span></div>
              <div className="rrow"><span className="k">{t("rq.status")}</span><span className="v m">{result.status}</span></div>
              <div className="rrow">
                <span className="k">{t("rq.reqTow")}</span>
                <span className="chips">{result.vehicle.required_tow_types.map((x) => <span className="chip" key={x}>{x}</span>)}</span>
              </div>
              <div className="rrow">
                <span className="k">{t("rq.caps")}</span>
                <span className="chips">
                  {result.vehicle.capabilities_needed.length
                    ? result.vehicle.capabilities_needed.map((x) => <span className="chip" key={x}>{x}</span>)
                    : <span className="muted">—</span>}
                </span>
              </div>
            </div>
          )}

          {result && (
            <div className="result candidates-section">
              <div className="panel-h"><h2>{t("rq.candTitle")}</h2></div>
              {candLoading && <p className="muted">{t("rq.candLoading")}</p>}
              {!candLoading && candidates.length === 0 && <p className="muted">{t("rq.candNone")}</p>}
              {!candLoading && candidates.length > 0 && (
                <table className="cand-table">
                  <thead>
                    <tr>
                      <th>{t("rq.candPlate")}</th>
                      <th>{t("rq.candType")}</th>
                      <th>{t("rq.candEta")}</th>
                    </tr>
                  </thead>
                  <tbody>
                    {candidates.map((c, i) => (
                      <tr key={c.unit_id} className={i === 0 ? "best" : ""}>
                        <td className="m">{c.plate}</td>
                        <td><span className="chip">{c.tow_type}</span></td>
                        <td className="eta">{c.eta_seconds >= 60 ? `${Math.round(c.eta_seconds / 60)} ${t("rq.candMin")}` : `${c.eta_seconds} ${t("rq.candSec")}`}</td>
                      </tr>
                    ))}
                  </tbody>
                </table>
              )}
            </div>
          )}
        </div>
      </main>
    </div>
  );
}
