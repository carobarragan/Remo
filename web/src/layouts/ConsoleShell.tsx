import { Outlet, Link, NavLink, useNavigate } from "react-router-dom";
import { useConsole } from "../contexts/ConsoleContext";
import { useLang } from "../i18n";
import { useAuth } from "../auth";
import { useState, useEffect } from "react";

const NAV_BY_TYPE: Record<string, { to: string; labelKey: string }[]> = {
  operator: [
    { to: "/console/dispatch", labelKey: "cs.navDispatch" },
    { to: "/console/fleet", labelKey: "cs.navFleet" },
    { to: "/console/shops", labelKey: "cs.navShops" },
    { to: "/console/billing", labelKey: "cs.navBilling" },
    { to: "/console/admin", labelKey: "cs.navAdmin" },
  ],
  insurer: [
    { to: "/console/summary", labelKey: "cs.navSummary" },
    { to: "/console/services", labelKey: "cs.navServices" },
    { to: "/console/claims", labelKey: "cs.navClaims" },
    { to: "/console/conciliation", labelKey: "cs.navConciliation" },
  ],
  tow_company: [
    { to: "/console/summary", labelKey: "cs.navSummary" },
    { to: "/console/services", labelKey: "cs.navServices" },
    { to: "/console/units", labelKey: "cs.navUnits" },
    { to: "/console/payments", labelKey: "cs.navPayments" },
  ],
};

export default function ConsoleShell() {
  const { t } = useLang();
  const { logout } = useAuth();
  const nav = useNavigate();
  const { orgs, activeOrg, setActiveOrg, orgType, loading } = useConsole();
  const [selectorOpen, setSelectorOpen] = useState(false);

  const navLinks = orgType ? NAV_BY_TYPE[orgType] ?? [] : [];

  useEffect(() => {
    if (!selectorOpen) return;
    const handleClick = (e: MouseEvent) => {
      const target = e.target as HTMLElement;
      if (!target.closest(".cs-ws-selector")) setSelectorOpen(false);
    };
    document.addEventListener("click", handleClick);
    return () => document.removeEventListener("click", handleClick);
  }, [selectorOpen]);

  const handleLogout = () => { logout(); nav("/login"); };
  const handleSwitch = (orgId: string) => {
    setActiveOrg(orgId);
    setSelectorOpen(false);
    // Navigate to default page for new org type
    const newOrg = orgs.find((m) => m.org.id === orgId);
    const defaultRoute = newOrg?.org.type === "operator" ? "/console/dispatch" : "/console/summary";
    nav(defaultRoute);
  };

  if (loading) return <div className="cs-shell"><div className="cs-loading">{t("cs.loading")}</div></div>;

  return (
    <div className="cs-shell">
      <header className="cs-topbar">
        <div className="cs-topbar-inner">
          {/* Left: logo + workspace selector + nav */}
          <div className="cs-topbar-left">
            <Link to="/console" className="cs-logo">REMO</Link>

            {/* Workspace selector */}
            <div className="cs-ws-selector">
              <button
                className="cs-ws-trigger"
                onClick={() => setSelectorOpen(!selectorOpen)}
              >
                <span className="cs-ws-icon" data-type={activeOrg?.org.type ?? "operator"} />
                <span className="cs-ws-name">{activeOrg?.org.name ?? "—"}</span>
                <span className="cs-ws-chevron">&#9662;</span>
              </button>
              {selectorOpen && (
                <div className="cs-ws-dropdown">
                  {orgs.map((m) => (
                    <button
                      key={m.org.id}
                      className={`cs-ws-option${m.org.id === activeOrg?.org.id ? " cs-ws-option--active" : ""}`}
                      onClick={() => handleSwitch(m.org.id)}
                    >
                      <span className="cs-ws-icon" data-type={m.org.type} />
                      <div className="cs-ws-option-info">
                        <span className="cs-ws-option-name">{m.org.name}</span>
                        <span className="cs-ws-option-role">{m.role.replace(/_/g, " ")}</span>
                      </div>
                    </button>
                  ))}
                </div>
              )}
            </div>

            {/* Navigation */}
            <nav className="cs-nav">
              {navLinks.map((link) => (
                <NavLink
                  key={link.to}
                  to={link.to}
                  className={({ isActive }) => `cs-nav-link${isActive ? " cs-nav-link--active" : ""}`}
                >
                  {t(link.labelKey)}
                </NavLink>
              ))}
            </nav>
          </div>

          {/* Right: search + status + bell + avatar */}
          <div className="cs-topbar-right">
            <button className="cs-search-trigger">
              <span className="cs-search-icon">&#x1F50D;</span>
              <span className="cs-search-placeholder">{t("cs.searchPlaceholder")}</span>
              <kbd className="cs-search-kbd">&#8984;K</kbd>
            </button>

            {orgType === "operator" && (
              <span className="cs-online-badge">
                <span className="cs-online-dot" />
                {t("cs.online")}
              </span>
            )}

            <button className="cs-bell">
              &#128276;
            </button>

            <button className="cs-avatar" onClick={handleLogout} title={t("cs.logout")}>
              <span className="cs-avatar-icon">&#9679;</span>
            </button>
          </div>
        </div>
      </header>

      <main className="cs-main">
        <div className="cs-content">
          <Outlet />
        </div>
      </main>
    </div>
  );
}
