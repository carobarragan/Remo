import { useLang } from "../../i18n";
import PageHeader from "../../components/console/PageHeader";
import DataTable from "../../components/console/DataTable";

interface Shop {
  id: string;
  name: string;
  address: string;
  zone: string;
  hours: string;
  specialty: string;
  status: "active" | "closed" | "vacation";
}

// Placeholder data matching mockup 10c — will come from GET /shops
const MOCK_SHOPS: Shop[] = [
  { id: "1", name: "Taller Sur", address: "Av. Lastra 890", zone: "Chascomús", hours: "08-19 · L A S", specialty: "Multimarca", status: "active" },
  { id: "2", name: "Concesionaria Fiat", address: "Ruta 2 km 41", zone: "Ruta 2", hours: "09-18 · L A V", specialty: "Fiat oficial", status: "active" },
  { id: "3", name: "Taller Norte", address: "Belgrano 250", zone: "Ruta 11", hours: "CERRADO", specialty: "Chapa y pintura", status: "vacation" },
  { id: "4", name: "Playa de guarda La Plata", address: "Camino Centenario 4400", zone: "La Plata", hours: "24 HS", specialty: "Guarda", status: "active" },
];

export default function ShopsAdmin() {
  const { t } = useLang();

  return (
    <div className="cs-split">
      <div className="cs-split-main">
        <PageHeader
          breadcrumb={t("cd.shopsBreadcrumb")}
          title={t("cd.shopsTitle")}
          actions={<button className="cs-btn--primary">{t("cd.addShop")}</button>}
        />
        <DataTable<Shop>
          columns={[
            { key: "name", header: t("cd.shopsColName"), render: (s) => <div><strong>{s.name}</strong><div className="cs-mono">{s.address}</div></div> },
            { key: "zone", header: t("cd.shopsColZone"), render: (s) => s.zone },
            { key: "hours", header: t("cd.shopsColHours"), render: (s) => <span className="cs-mono">{s.hours}</span> },
            { key: "specialty", header: t("cd.shopsColSpecialty"), render: (s) => s.specialty },
            { key: "status", header: t("cd.shopsColStatus"), render: (s) => (
              <span className={`cs-badge cs-badge--${s.status === "active" ? "ok" : "warn"}`}>
                {s.status === "active" ? t("cd.shopsStatusActive") : s.status === "vacation" ? t("cd.shopsStatusVacation") : t("cd.shopsStatusClosed")}
              </span>
            )},
          ]}
          data={MOCK_SHOPS}
          rowKey={(s) => s.id}
        />
        <p className="cs-footnote">{t("cd.shopsNote")}</p>
      </div>
    </div>
  );
}
