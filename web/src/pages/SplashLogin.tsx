import { useState, useEffect, useRef } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useAuth, roleHome } from "../auth";

type Phase = "logo" | "name" | "form";
type Step = "email" | "code" | "role";

export default function SplashLogin() {
  const { t } = useLang();
  const nav = useNavigate();
  const auth = useAuth();

  const [phase, setPhase] = useState<Phase>("logo");
  const [step, setStep] = useState<Step>("email");
  const [email, setEmail] = useState("");
  const [code, setCode] = useState(["", "", "", "", "", ""]);
  const [demoRole, setDemoRole] = useState("driver");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ kind: "error" | "ok"; text: string } | null>(null);

  const codeRefs = useRef<(HTMLInputElement | null)[]>([]);

  // Session redirect
  useEffect(() => {
    if (auth.user) nav(roleHome(auth.user), { replace: true });
  }, [auth.user, nav]);

  // Phase state machine
  useEffect(() => {
    if (auth.user) return;
    const t1 = setTimeout(() => setPhase("name"), 2500);
    const t2 = setTimeout(() => setPhase("form"), 3500);
    return () => { clearTimeout(t1); clearTimeout(t2); };
  }, [auth.user]);

  function skipToForm() {
    if (phase !== "form") setPhase("form");
  }

  async function doSendCode(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setMsg(null);
    try {
      await auth.sendOtp(email);
      setStep("code");
      setMsg({ kind: "ok", text: `${t("lg.codeSent")} ${email}` });
    } catch (err) {
      setMsg({ kind: "error", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  }

  async function doVerify() {
    setBusy(true);
    setMsg(null);
    try {
      const fullCode = code.join("");
      const { needsRole } = await auth.verifyOtp(email, fullCode);
      if (needsRole) {
        setStep("role");
        setMsg(null);
      } else {
        setMsg({ kind: "ok", text: t("lg.msgOk") });
        if (auth.user) nav(roleHome(auth.user));
      }
    } catch (err) {
      setMsg({ kind: "error", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  }

  async function doRegister() {
    setBusy(true);
    setMsg(null);
    try {
      const user = await auth.completeRegistration(email, demoRole);
      setMsg({ kind: "ok", text: t("lg.msgOk") });
      nav(roleHome(user));
    } catch (err) {
      setMsg({ kind: "error", text: err instanceof Error ? err.message : String(err) });
    } finally {
      setBusy(false);
    }
  }

  function handleCodeChange(index: number, value: string) {
    if (!/^\d*$/.test(value)) return;
    const next = [...code];
    next[index] = value.slice(-1);
    setCode(next);
    if (value && index < 5) {
      codeRefs.current[index + 1]?.focus();
    }
  }

  function handleCodeKeyDown(index: number, e: React.KeyboardEvent) {
    if (e.key === "Backspace" && !code[index] && index > 0) {
      codeRefs.current[index - 1]?.focus();
    }
  }

  async function handleCodePaste(e: React.ClipboardEvent) {
    const pasted = e.clipboardData.getData("text").replace(/\D/g, "").slice(0, 6);
    if (pasted.length === 6) {
      e.preventDefault();
      const next = pasted.split("");
      setCode(next);
      codeRefs.current[5]?.focus();
    }
  }

  return (
    <div className={`page-splash phase-${phase}`}>
      <div className="splash-brand" onClick={skipToForm} style={{ cursor: phase !== "form" ? "pointer" : "default" }}>
        <img src="/logo.png" alt="Remo" className="splash-logo-img" />
      </div>

      <div className="splash-split">
        <div className="splash-form-side">
          <div className="splash-form-logo">
            <img src="/logo.png" alt="Remo" className="splash-form-logo-img" />
          </div>

          <div className="splash-form">
            <p className="lbl">{t("lg.kicker")}</p>
            <h1>{t("lg.title")}</h1>
            <p className="splash-sub">{t("lg.subtitle")}</p>

            {step === "email" && (
              <form onSubmit={doSendCode}>
                <div className="field">
                  <label className="lbl" htmlFor="email">{t("lg.email")}</label>
                  <input
                    id="email"
                    type="email"
                    autoComplete="username"
                    value={email}
                    onChange={(e) => setEmail(e.target.value)}
                    placeholder="nombre@organizacion.com"
                  />
                </div>
                <button type="submit" className={`btn btn-primary${busy ? " btn-busy" : ""}`} disabled={busy} aria-label={t("lg.sendCode")}>
                  {!busy && t("lg.sendCode")}
                </button>
              </form>
            )}

            {step === "code" && (
              <div>
                <div className="field">
                  <label className="lbl">{t("lg.code")}</label>
                  <div className="otp-inputs" onPaste={handleCodePaste}>
                    {code.map((digit, i) => (
                      <input
                        key={i}
                        ref={(el) => { codeRefs.current[i] = el; }}
                        type="text"
                        inputMode="numeric"
                        maxLength={1}
                        value={digit}
                        onChange={(e) => handleCodeChange(i, e.target.value)}
                        onKeyDown={(e) => handleCodeKeyDown(i, e)}
                        className="otp-digit"
                        autoFocus={i === 0}
                      />
                    ))}
                  </div>
                </div>
                <div className="otp-actions">
                  <button
                    type="button"
                    className={`btn btn-primary${busy ? " btn-busy" : ""}`}
                    onClick={doVerify}
                    disabled={busy || code.join("").length < 6}
                    aria-label={t("lg.verify")}
                  >
                    {!busy && t("lg.verify")}
                  </button>
                  <button type="button" className="btn btn-ghost" onClick={doSendCode} disabled={busy}>
                    {t("lg.resend")}
                  </button>
                </div>
              </div>
            )}

            {step === "role" && (
              <div>
                <div className="field">
                  <label className="lbl" htmlFor="demo-role">{t("lg.chooseRole")}</label>
                  <select
                    id="demo-role"
                    value={demoRole}
                    onChange={(e) => setDemoRole(e.target.value)}
                  >
                    <option value="driver">{t("lg.roleDriver")}</option>
                    <option value="tow_operator">{t("lg.roleTowOp")}</option>
                    <option value="dispatcher">{t("lg.roleDispatcher")}</option>
                  </select>
                </div>
                <button type="button" className={`btn btn-primary${busy ? " btn-busy" : ""}`} onClick={doRegister} disabled={busy} aria-label={t("lg.createAccount")}>
                  {!busy && t("lg.createAccount")}
                </button>
              </div>
            )}

            {msg && <p className={`msg ${msg.kind}`}>{msg.text}</p>}

            <p className="driver-note">
              {t("lg.driverA")}
              <Link to="/tracking">{t("lg.driverLink")}</Link>
            </p>
            <p className="demo">{t("lg.demo")}</p>
          </div>
        </div>

        <div className="splash-aside aside">
          <span className="amark">Remo · Asistencia en Ruta</span>
          <div className="splash-aside-center">
            <p className="stmt">Despacho inteligente.<br /><b>Respuesta inmediata.</b></p>
            <svg viewBox="0 0 320 200" fill="none" className="splash-aside-svg">
              <line x1="0" y1="50" x2="320" y2="50" className="rg" />
              <line x1="0" y1="100" x2="320" y2="100" className="rg" />
              <line x1="0" y1="150" x2="320" y2="150" className="rg" />
              <line x1="80" y1="0" x2="80" y2="200" className="rg" />
              <line x1="160" y1="0" x2="160" y2="200" className="rg" />
              <line x1="240" y1="0" x2="240" y2="200" className="rg" />
              <path d="M30 170 Q80 140 120 120 T200 60 T300 30" className="rt" />
              <circle cx="30" cy="170" r="5" fill="#F5A623" />
              <circle cx="300" cy="30" r="5" fill="#ECEDE9" />
              <circle cx="300" cy="30" r="12" fill="none" stroke="#F5A623" strokeWidth="1" opacity="0.4" />
              <circle cx="120" cy="120" r="3" fill="#6A7079" />
              <circle cx="200" cy="60" r="3" fill="#6A7079" />
            </svg>
          </div>
          <span className="afoot">Sistema de despacho · v1.0</span>
        </div>
      </div>
    </div>
  );
}
