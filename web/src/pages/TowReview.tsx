import { useLang } from "../i18n";
import DocumentChecklist from "../components/DocumentChecklist";

export default function TowReview() {
  const { t } = useLang();

  // Placeholder data — will come from GET /operator/onboarding/status
  const docs = [
    { name: t("to.personalData"), status: "ok" as const },
    { name: t("to.unitAndCapacity"), status: "ok" as const },
    { name: t("to.licenseAndInsurance"), status: "reviewing" as const },
    { name: t("to.vtv"), status: "error" as const, detail: "La foto salio borrosa, no se lee la fecha", onAction: () => {}, actionLabel: t("to.upload") },
  ];

  return (
    <div className="to-page to-review">
      <div className="to-review-status">
        <span className="to-dot to-dot--orange to-dot--pulse" />
        <span className="to-mono">{t("to.inReview")}</span>
      </div>

      <h1 className="to-review-title">{t("to.reviewTitle")}</h1>
      <p className="to-review-sub">{t("to.reviewSub")}</p>

      <DocumentChecklist items={docs} />

      <div className="to-review-while-wait">
        <div className="to-section-label">{t("to.whileYouWait")}</div>
        <p className="to-review-practice-desc">{t("to.practiceDesc")}</p>
        <button className="to-cta--secondary">{t("to.practiceBtn")}</button>
      </div>

      <button className="to-cta--secondary" style={{ marginTop: 16 }}>
        {t("to.talkSupport")}
      </button>

      <div className="to-review-footer">
        {t("to.registrationStarted").replace("{date}", "21/08").replace("{code}", "GR-1187")}
      </div>
    </div>
  );
}
