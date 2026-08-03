import Header from "../components/Header";
import { useLang } from "../i18n";

export default function MyServices() {
  const { t } = useLang();
  return (
    <div className="page-myservices">
      <Header tag="SERVICES" />
      <main>
        <div className="wrap" style={{ paddingTop: "4rem", textAlign: "center" }}>
          <h1>{t("ms.title")}</h1>
          <p className="sub">{t("ms.subtitle")}</p>
        </div>
      </main>
    </div>
  );
}
