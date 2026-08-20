import { useState, useEffect, useRef, Suspense, Component, type ReactNode } from "react";
import { Link, useNavigate } from "react-router-dom";
import { motion, AnimatePresence } from "framer-motion";
import { useLang } from "../i18n";
import { useAuth, roleHome } from "../auth";
import ParticleScene from "../components/ParticleScene";

class SceneBoundary extends Component<{ children: ReactNode }, { error: boolean }> {
  state = { error: false };
  static getDerivedStateFromError() { return { error: true }; }
  render() { return this.state.error ? null : this.props.children; }
}

type Step = "email" | "code" | "role";

const ease = [0.16, 1, 0.3, 1] as const;

export default function SplashLogin() {
  const { t } = useLang();
  const nav = useNavigate();
  const auth = useAuth();

  const [step, setStep] = useState<Step>("email");
  const [email, setEmail] = useState("");
  const [code, setCode] = useState(["", "", "", "", "", ""]);
  const [demoRole, setDemoRole] = useState("driver");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ kind: "error" | "ok"; text: string } | null>(null);
  const [ready, setReady] = useState(false);

  const codeRefs = useRef<(HTMLInputElement | null)[]>([]);

  // Session redirect
  useEffect(() => {
    if (auth.user) nav(roleHome(auth.user), { replace: true });
  }, [auth.user, nav]);

  // Cinematic intro delay
  useEffect(() => {
    const t1 = setTimeout(() => setReady(true), 800);
    return () => clearTimeout(t1);
  }, []);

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
    <div className="page-splash">
      {/* Mobile background particles */}
      <div className="splash-mobile-bg">
        <SceneBoundary>
          <Suspense fallback={null}>
            <ParticleScene />
          </Suspense>
        </SceneBoundary>
      </div>

      {/* Form side */}
      <motion.div
        className="splash-form-side"
        initial={{ opacity: 0 }}
        animate={{ opacity: ready ? 1 : 0 }}
        transition={{ duration: 1, ease }}
      >
        <motion.div
          className="splash-form-logo"
          initial={{ opacity: 0, y: 20 }}
          animate={{ opacity: ready ? 1 : 0, y: ready ? 0 : 20 }}
          transition={{ duration: 0.8, delay: 0.3, ease }}
        >
          <img src="/logo.png" alt="Remo" className="splash-form-logo-img" />
        </motion.div>

        <motion.div
          className="splash-form"
          initial={{ opacity: 0, y: 30 }}
          animate={{ opacity: ready ? 1 : 0, y: ready ? 0 : 30 }}
          transition={{ duration: 0.8, delay: 0.6, ease }}
        >
          <p className="lbl">{t("lg.kicker")}</p>
          <h1>{t("lg.title")}</h1>
          <p className="splash-sub">{t("lg.subtitle")}</p>

          <AnimatePresence mode="wait">
            {step === "email" && (
              <motion.form
                key="email"
                onSubmit={doSendCode}
                initial={{ opacity: 0, x: -20 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: 20 }}
                transition={{ duration: 0.3, ease }}
              >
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
                <button
                  type="submit"
                  className={`btn btn-primary${busy ? " btn-busy" : ""}`}
                  disabled={busy}
                  aria-label={t("lg.sendCode")}
                >
                  {!busy && t("lg.sendCode")}
                </button>
              </motion.form>
            )}

            {step === "code" && (
              <motion.div
                key="code"
                initial={{ opacity: 0, x: -20 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: 20 }}
                transition={{ duration: 0.3, ease }}
              >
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
              </motion.div>
            )}

            {step === "role" && (
              <motion.div
                key="role"
                initial={{ opacity: 0, x: -20 }}
                animate={{ opacity: 1, x: 0 }}
                exit={{ opacity: 0, x: 20 }}
                transition={{ duration: 0.3, ease }}
              >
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
                <button
                  type="button"
                  className={`btn btn-primary${busy ? " btn-busy" : ""}`}
                  onClick={doRegister}
                  disabled={busy}
                  aria-label={t("lg.createAccount")}
                >
                  {!busy && t("lg.createAccount")}
                </button>
              </motion.div>
            )}
          </AnimatePresence>

          {msg && (
            <motion.p
              className={`msg ${msg.kind}`}
              initial={{ opacity: 0, y: 8 }}
              animate={{ opacity: 1, y: 0 }}
              transition={{ duration: 0.25 }}
            >
              {msg.text}
            </motion.p>
          )}

          <p className="driver-note">
            {t("lg.driverA")}
            <Link to="/tracking">{t("lg.driverLink")}</Link>
          </p>
          <p className="demo">{t("lg.demo")}</p>
        </motion.div>
      </motion.div>

      {/* 3D aside with particles */}
      <div className="splash-3d-aside">
        <SceneBoundary>
          <Suspense fallback={null}>
            <ParticleScene />
          </Suspense>
        </SceneBoundary>
        <div className="aside-overlay">
          <motion.span
            className="amark"
            initial={{ opacity: 0 }}
            animate={{ opacity: ready ? 1 : 0 }}
            transition={{ duration: 1, delay: 1.2 }}
          >
            Remo · Asistencia en Ruta
          </motion.span>
          <div style={{ flex: 1, display: "flex", flexDirection: "column", justifyContent: "center" }}>
            <motion.p
              className="stmt"
              initial={{ opacity: 0, y: 40 }}
              animate={{ opacity: ready ? 1 : 0, y: ready ? 0 : 40 }}
              transition={{ duration: 1, delay: 0.8, ease }}
            >
              Despacho inteligente.<br /><b>Respuesta inmediata.</b>
            </motion.p>
          </div>
          <motion.span
            className="afoot"
            initial={{ opacity: 0 }}
            animate={{ opacity: ready ? 1 : 0 }}
            transition={{ duration: 1, delay: 1.4 }}
          >
            Sistema de despacho · v1.0
          </motion.span>
        </div>
      </div>
    </div>
  );
}
