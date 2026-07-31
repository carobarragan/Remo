import { useState, type FormEvent } from "react";
import { Link } from "react-router-dom";
import Header from "../components/Header";
import { useLang } from "../i18n";
import { createDispatch, getToken, type DispatchResponse } from "../api";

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
  const [err, setErr] = useState("");
  const hasToken = !!getToken();

  const set = <K extends keyof Form>(k: K, v: Form[K]) => setForm((f) => ({ ...f, [k]: v }));

  async function submit(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setErr("");
    setResult(null);
    try {
      setResult(await createDispatch(form));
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
              <div className="field">
                <label className="lbl">{t("rq.lat")}</label>
                <input type="number" step="0.0001" value={form.incident_lat} onChange={(e) => set("incident_lat", parseFloat(e.target.value))} />
              </div>
              <div className="field">
                <label className="lbl">{t("rq.lon")}</label>
                <input type="number" step="0.0001" value={form.incident_lon} onChange={(e) => set("incident_lon", parseFloat(e.target.value))} />
              </div>
            </div>
            <label className="check">
              <input type="checkbox" checked={form.low_clearance} onChange={(e) => set("low_clearance", e.target.checked)} />
              {t("rq.low")}
            </label>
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
        </div>
      </main>
    </div>
  );
}
