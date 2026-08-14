import { NavLink, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useAuth } from "../auth";

export default function ViewSwitcher({ onNavigate }: { onNavigate?: () => void }) {
  const { t } = useLang();
  const { user, hasRole, logout } = useAuth();
  const nav = useNavigate();
  const cls = ({ isActive }: { isActive: boolean }) => (isActive ? "active" : undefined);

  function doLogout() {
    logout();
    nav("/login");
    onNavigate?.();
  }

  const handleClick = () => onNavigate?.();

  if (!user) {
    return (
      <nav className="views" aria-label="views">
        <NavLink to="/" end className={cls} onClick={handleClick}>{t("nav.home")}</NavLink>
        <NavLink to="/login" className={cls} onClick={handleClick}>{t("nav.login")}</NavLink>
      </nav>
    );
  }

  return (
    <nav className="views" aria-label="views">
      <NavLink to="/" end className={cls} onClick={handleClick}>{t("nav.home")}</NavLink>
      {hasRole("dispatcher") && <NavLink to="/console" className={cls} onClick={handleClick}>{t("nav.console")}</NavLink>}
      {(hasRole("driver") || hasRole("dispatcher")) && <NavLink to="/request" className={cls} onClick={handleClick}>{t("nav.request")}</NavLink>}
      {(hasRole("driver") || hasRole("dispatcher")) && <NavLink to="/tracking" className={cls} onClick={handleClick}>{t("nav.track")}</NavLink>}
      {hasRole("tow_operator") && <NavLink to="/my-services" className={cls} onClick={handleClick}>{t("nav.myServices")}</NavLink>}
      {(hasRole("driver") || hasRole("tow_operator") || hasRole("dispatcher")) && (
        <NavLink to="/feedback" className={cls} onClick={handleClick}>{t("nav.feedback")}</NavLink>
      )}
      <button type="button" className="nav-logout" onClick={doLogout}>{t("nav.logout")}</button>
    </nav>
  );
}
