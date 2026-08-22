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

  const operatorName = dispatch?.assigned_operator_name ?? "el gruista";

  return (
    <div className="dr-page dr-review">
      <header className="dr-header">
        <span className="dr-logo">REMO</span>
      </header>

      {/* Status */}
      <div className="dr-status" style={{ justifyContent: "center" }}>
        <span className="dr-status-dot dr-status-dot--orange" />
        {t("dr.review.completed").toUpperCase()}
      </div>

      {/* Header */}
      <div className="dr-review-header">
        <h1>{t("dr.review.atShop")}</h1>
      </div>

      {/* Avatar */}
      <div className="dr-review-avatar">👤</div>

      {/* Question */}
      <p className="dr-review-question">
        {t("dr.review.howWas")} {operatorName}?
      </p>

      {/* Stars */}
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

      {/* Tags */}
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

      {/* Service detail */}
      <div className="dr-review-detail">
        <span className="dr-review-detail-label">{t("dr.review.serviceDetail")}</span>
        <div className="dr-review-detail-row">
          <span>{t("dr.review.distance")} 32 km</span>
          <span>$ 60.800</span>
        </div>
        <div className="dr-review-detail-row">
          <span>Cubre La Caja</span>
          <span>- $ 60.800</span>
        </div>
        <div className="dr-review-detail-row dr-review-detail-row--total">
          <span>{t("dr.review.youPay")}</span>
          <span>$ 0</span>
        </div>
      </div>

      {/* Submit */}
      <button className="dr-cta" onClick={handleSubmit} disabled={score === 0 || sending}>
        {t("dr.review.send")}
      </button>

      <button className="dr-review-link">
        {t("dr.review.downloadReceipt")}
      </button>
    </div>
  );
}
