import { useEffect, useState } from "react";

type Theme = "light" | "dark";

// Light/dark toggle. Null = follow the OS preference; a click pins an explicit theme.
export default function ThemeToggle() {
  const [theme, setTheme] = useState<Theme | null>(
    () => (localStorage.getItem("remo-theme") as Theme | null) ?? null
  );

  useEffect(() => {
    if (theme) {
      document.documentElement.setAttribute("data-theme", theme);
      localStorage.setItem("remo-theme", theme);
    }
  }, [theme]);

  const systemDark = window.matchMedia("(prefers-color-scheme: dark)").matches;
  const current: Theme = theme ?? (systemDark ? "dark" : "light");

  return (
    <button
      type="button"
      className="theme-toggle"
      onClick={() => setTheme(current === "dark" ? "light" : "dark")}
      aria-label="Toggle theme"
      title="Theme"
    >
      {current === "dark" ? "☀" : "☾"}
    </button>
  );
}
