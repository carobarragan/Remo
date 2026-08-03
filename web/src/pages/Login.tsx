import { useState } from "react";
import { Link, useNavigate } from "react-router-dom";
import Header from "../components/Header";
import { useLang } from "../i18n";
import { register } from "../api";
import { useAuth, roleHome } from "../auth";

export default function Login() {
  const { t } = useLang();
  const nav = useNavigate();
  const auth = useAuth();
  const [email, setEmail] = useState("admin@remo.test");
  const [password, setPassword] = useState("secret12");
  const [demoRole, setDemoRole] = useState("driver");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ kind: "error" | "ok"; text: string } | null>(null);

  async function doLogin() {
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
    <div className="page-login">
      <Header tag="SIGN IN" />
      <main className="auth">
        <aside className="aside">
          <svg viewBox="0 0 400 300" preserveAspectRatio="xMidYMid slice" aria-hidden="true">
            <line className="rg" x1="0" y1="75" x2="400" y2="75" />
            <line className="rg" x1="0" y1="150" x2="400" y2="150" />
            <line className="rg" x1="0" y1="225" x2="400" y2="225" />
            <line className="rg" x1="100" y1="0" x2="100" y2="300" />
            <line className="rg" x1="200" y1="0" x2="200" y2="300" />
            <line className="rg" x1="300" y1="0" x2="300" y2="300" />
            <path className="rt" d="M40 240 L120 240 L120 150 L230 150 L230 80 L340 80" />
            <circle cx="40" cy="240" r="4" fill="#6A7079" />
            <circle cx="340" cy="80" r="6" fill="#F5A623" />
          </svg>
          <div className="amark">Remo · Dispatch Engine</div>
          <h2 className="stmt">{t("lg.asideA")}<b>{t("lg.asideB")}</b></h2>
          <div className="afoot">{t("lg.asideFoot")}</div>
        </aside>

        <section className="form-side">
          <div className="form-wrap">
            <p className="lbl">{t("lg.kicker")}</p>
            <h1>{t("lg.title")}</h1>
            <p className="sub">{t("lg.subtitle")}</p>

            <form onSubmit={(e) => { e.preventDefault(); doLogin(); }}>
              <div className="field">
                <label className="lbl" htmlFor="email">{t("lg.email")}</label>
                <input id="email" type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.target.value)} placeholder="nombre@organizacion.com" />
              </div>
              <div className="field">
                <div className="frow">
                  <label className="lbl" htmlFor="pass">{t("lg.pass")}</label>
                  <a className="small" href="#">{t("lg.forgot")}</a>
                </div>
                <input id="pass" type="password" autoComplete="current-password" value={password} onChange={(e) => setPassword(e.target.value)} placeholder="••••••••••" />
              </div>
              <button type="submit" className="btn btn-primary" disabled={busy}>{busy ? "…" : t("lg.signin")}</button>
            </form>

            <div className="sep">{t("lg.sep")}</div>

            <div className="field">
              <label className="lbl" htmlFor="demo-role">{t("lg.roleLabel")}</label>
              <select id="demo-role" value={demoRole} onChange={(e) => setDemoRole(e.target.value)}>
                <option value="driver">{t("lg.roleDriver")}</option>
                <option value="tow_operator">{t("lg.roleTowOp")}</option>
                <option value="dispatcher">{t("lg.roleDispatcher")}</option>
              </select>
            </div>
            <button type="button" className="btn btn-ghost" onClick={doRegister} disabled={busy}>{t("lg.createDemo")}</button>

            {msg && <p className={`msg ${msg.kind}`}>{msg.text}</p>}

            <p className="driver-note">{t("lg.driverA")}<Link to="/tracking">{t("lg.driverLink")}</Link></p>
            <p className="demo">{t("lg.demo")}</p>
          </div>
        </section>
      </main>
    </div>
  );
}
