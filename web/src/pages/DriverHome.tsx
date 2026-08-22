import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useDriver } from "../contexts/DriverContext";
import { useAuth } from "../auth";
import { fetchMyHistory, createVehicle, type DispatchResponse } from "../api";

export default function DriverHome() {
  const { t } = useLang();
  const nav = useNavigate();
  const { user } = useAuth();
  const { vehicle, refreshVehicles } = useDriver();
  const [history, setHistory] = useState<DispatchResponse[]>([]);

  const [showForm, setShowForm] = useState(false);
  const [plate, setPlate] = useState("");
  const [vClass, setVClass] = useState("car");
  const [fuel, setFuel] = useState("nafta");
  const [trans, setTrans] = useState("manual");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    fetchMyHistory().then(setHistory).catch(() => {});
  }, []);

  async function handleAddVehicle() {
    setSaving(true);
    try {
      await createVehicle({ plate, vehicle_class: vClass, fuel, transmission: trans });
      await refreshVehicles();
      setShowForm(false);
    } catch { /* ignore */ }
    finally { setSaving(false); }
  }

  const greeting = user?.userId ? t("dr.greeting") : "";

  return (
    <div className="dr-page dr-home">
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
        <button className="dr-sos">{t("dr.sos")}</button>
      </header>

      <main className="dr-home-main">
        <p className="dr-home-greeting">{greeting}</p>
        <h1 className="dr-home-headline">{t("dr.needTow")}</h1>

        {vehicle ? (
          <div className="dr-home-vehicle-card">
            <div className="dr-home-vehicle-info">
              <strong>{vehicle.vehicle_class}</strong>
              <span>{vehicle.plate} · {vehicle.fuel} · {vehicle.transmission}</span>
            </div>
            <button className="dr-home-vehicle-change" onClick={() => setShowForm(true)}>
              {t("dr.change")}
            </button>
          </div>
        ) : (
          <div className="dr-home-no-vehicle">
            <p>{t("dr.noVehicle")}</p>
            <button className="dr-cta--secondary" onClick={() => setShowForm(true)}>
              {t("dr.addVehicle")}
            </button>
          </div>
        )}

        {showForm && (
          <div className="dr-home-vehicle-form">
            <input value={plate} onChange={(e) => setPlate(e.target.value)} placeholder="Patente" />
            <select value={vClass} onChange={(e) => setVClass(e.target.value)}>
              <option value="car">Auto</option>
              <option value="motorcycle">Moto</option>
              <option value="suv">SUV</option>
              <option value="truck">Camioneta</option>
            </select>
            <select value={fuel} onChange={(e) => setFuel(e.target.value)}>
              <option value="nafta">Nafta</option>
              <option value="diesel">Diesel</option>
              <option value="electric">Electrico</option>
            </select>
            <select value={trans} onChange={(e) => setTrans(e.target.value)}>
              <option value="manual">Manual</option>
              <option value="automatic">Automatico</option>
            </select>
            <button className="dr-cta" onClick={handleAddVehicle} disabled={saving || !plate}>
              {t("dr.addVehicle")}
            </button>
          </div>
        )}

        <div className="dr-home-actions">
          <button className="dr-cta dr-home-cta-main" onClick={() => nav("/request/chat")}>
            {t("dr.requestNow")}
          </button>
          <button className="dr-cta--secondary" onClick={() => nav("/request/chat?mode=free")}>
            {t("dr.talkToRemo")}
          </button>
        </div>

        {history.length > 0 && (
          <section className="dr-home-history">
            <h2>{t("dr.previousServices")}</h2>
            {history.map((h) => (
              <div key={h.id} className="dr-home-history-item">
                <span className="dr-home-history-location">
                  {h.incident_lat?.toFixed(2)}, {h.incident_lon?.toFixed(2)}
                </span>
                <span className="dr-home-history-date">
                  {new Date(h.dttm_created).toLocaleDateString("es-AR", { day: "2-digit", month: "short", year: "numeric" })}
                </span>
              </div>
            ))}
          </section>
        )}
      </main>
    </div>
  );
}
