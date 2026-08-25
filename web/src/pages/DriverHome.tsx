import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useAuth, getUserName } from "../auth";
import { useDriver } from "../contexts/DriverContext";
import { fetchMyHistory, createVehicle, type DispatchResponse } from "../api";

export default function DriverHome() {
  const { t } = useLang();
  const nav = useNavigate();
  const { logout } = useAuth();
  const { vehicle, vehicles, loading, refreshVehicles } = useDriver();
  const [history, setHistory] = useState<DispatchResponse[]>([]);
  const [menuOpen, setMenuOpen] = useState(false);

  const [showForm, setShowForm] = useState(false);
  const [plate, setPlate] = useState("");
  const [vClass, setVClass] = useState("car");
  const [fuel, setFuel] = useState("nafta");
  const [trans, setTrans] = useState("manual");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!loading && vehicles.length === 0) {
      nav("/onboarding", { replace: true });
      return;
    }
    fetchMyHistory().then(setHistory).catch(() => {});
  }, [loading, vehicles.length, nav]);

  async function handleAddVehicle() {
    setSaving(true);
    try {
      await createVehicle({ plate, vehicle_class: vClass, fuel, transmission: trans });
      await refreshVehicles();
      setShowForm(false);
    } catch { /* ignore */ }
    finally { setSaving(false); }
  }

  const vehicleLabel: Record<string, string> = {
    car: "Auto", suv: "SUV", motorcycle: "Moto", truck: "Camioneta",
  };

  return (
    <div className="dr-page dr-home">
      {/* Header: REMO + hamburger */}
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
        <button className="dr-header-menu" onClick={() => setMenuOpen(true)}>
          <svg width="22" height="16" viewBox="0 0 22 16" fill="none">
            <line x1="0" y1="1" x2="22" y2="1" stroke="currentColor" strokeWidth="2"/>
            <line x1="0" y1="8" x2="22" y2="8" stroke="currentColor" strokeWidth="2"/>
            <line x1="0" y1="15" x2="22" y2="15" stroke="currentColor" strokeWidth="2"/>
          </svg>
        </button>
      </header>

      {/* Side drawer menu */}
      {menuOpen && (
        <div className="dr-drawer-overlay" onClick={() => setMenuOpen(false)}>
          <nav className="dr-drawer" onClick={(e) => e.stopPropagation()}>
            <div className="dr-drawer-header">
              <span className="dr-logo">REMO</span>
              <button className="dr-drawer-close" onClick={() => setMenuOpen(false)}>✕</button>
            </div>
            <button className="dr-drawer-item" onClick={() => { setMenuOpen(false); nav("/onboarding?step=1"); }}>
              Mi vehiculo
            </button>
            <button className="dr-drawer-item" onClick={() => { setMenuOpen(false); nav("/onboarding?step=2"); }}>
              Mi seguro
            </button>
            <button className="dr-drawer-item" onClick={() => { setMenuOpen(false); nav("/onboarding?step=3"); }}>
              Contacto de emergencia
            </button>
            <div className="dr-drawer-spacer" />
            <button className="dr-drawer-item dr-drawer-item--danger" onClick={() => { logout(); nav("/"); }}>
              Cerrar sesion
            </button>
          </nav>
        </div>
      )}

      <main className="dr-home-main">
        {/* Greeting */}
        <p className="dr-home-greeting">{t("dr.greeting")} {getUserName()}</p>
        <h1 className="dr-home-headline">{t("dr.needTow")}</h1>

        {/* Vehicle card */}
        {vehicle ? (
          <div className="dr-home-vehicle-card">
            <div className="dr-home-vehicle-icon">🚗</div>
            <div className="dr-home-vehicle-info">
              <strong>{vehicleLabel[vehicle.vehicle_class] ?? vehicle.vehicle_class}</strong>
              <span>{vehicle.plate} &middot; {vehicle.fuel.toUpperCase()} &middot; {vehicle.transmission.toUpperCase()}</span>
            </div>
            <button className="dr-home-vehicle-change" onClick={() => setShowForm(true)}>
              CAMBIAR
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

        {/* Add/change vehicle form */}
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

        {/* Orange CTA card */}
        <button className="dr-home-cta-card" onClick={() => nav("/request/chat")}>
          <span className="dr-home-cta-kicker">RESPUESTA EN MINUTOS</span>
          <span className="dr-home-cta-title">
            {t("dr.requestNow")}
            <span className="dr-home-cta-arrow">&rarr;</span>
          </span>
        </button>

        {/* Hablar con Remo + SOS */}
        <div className="dr-home-secondary-row">
          <button className="dr-home-talk-btn" onClick={() => nav("/request/chat?mode=free")}>
            {t("dr.talkToRemo")}
          </button>
          <a href="tel:911" className="dr-sos">{t("dr.sos")}</a>
        </div>

        {/* History */}
        {history.length > 0 && (
          <section className="dr-home-history">
            <h2 className="dr-home-history-label">SERVICIOS ANTERIORES</h2>
            {history.map((h) => (
              <div key={h.id} className="dr-home-history-item">
                <div className="dr-home-history-left">
                  <span className="dr-home-history-location">
                    {h.incident_lat?.toFixed(2)}, {h.incident_lon?.toFixed(2)}
                  </span>
                  <span className="dr-home-history-meta">
                    {new Date(h.dttm_created).toLocaleDateString("es-AR", { day: "2-digit", month: "short", year: "numeric" }).toUpperCase()}
                    {h.assigned_unit_tow_type ? ` \u00b7 ${h.assigned_unit_tow_type.toUpperCase()}` : ""}
                  </span>
                </div>
                <span className="dr-home-history-price">
                  $ 0
                </span>
              </div>
            ))}
          </section>
        )}
      </main>
    </div>
  );
}
