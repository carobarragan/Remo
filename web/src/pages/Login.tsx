import { useState, useRef } from "react";
import { Link, useNavigate } from "react-router-dom";
import Header from "../components/Header";
import { useLang } from "../i18n";
import { useAuth, roleHome } from "../auth";

type Step = "email" | "code" | "role";

export default function Login() {
  const { t } = useLang();
  const nav = useNavigate();
  const auth = useAuth();

  const [step, setStep] = useState<Step>("email");
  const [email, setEmail] = useState("");
  const [code, setCode] = useState(["", "", "", "", "", ""]);
  const [demoRole, setDemoRole] = useState("driver");
  const [busy, setBusy] = useState(false);
  const [msg, setMsg] = useState<{ kind: "error" | "ok"; text: string } | null>(null);

  const codeRefs = useRef<(HTMLInputElement | null)[]>([]);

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

  function handleCodePaste(e: React.ClipboardEvent) {
    const pasted = e.clipboardData.getData("text").replace(/\D/g, "").slice(0, 6);
    if (pasted.length === 6) {
      e.preventDefault();
      const next = pasted.split("");
      setCode(next);
      codeRefs.current[5]?.focus();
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

            {step === "email" && (
              <form onSubmit={doSendCode}>
                <div className="field">
                  <label className="lbl" htmlFor="email">{t("lg.email")}</label>
                  <input id="email" type="email" autoComplete="username" value={email} onChange={(e) => setEmail(e.target.value)} placeholder="nombre@organizacion.com" />
                </div>
                <button type="submit" className={`btn btn-primary${busy ? " btn-busy" : ""}`} disabled={busy} aria-label={t("lg.sendCode")}>{!busy && t("lg.sendCode")}</button>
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
                  <button type="button" className={`btn btn-primary${busy ? " btn-busy" : ""}`} onClick={doVerify} disabled={busy || code.join("").length < 6} aria-label={t("lg.verify")}>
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
                  <select id="demo-role" value={demoRole} onChange={(e) => setDemoRole(e.target.value)}>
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

            <p className="driver-note">{t("lg.driverA")}<Link to="/tracking">{t("lg.driverLink")}</Link></p>
            <p className="demo">{t("lg.demo")}</p>
          </div>
        </section>
      </main>
    </div>
  );
}
