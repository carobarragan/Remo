import { useLang } from "../i18n";

// ES/EN language switch backed by the language context.
export default function LangToggle() {
  const { lang, setLang } = useLang();
  return (
    <div className="lang" role="group" aria-label="Language">
      <button type="button" aria-pressed={lang === "es"} onClick={() => setLang("es")}>ES</button>
      <button type="button" aria-pressed={lang === "en"} onClick={() => setLang("en")}>EN</button>
    </div>
  );
}
