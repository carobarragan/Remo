import { createContext, useContext, useEffect, useState, type ReactNode } from "react";
import es from "./es";
import en from "./en";

export type Lang = "es" | "en";

const STRINGS: Record<Lang, Record<string, string>> = { es, en };

interface LangCtx {
  lang: Lang;
  setLang: (l: Lang) => void;
  t: (key: string) => string;
}

const Ctx = createContext<LangCtx | null>(null);

export function LangProvider({ children }: { children: ReactNode }) {
  const [lang, setLang] = useState<Lang>(() =>
    (navigator.language || "es").toLowerCase().startsWith("en") ? "en" : "es"
  );
  useEffect(() => {
    document.documentElement.lang = lang;
  }, [lang]);
  const t = (key: string) => STRINGS[lang][key] ?? key;
  return <Ctx.Provider value={{ lang, setLang, t }}>{children}</Ctx.Provider>;
}

export function useLang(): LangCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useLang must be used within LangProvider");
  return ctx;
}
