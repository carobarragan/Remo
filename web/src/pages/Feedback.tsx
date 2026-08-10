import { useCallback, useEffect, useState } from "react";
import Header from "../components/Header";
import { useToast } from "../components/Toast";
import { useLang } from "../i18n";
import {
  fetchSuggestions,
  createSuggestion,
  voteSuggestion,
  type SuggestionResponse,
} from "../api";

const CATEGORIES = ["ux", "funcionalidad", "bug", "otro"];

const CATEGORY_COLORS: Record<string, string> = {
  ux: "#6366f1",
  funcionalidad: "#0ea5e9",
  bug: "#ef4444",
  otro: "#8b5cf6",
};

function timeAgo(dateStr: string): string {
  const diff = Date.now() - new Date(dateStr).getTime();
  const mins = Math.floor(diff / 60_000);
  if (mins < 60) return `${mins}m`;
  const hrs = Math.floor(mins / 3600);
  if (hrs < 24) return `${hrs}h`;
  return `${Math.floor(hrs / 24)}d`;
}

export default function Feedback() {
  const { t } = useLang();
  const { toast } = useToast();
  const [suggestions, setSuggestions] = useState<SuggestionResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const [category, setCategory] = useState("ux");
  const [message, setMessage] = useState("");
  const [sending, setSending] = useState(false);

  const load = useCallback(async () => {
    try {
      setSuggestions(await fetchSuggestions());
    } catch {
      // show empty state on error
    } finally {
      setLoading(false);
    }
  }, []);

  useEffect(() => { load(); }, [load]);

  async function handleSubmit() {
    if (!message.trim()) return;
    setSending(true);
    try {
      await createSuggestion(category, message.trim());
      setMessage("");
      toast("Sugerencia enviada!");
      load();
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : "Error al enviar", "error");
    } finally {
      setSending(false);
    }
  }

  async function handleVote(id: string) {
    try {
      await voteSuggestion(id);
      setSuggestions((prev) =>
        prev.map((s) =>
          s.id === id
            ? { ...s, votes: s.votes + 1, voted_by_me: true }
            : s
        )
      );
    } catch (e: unknown) {
      toast(e instanceof Error ? e.message : "Error al votar", "error");
    }
  }

  return (
    <div className="page-feedback">
      <Header tag="FEEDBACK" />
      <main>
        <div className="wrap">
          {/* CTA bubble */}
          <div className="fb-cta-bubble">
            <div className="fb-cta-icon">
              <svg width="32" height="32" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.5" strokeLinecap="round" strokeLinejoin="round">
                <path d="M21 15a2 2 0 0 1-2 2H7l-4 4V5a2 2 0 0 1 2-2h14a2 2 0 0 1 2 2z"/>
              </svg>
            </div>
            <div>
              <h2 className="fb-cta-title">{t("fb.ctaTitle")}</h2>
              <p className="fb-cta-text">{t("fb.ctaText")}</p>
            </div>
          </div>

          <div className="page-top" style={{ paddingTop: "1rem" }}>
            <div>
              <h1>{t("fb.title")}</h1>
              <p className="sub">{t("fb.subtitle")}</p>
            </div>
          </div>

          {/* Suggestion input */}
          <div className="suggestion-input" style={{ marginTop: "1.5rem" }}>
            <select
              value={category}
              onChange={(e) => setCategory(e.target.value)}
              style={{ minWidth: 140 }}
            >
              {CATEGORIES.map((c) => (
                <option key={c} value={c}>{c}</option>
              ))}
            </select>
            <input
              type="text"
              placeholder={t("fb.placeholder")}
              value={message}
              onChange={(e) => setMessage(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && handleSubmit()}
              disabled={sending}
            />
            <button
              type="button"
              className="ms-btn ms-btn--accept"
              onClick={handleSubmit}
              disabled={sending || !message.trim()}
              style={{ whiteSpace: "nowrap" }}
            >
              {sending ? "..." : t("fb.send")}
            </button>
          </div>

          {/* Suggestion feed */}
          <div className="suggestion-feed">
            {loading && <p className="sub">Cargando...</p>}
            {!loading && suggestions.length === 0 && (
              <p className="sub">No hay sugerencias todavia. Se el primero!</p>
            )}
            {suggestions.map((s) => (
              <div className="suggestion-card" key={s.id}>
                <div className="suggestion-card__header">
                  <span
                    className="suggestion-category"
                    style={{ background: CATEGORY_COLORS[s.category] ?? "var(--accent)" }}
                  >
                    {s.category}
                  </span>
                  <span className="suggestion-time">{timeAgo(s.created_at)}</span>
                </div>
                <p className="suggestion-message">{s.message}</p>
                <div className="suggestion-votes">
                  <button
                    type="button"
                    className={`suggestion-vote-btn ${s.voted_by_me ? "suggestion-vote-btn--voted" : ""}`}
                    onClick={() => !s.voted_by_me && handleVote(s.id)}
                    disabled={s.voted_by_me}
                  >
                    {t("fb.yoTambien")}
                  </button>
                  <span className="m" style={{ fontSize: ".85rem" }}>{s.votes}</span>
                </div>
              </div>
            ))}
          </div>
        </div>
      </main>

      <footer>
        <div className="wrap foot">
          <p className="note">Todas las sugerencias son anonimas. Los votos ayudan al equipo a priorizar mejoras.</p>
          <span className="sig">Remo Feedback · 2026</span>
        </div>
      </footer>
    </div>
  );
}
