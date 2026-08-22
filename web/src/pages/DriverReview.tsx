import { useState } from "react";
import { useParams, useNavigate } from "react-router-dom";
import { useLang } from "../i18n";
import { useDriver } from "../contexts/DriverContext";
import { createReview } from "../api";

const TAGS = ["tagFast", "tagCareful", "tagFriendly"] as const;

export default function DriverReview() {
  const { t } = useLang();
  const { id } = useParams<{ id: string }>();
  const nav = useNavigate();
  const { dispatch } = useDriver();

  const [score, setScore] = useState(0);
  const [tags, setTags] = useState<string[]>([]);
  const [sending, setSending] = useState(false);

  function toggleTag(tag: string) {
    setTags((prev) => prev.includes(tag) ? prev.filter((t) => t !== tag) : [...prev, tag]);
  }

  async function handleSubmit() {
    if (!id || score === 0 || sending) return;
    setSending(true);
    try {
      const sentiment = score >= 4 ? "positive" : score >= 3 ? "neutral" : "negative";
      await createReview({ dispatch_id: id, score, tags, sentiment });
      nav("/home", { replace: true });
    } catch { /* ignore */ }
    finally { setSending(false); }
  }

  return (
    <div className="dr-page dr-review">
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
        <span className="dr-dot--green">●</span>
      </header>

      <div className="dr-review-header">
        <h1>{t("dr.review.completed")}</h1>
        <p>{t("dr.review.atShop")}</p>
      </div>

      <p style={{ textAlign: "center", color: "var(--ink-secondary)", fontSize: "0.875rem" }}>
        {t("dr.review.howWas")}
      </p>

      <div className="dr-review-stars">
        {[1, 2, 3, 4, 5].map((s) => (
          <span
            key={s}
            className={`dr-review-star ${s <= score ? "dr-review-star--active" : ""}`}
            onClick={() => setScore(s)}
          >
            ★
          </span>
        ))}
      </div>

      <div className="dr-review-tags">
        {TAGS.map((tag) => (
          <button
            key={tag}
            className={`dr-review-tag ${tags.includes(tag) ? "dr-review-tag--selected" : ""}`}
            onClick={() => toggleTag(tag)}
          >
            {t(`dr.review.${tag}`)}
          </button>
        ))}
      </div>

      {dispatch && (
        <div className="dr-review-detail">
          <h3 style={{ margin: "0 0 0.5rem", fontSize: "0.875rem" }}>{t("dr.review.serviceDetail")}</h3>
          <div className="dr-review-detail-row">
            <span>{t("dr.review.distance")}</span>
            <span>{dispatch.assigned_unit_tow_type ?? "—"}</span>
          </div>
          <div className="dr-review-detail-row">
            <span>{t("dr.review.insurance")}</span>
            <span>100%</span>
          </div>
          <div className="dr-review-detail-row">
            <span>{t("dr.review.youPay")}</span>
            <span>$0</span>
          </div>
        </div>
      )}

      <button className="dr-cta" onClick={handleSubmit} disabled={score === 0 || sending}>
        {t("dr.review.send")}
      </button>

      <button className="dr-cta--secondary" style={{ marginTop: "0.5rem" }}>
        {t("dr.review.downloadReceipt")}
      </button>
    </div>
  );
}
