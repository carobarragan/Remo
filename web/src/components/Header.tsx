import { Link } from "react-router-dom";
import { useState, type ReactNode } from "react";
import ViewSwitcher from "./ViewSwitcher";
import LangToggle from "./LangToggle";
import ThemeToggle from "./ThemeToggle";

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
  const [menuOpen, setMenuOpen] = useState(false);
  const isUrgent = (badgeCount ?? 0) > 0;
  return (
    <header className={isUrgent ? "header--urgent" : ""}>
      <div className="wrap bar">
        <Link className="brand" to="/">
          <img src="/logo.png" alt="Remo" className="brand-logo" />
          <span className="co">{tag}</span>
          {isUrgent && <span className="header-badge">{badgeCount}</span>}
        </Link>
        {leftExtra}
        <div className={`head-right ${menuOpen ? "head-right--open" : ""}`}>
          <ViewSwitcher onNavigate={() => setMenuOpen(false)} />
          {rightExtra}
          <LangToggle />
          <ThemeToggle />
        </div>
        <button
          type="button"
          className="menu-toggle"
          onClick={() => setMenuOpen(!menuOpen)}
          aria-label="Menu"
        >
          {menuOpen ? "✕" : "☰"}
        </button>
      </div>
    </header>
  );
}
