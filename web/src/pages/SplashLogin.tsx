import { useState, useEffect } from "react";
import { Link, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { register } from "../api";
import { useAuth, roleHome } from "../auth";

type Phase = "logo" | "name" | "form";

export default function SplashLogin() {
  const { t } = useLang();
  const nav = useNavigate();
  const auth = useAuth();

  const [phase, setPhase] = useState<Phase>("logo");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [showPass, setShowPass] = useState(false);
  const [demoRole, setDemoRole] = useState("driver");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ kind: "error" | "ok"; text: string } | null>(null);

  // Session redirect — skip splash entirely if user is already logged in
  useEffect(() => {
    if (auth.user) {
      nav(roleHome(auth.user), { replace: true });
    }
  }, [auth.user, nav]);

  // Phase state machine — logo → name at 2.5s, name → form at 3.5s
  useEffect(() => {
    if (auth.user) return;

    const t1 = setTimeout(() => setPhase("name"), 2500);
    const t2 = setTimeout(() => setPhase("form"), 3500);

    return () => {
      clearTimeout(t1);
      clearTimeout(t2);
    };
  }, [auth.user]);

  function skipToForm() {
    if (phase !== "form") setPhase("form");
  }

  async function doLogin(e: React.FormEvent) {
    e.preventDefault();
    setBusy(true);
    setMsg(null);
    try {
      const user = await auth.login(email, password);
      setMsg({ kind: "ok", text: t("lg.msgOk") });
      nav(roleHome(user));
    } catch (e) {
      setMsg({ kind: "error", text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
    }
  }

  async function doRegister() {
    setBusy(true);
    setMsg(null);
    try {
      await register(email, password, demoRole);
      const user = await auth.login(email, password);
      setMsg({ kind: "ok", text: t("lg.msgOk") });
      nav(roleHome(user));
    } catch (e) {
      setMsg({ kind: "error", text: e instanceof Error ? e.message : String(e) });
    } finally {
      setBusy(false);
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

            <form onSubmit={doLogin}>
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
              <div className="field">
                <div className="frow">
                  <label className="lbl" htmlFor="pass">{t("lg.pass")}</label>
                  <a className="small" href="#">{t("lg.forgot")}</a>
                </div>
                <div className="input-eye">
                  <input
                    id="pass"
                    type={showPass ? "text" : "password"}
                    autoComplete="current-password"
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    placeholder="••••••••••"
                  />
                  <button
                    type="button"
                    className="eye-toggle"
                    onClick={() => setShowPass(!showPass)}
                    aria-label={showPass ? "Ocultar contraseña" : "Mostrar contraseña"}
                  >
                    {showPass ? (
                      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                        <path d="M17.94 17.94A10.07 10.07 0 0112 20c-7 0-11-8-11-8a18.45 18.45 0 015.06-5.94"/>
                        <path d="M9.9 4.24A9.12 9.12 0 0112 4c7 0 11 8 11 8a18.5 18.5 0 01-2.16 3.19"/>
                        <line x1="1" y1="1" x2="23" y2="23"/>
                      </svg>
                    ) : (
                      <svg width="20" height="20" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="2" strokeLinecap="round" strokeLinejoin="round">
                        <path d="M1 12s4-8 11-8 11 8 11 8-4 8-11 8-11-8-11-8z"/>
                        <circle cx="12" cy="12" r="3"/>
                      </svg>
                    )}
                  </button>
                </div>
              </div>
              <button type="submit" className="btn btn-primary" disabled={busy}>
                {busy ? "…" : t("lg.signin")}
              </button>
            </form>

            <div className="sep">{t("lg.sep")}</div>

            <div className="field">
              <label className="lbl" htmlFor="demo-role">{t("lg.roleLabel")}</label>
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
            <button type="button" className="btn btn-ghost" onClick={doRegister} disabled={busy}>
              {t("lg.createDemo")}
            </button>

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
