import { useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { useDriver } from "../contexts/DriverContext";
import { createVehicle } from "../api";

const INSURERS = ["La Caja", "Sancor Seguros", "Zurich", "Otra \u00b7 no tengo \u00b7 no s\u00e9"];

export default function DriverOnboarding() {
  const nav = useNavigate();
  const [searchParams] = useSearchParams();
  const { refreshVehicles, vehicles } = useDriver();

  const startStep = Number(searchParams.get("step")) || (vehicles.length > 0 ? 2 : 1);
  const [step, setStep] = useState(startStep);

  // Step 1 — vehicle
  const [plate, setPlate] = useState("");
  const [vClass, setVClass] = useState("car");
  const [fuel, setFuel] = useState("nafta");
  const [trans, setTrans] = useState("manual");
  const [saving, setSaving] = useState(false);

  // Step 2 — insurance
  const [insurer, setInsurer] = useState<string | null>(null);
  const [policyNumber, setPolicyNumber] = useState("");

  // Step 3 — emergency
  const [emergencyName, setEmergencyName] = useState("");
  const [emergencyPhone, setEmergencyPhone] = useState("");
  const [locationEnabled, setLocationEnabled] = useState(true);
  const [notificationsEnabled, setNotificationsEnabled] = useState(true);

  async function handleStep1() {
    if (!plate.trim() || saving) return;
    setSaving(true);
    try {
      await createVehicle({ plate: plate.toUpperCase(), vehicle_class: vClass, fuel, transmission: trans });
      await refreshVehicles();
      setStep(2);
    } catch { /* ignore */ }
    finally { setSaving(false); }
  }

  function handleStep2() {
    setStep(3);
  }

  function handleFinish() {
    if (locationEnabled) {
      navigator.geolocation?.getCurrentPosition(() => {}, () => {});
    }
    if (notificationsEnabled && "Notification" in window) {
      Notification.requestPermission().catch(() => {});
    }
    nav("/home", { replace: true });
  }

  return (
    <div className="dr-page dr-onboarding">
      {/* Step indicator */}
      <div className="dr-onboarding-step-label">
        PASO {step} DE 3
      </div>

      {step === 1 && (
        <>
          <div className="dr-onboarding-content">
            <h1 className="dr-onboarding-title">
              Cual es tu auto?
            </h1>
            <p className="dr-onboarding-subtitle">
              Necesitamos estos datos para saber que grua te sirve.
            </p>

            <div className="dr-onboarding-field-label">PATENTE</div>
            <input
              className="dr-onboarding-plate-input"
              value={plate}
              onChange={(e) => setPlate(e.target.value.toUpperCase())}
              placeholder="ABC 123"
              maxLength={10}
            />

            <div className="dr-onboarding-field-label">TIPO DE VEHICULO</div>
            <div className="dr-onboarding-vehicle-selects">
              <select value={vClass} onChange={(e) => setVClass(e.target.value)}>
                <option value="car">Auto</option>
                <option value="suv">SUV / Camioneta</option>
                <option value="motorcycle">Moto</option>
                <option value="truck">Utilitario</option>
              </select>
              <select value={fuel} onChange={(e) => setFuel(e.target.value)}>
                <option value="nafta">Nafta</option>
                <option value="diesel">Diesel</option>
                <option value="electric">Electrico</option>
                <option value="gnc">GNC</option>
              </select>
              <select value={trans} onChange={(e) => setTrans(e.target.value)}>
                <option value="manual">Manual</option>
                <option value="automatic">Automatico</option>
              </select>
            </div>

            <div className="dr-onboarding-explanation">
              Un auto con caja automatica o baja altura no se puede remolcar de cualquier manera. Con estos datos elegimos la grua correcta.
            </div>
          </div>
          <div className="dr-onboarding-bottom">
            <button
              className="dr-cta"
              onClick={handleStep1}
              disabled={!plate.trim() || saving}
            >
              Seguir
            </button>
          </div>
        </>
      )}

      {step === 2 && (
        <>
          <div className="dr-onboarding-content">
            <h1 className="dr-onboarding-title">
              Con que seguro estas?
            </h1>
            <p className="dr-onboarding-subtitle">
              Si tu poliza cubre el remolque, no pagas nada.
            </p>

            <div className="dr-onboarding-insurers">
              {INSURERS.map((ins) => (
                <button
                  key={ins}
                  className={`dr-onboarding-insurer ${insurer === ins ? "dr-onboarding-insurer--selected" : ""}`}
                  onClick={() => setInsurer(ins)}
                >
                  <div className="dr-onboarding-insurer-icon" />
                  <span>{ins}</span>
                  {insurer === ins && <span className="dr-onboarding-insurer-check">&#10003;</span>}
                </button>
              ))}
            </div>

            {insurer && insurer !== INSURERS[3] && (
              <>
                <div className="dr-onboarding-field-label">NUMERO DE POLIZA</div>
                <input
                  className="dr-onboarding-policy-input"
                  value={policyNumber}
                  onChange={(e) => setPolicyNumber(e.target.value)}
                  placeholder="88-402-119"
                />
                <button className="dr-onboarding-scan-btn">
                  Escanear la tarjeta del seguro
                </button>
              </>
            )}
          </div>
          <div className="dr-onboarding-bottom">
            <button className="dr-cta" onClick={handleStep2}>
              Seguir
            </button>
          </div>
        </>
      )}

      {step === 3 && (
        <>
          <div className="dr-onboarding-content">
            <h1 className="dr-onboarding-title">
              Para cuando sea grave
            </h1>

            {/* Emergency contact */}
            <div className="dr-onboarding-card">
              <div className="dr-onboarding-card-label">CONTACTO DE EMERGENCIA</div>
              <div className="dr-onboarding-contact-row">
                <div className="dr-onboarding-contact-avatar">👤</div>
                <div className="dr-onboarding-contact-info">
                  <input
                    className="dr-onboarding-contact-name"
                    value={emergencyName}
                    onChange={(e) => setEmergencyName(e.target.value)}
                    placeholder="Nombre"
                  />
                  <input
                    className="dr-onboarding-contact-phone"
                    value={emergencyPhone}
                    onChange={(e) => setEmergencyPhone(e.target.value)}
                    placeholder="11 3398 ····"
                  />
                </div>
              </div>
              <p className="dr-onboarding-contact-hint">
                Si tocas SOS, le llega tu ubicacion en vivo por mensaje.
              </p>
            </div>

            {/* Permissions */}
            <div className="dr-onboarding-toggle-row">
              <div className="dr-onboarding-toggle-icon">📍</div>
              <div className="dr-onboarding-toggle-info">
                <strong>Ubicacion</strong>
                <span>Solo mientras pedis una grua</span>
              </div>
              <button
                className={`dr-onboarding-toggle ${locationEnabled ? "dr-onboarding-toggle--on" : ""}`}
                onClick={() => setLocationEnabled(!locationEnabled)}
              >
                <span className="dr-onboarding-toggle-thumb" />
              </button>
            </div>

            <div className="dr-onboarding-toggle-row">
              <div className="dr-onboarding-toggle-icon">🔔</div>
              <div className="dr-onboarding-toggle-info">
                <strong>Avisos</strong>
                <span>Cuando la grua este por llegar</span>
              </div>
              <button
                className={`dr-onboarding-toggle ${notificationsEnabled ? "dr-onboarding-toggle--on" : ""}`}
                onClick={() => setNotificationsEnabled(!notificationsEnabled)}
              >
                <span className="dr-onboarding-toggle-thumb" />
              </button>
            </div>

            {/* Success hint */}
            <div className="dr-onboarding-success-hint">
              Listo. La proxima vez que tengas un problema, pedir la grua te va a llevar dos toques.
            </div>
          </div>
          <div className="dr-onboarding-bottom">
            <button className="dr-cta" onClick={handleFinish}>
              Empezar a usar Remo
            </button>
          </div>
        </>
      )}
    </div>
  );
}
