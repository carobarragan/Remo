import { useState, useEffect } from "react";
import { Link, useNavigate } from "react-router-dom";
import RemoLogo from "../components/RemoLogo";
import { useLang } from "../i18n";
import { register } from "../api";
import { useAuth, roleHome } from "../auth";

type Phase = "logo" | "name" | "form";

export default function SplashLogin() {
  const { t } = useLang();
  const nav = useNavigate();
  const auth = useAuth();

  const [phase, setPhase] = useState<Phase>("logo");
  const [email, setEmail] = useState("admin@remo.test");
  const [password, setPassword] = useState("secret12");
  const [demoRole, setDemoRole] = useState("driver");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ kind: "error" | "ok"; text: string } | null>(null);

  // Session redirect — skip splash entirely if user is already logged in
  useEffect(() => {
    if (auth.user) {
      nav(roleHome(auth.user), { replace: true });
    }
  }, [auth.user, nav]);

  // Phase state machine — logo → name at 2s, name → form at 3s
  useEffect(() => {
    if (auth.user) return; // no timers needed when redirecting

    const t1 = setTimeout(() => setPhase("name"), 2000);
    const t2 = setTimeout(() => setPhase("form"), 3600);

    return () => {
      clearTimeout(t1);
      clearTimeout(t2);
    };
  }, [auth.user]);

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
      <div className="splash-brand">
        <div className="splash-letters">
          <span className="splash-letter sl-r" style={{ animationDelay: "2.0s" }}>r</span>
          <span className="splash-letter sl-e" style={{ animationDelay: "2.12s" }}>e</span>
          <span className="splash-letter sl-m" style={{ animationDelay: "2.24s" }}>m</span>
          <span className="splash-letter sl-o" style={{ animationDelay: "2.36s" }}>o</span>
        </div>
        <span className="splash-chain" />
        <RemoLogo size={200} className="splash-logo" />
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
            <input
              id="pass"
              type="password"
              autoComplete="current-password"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              placeholder="••••••••••"
            />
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
  );
}
