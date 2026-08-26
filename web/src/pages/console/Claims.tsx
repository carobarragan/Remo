import { useLang } from "../../i18n";
import PageHeader from "../../components/console/PageHeader";

interface Claim {
  id: string;
  serviceId: string;
  clientName: string;
  clientStatement: string;
  clientTime: string;
  operatorStatement: string;
  operatorTime: string;
  amount: number;
  photoCount: number;
}

const MOCK_CLAIM: Claim = {
  id: "1",
  serviceId: "44-891",
  clientName: "Marina Rossi",
  clientStatement: "Cuando lo bajaron en el taller vi el rayón en el paragolpes. Antes no estaba, lo lavé el día anterior.",
  clientTime: "15:40",
  operatorStatement: "El auto estaba en la banquina con pasto alto. Cargué con plancha y no toqué el paragolpes.",
  operatorTime: "16:12",
  amount: 48000,
  photoCount: 5,
};

export default function Claims() {
  const { t } = useLang();

  return (
    <>
      <PageHeader breadcrumb={t("ci.claimsBreadcrumb")} title={t("ci.claimsTitle")} />

      <div className="cs-split">
        <div className="cs-split-main">
          {/* Photo evidence */}
          <div className="ci-claim-photos">
            {[1, 2, 3, 4].map((i) => <div key={i} className="ci-claim-photo" />)}
            <div className="ci-claim-photo ci-claim-photo--more">+{MOCK_CLAIM.photoCount - 4}</div>
          </div>

          {/* Client statement */}
          <div className="ci-claim-statement">
            <span className="cs-mono">{t("ci.clientStatement")} · {MOCK_CLAIM.clientTime}</span>
            <blockquote className="ci-claim-quote">&ldquo;{MOCK_CLAIM.clientStatement}&rdquo;</blockquote>
          </div>

          {/* Operator statement */}
          <div className="ci-claim-statement">
            <span className="cs-mono">{t("ci.operatorStatement")} · {MOCK_CLAIM.operatorTime}</span>
            <blockquote className="ci-claim-quote">&ldquo;{MOCK_CLAIM.operatorStatement}&rdquo;</blockquote>
          </div>
        </div>

        <aside className="ct-sidebar">
          <button className="cs-btn--primary" style={{ width: "100%" }}>
            {t("ci.coverRepair")} {MOCK_CLAIM.amount.toLocaleString("es-AR")}
          </button>
          <button className="cs-btn--secondary" style={{ width: "100%", marginTop: 8 }}>{t("ci.chargeToCompany")}</button>
          <button className="cs-btn--secondary" style={{ width: "100%", marginTop: 8 }}>{t("ci.rejectWithEvidence")}</button>
          <button className="cs-btn--secondary" style={{ width: "100%", marginTop: 8 }}>{t("ci.requestExpertise")}</button>
        </aside>
      </div>
    </>
  );
}
