import { Link } from "react-router-dom";
import type { ReactNode } from "react";
import ViewSwitcher from "./ViewSwitcher";
import LangToggle from "./LangToggle";
import ThemeToggle from "./ThemeToggle";

// Shared header: brand + view switcher + language and theme toggles.
// `leftExtra` sits next to the brand (e.g. the org); `rightExtra` joins the right group.
export default function Header({
  tag,
  leftExtra,
  rightExtra,
  badgeCount,
}: {
  tag: string;
  leftExtra?: ReactNode;
  rightExtra?: ReactNode;
  badgeCount?: number;
}) {
  const isUrgent = (badgeCount ?? 0) > 0;
  return (
    <header className={isUrgent ? "header--urgent" : ""}>
      <div className="wrap bar">
        <Link className="brand" to="/">
          <img src="/logo.jpg" alt="Remo" className="brand-logo" />
          <span className="co">{tag}</span>
          {isUrgent && <span className="header-badge">{badgeCount}</span>}
        </Link>
        {leftExtra}
        <div className="head-right">
          <ViewSwitcher />
          {rightExtra}
          <LangToggle />
          <ThemeToggle />
        </div>
      </div>
    </header>
  );
}
