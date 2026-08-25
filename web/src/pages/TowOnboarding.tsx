import { useState } from "react";
import { useNavigate, useSearchParams } from "react-router-dom";
import { useLang } from "../i18n";
import RadioCard from "../components/RadioCard";

const UNIT_TYPES = [
  { id: "plancha", titleKey: "to.typePlancha", descKey: "to.typePlanchaSub" },
  { id: "remolque", titleKey: "to.typeRemolque", descKey: "to.typeRemolqueSub" },
  { id: "pesada", titleKey: "to.typePesada", descKey: "to.typePesadaSub" },
];

export default function TowOnboarding() {
  const { t } = useLang();
  const nav = useNavigate();
  const [searchParams] = useSearchParams();

  const startStep = Number(searchParams.get("step")) || 1;
  const [step, setStep] = useState(startStep);

  // Step 1 — personal data
  const [name, setName] = useState("");
  const [cuit, setCuit] = useState("");
  const [company, setCompany] = useState("");

  // Step 2 — unit
  const [unitType, setUnitType] = useState<string | null>(null);
  const [plate, setPlate] = useState("");
  const [weight, setWeight] = useState("");
  const [hasWinch, setHasWinch] = useState(false);
  const [canLoadMotos, setCanLoadMotos] = useState(false);

  // Step 3 — papers
  const [license, setLicense] = useState<File | null>(null);
  const [insurance, setInsurance] = useState<File | null>(null);
  const [vtv, setVtv] = useState<File | null>(null);

  function handleStep1() {
    if (!name.trim() || !cuit.trim()) return;
    setStep(2);
  }

  function handleStep2() {
    if (!unitType || !plate.trim()) return;
    setStep(3);
  }

  function handleStep3() {
    setStep(4);
  }

  function handleFinish() {
    nav("/operator/review", { replace: true });
  }

  return (
    <div className="to-page to-onboarding">
      <div className="to-mono" style={{ marginBottom: 8 }}>
        {t("to.onboardingStep").replace("{n}", String(step))}
      </div>

      {step === 1 && (
        <>
          <h1 className="to-onboarding-title">{t("to.step1Title")}</h1>
          <div className="to-onboarding-content">
            <div className="to-section-label">NOMBRE COMPLETO</div>
            <input className="to-input" value={name} onChange={(e) => setName(e.target.value)} placeholder="Martin Quiroga" />
            <div className="to-section-label">CUIT</div>
            <input className="to-input" value={cuit} onChange={(e) => setCuit(e.target.value)} placeholder="20-12345678-9" />
            <div className="to-section-label">EMPRESA</div>
            <input className="to-input" value={company} onChange={(e) => setCompany(e.target.value)} placeholder="Gruas Chascomus" />
          </div>
          <div className="to-onboarding-bottom">
            <button className="to-cta" onClick={handleStep1} disabled={!name.trim() || !cuit.trim()}>
              Siguiente
            </button>
          </div>
        </>
      )}

      {step === 2 && (
        <>
          <h1 className="to-onboarding-title">{t("to.step2Title")}</h1>
          <div className="to-onboarding-content">
            {UNIT_TYPES.map((ut) => (
              <RadioCard
                key={ut.id}
                title={t(ut.titleKey)}
                description={t(ut.descKey)}
                selected={unitType === ut.id}
                onClick={() => setUnitType(ut.id)}
              />
            ))}

            <div className="to-section-label" style={{ marginTop: 24 }}>{t("to.unitData")}</div>
            <div className="to-onboarding-unit-row">
              <input className="to-input to-input--mono" value={plate} onChange={(e) => setPlate(e.target.value.toUpperCase())} placeholder="AB 421 KJ" />
              <input className="to-input to-input--mono" value={weight} onChange={(e) => setWeight(e.target.value)} placeholder="2.800 kg" />
            </div>

            <label className="to-checkbox">
              <input type="checkbox" checked={hasWinch} onChange={() => setHasWinch(!hasWinch)} />
              <span className={`to-checkbox-box${hasWinch ? " to-checkbox-box--checked" : ""}`}>
                {hasWinch && "✓"}
              </span>
              {t("to.hasWinch")}
            </label>
            <label className="to-checkbox">
              <input type="checkbox" checked={canLoadMotos} onChange={() => setCanLoadMotos(!canLoadMotos)} />
              <span className={`to-checkbox-box${canLoadMotos ? " to-checkbox-box--checked" : ""}`}>
                {canLoadMotos && "✓"}
              </span>
              {t("to.canLoadMotos")}
            </label>

            <div className="to-warning">{t("to.capacityWarning")}</div>
          </div>
          <div className="to-onboarding-bottom">
            <button className="to-cta" onClick={handleStep2} disabled={!unitType || !plate.trim()}>
              {t("to.nextPapers")}
            </button>
          </div>
        </>
      )}

      {step === 3 && (
        <>
          <h1 className="to-onboarding-title">{t("to.step3Title")}</h1>
          <div className="to-onboarding-content">
            <div className="to-upload-row">
              <div className="to-section-label">{t("to.proLicense")}</div>
              <label className="to-upload-btn">
                {license ? license.name : t("to.upload")}
                <input type="file" accept="image/*,.pdf" style={{ display: "none" }} onChange={(e) => setLicense(e.target.files?.[0] ?? null)} />
              </label>
            </div>
            <div className="to-upload-row">
              <div className="to-section-label">{t("to.unitInsurance")}</div>
              <label className="to-upload-btn">
                {insurance ? insurance.name : t("to.upload")}
                <input type="file" accept="image/*,.pdf" style={{ display: "none" }} onChange={(e) => setInsurance(e.target.files?.[0] ?? null)} />
              </label>
            </div>
            <div className="to-upload-row">
              <div className="to-section-label">{t("to.vtv")}</div>
              <label className="to-upload-btn">
                {vtv ? vtv.name : t("to.upload")}
                <input type="file" accept="image/*,.pdf" style={{ display: "none" }} onChange={(e) => setVtv(e.target.files?.[0] ?? null)} />
              </label>
            </div>
          </div>
          <div className="to-onboarding-bottom">
            <button className="to-cta" onClick={handleStep3}>
              Siguiente
            </button>
          </div>
        </>
      )}

      {step === 4 && (
        <>
          <h1 className="to-onboarding-title">{t("to.step4Title")}</h1>
          <div className="to-onboarding-content">
            <div className="to-card">
              <p>Tipo: {unitType}</p>
              <p>Patente: {plate}</p>
              <p>Capacidad: {weight}</p>
              <p>Cabrestante: {hasWinch ? "Si" : "No"}</p>
            </div>
          </div>
          <div className="to-onboarding-bottom">
            <button className="to-cta" onClick={handleFinish}>
              Enviar alta
            </button>
          </div>
        </>
      )}
    </div>
  );
}
