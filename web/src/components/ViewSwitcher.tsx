import { NavLink } from "react-router-dom";
import { useLang } from "../i18n";

// Cross-navigation between the four views. NavLink sets aria-current="page" when active.
export default function ViewSwitcher() {
  const { t } = useLang();
  const cls = ({ isActive }: { isActive: boolean }) => (isActive ? "active" : undefined);
  return (
    <nav className="views" aria-label="views">
      <NavLink to="/" end className={cls}>{t("nav.home")}</NavLink>
      <NavLink to="/login" className={cls}>{t("nav.login")}</NavLink>
      <NavLink to="/console" className={cls}>{t("nav.console")}</NavLink>
      <NavLink to="/tracking" className={cls}>{t("nav.track")}</NavLink>
    </nav>
  );
}
