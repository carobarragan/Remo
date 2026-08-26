import { useState } from "react";
import { useLang } from "../../i18n";
import { useConsole } from "../../contexts/ConsoleContext";
import PageHeader from "../../components/console/PageHeader";
import KpiRow from "../../components/console/KpiRow";
import DataTable from "../../components/console/DataTable";
import PermissionWall from "../../components/console/PermissionWall";

interface ConciliationRow {
  id: string;
  poliza: string;
  insured: string;
  dateInfo: string;
  observation: string;
  observationSub: string;
  billed: number;
  recognized: number | "retenido";
  hasAlert: boolean;
  actions: { label: string; primary?: boolean }[];
}

const MOCK_ROWS: ConciliationRow[] = [
  { id: "1", poliza: "88-402", insured: "Lucía Ferrari", dateInfo: "21/08 · RUTA 2 KM 47", observation: "Excedente de 32 km", observationSub: "Póliza cubre 50 km; el taller elegido está a 82", billed: 82800, recognized: 22000, hasAlert: false, actions: [{ label: "Aprobar $22.000", primary: true }, { label: "Discutir" }] },
  { id: "2", poliza: "19-887", insured: "Ernesto Vidal", dateInfo: "18/08 · RUTA 2 KM 63", observation: "Grúa pesada, no plancha", observationSub: "Hilux 4x4 cargada; la plancha no podía", billed: 96100, recognized: 96100, hasAlert: false, actions: [{ label: "Aprobar completo", primary: true }, { label: "Discutir" }] },
  { id: "3", poliza: "44-891", insured: "Marina Rossi", dateInfo: "14/08 · AUTOPISTA KM 34", observation: "Daño denunciado en el traslado", observationSub: "Reclamo abierto · retenido hasta resolver", billed: 71400, recognized: "retenido", hasAlert: true, actions: [{ label: "Ver el reclamo", primary: true }, { label: "Comparar fotos" }] },
  { id: "4", poliza: "62-118", insured: "Hugo Peralta", dateInfo: "09/08 · GBA SUR", observation: "Falta una foto de entrega", observationSub: "El gruero cargó 3 de 4; sí hay código validado", billed: 38900, recognized: 38900, hasAlert: false, actions: [{ label: "Aprobar igual", primary: true }, { label: "Pedir la foto" }] },
];

export default function Conciliation() {
  const { t } = useLang();
  const { role } = useConsole();
  const [filter, setFilter] = useState("observed");

  // Permission check
  if (role === "read_only") {
    return (
      <PermissionWall
        title={t("ci.noPermissionTitle")}
        description={t("ci.noPermissionDesc")}
        adminName="Sofía Ledesma"
        onViewReadOnly={() => {}}
        onRequestAccess={() => {}}
      />
    );
  }

  const filtered = filter === "observed" ? MOCK_ROWS : MOCK_ROWS;

  return (
    <>
      <PageHeader
        breadcrumb={t("ci.concBreadcrumb")}
        title={t("ci.concTitle")}
        actions={<span className="cs-mono">AGOSTO 2026</span>}
      />

      <KpiRow items={[
        { label: "A APROBAR · AGOSTO", value: "$ 2.980.000", sub: "118 servicios · cierre el 05/09" },
        { label: "EN ORDEN", value: "109", sub: "$ 2.714.200 · listos para aprobar", color: "green" },
        { label: "OBSERVADOS", value: "9", sub: "$ 265.800 · requieren revisión", color: "amber" },
      ]} />

      <div style={{ display: "flex", gap: 8, marginBottom: 24 }}>
        <button className="cs-btn--secondary">{t("ci.exportSap")}</button>
        <button className="cs-btn--primary">{t("ci.approveInOrder")}</button>
      </div>

      <DataTable<ConciliationRow>
        filters={[
          { key: "observed", label: "OBSERVADOS 9" },
          { key: "order", label: "EN ORDEN 109" },
          { key: "approved", label: "YA APROBADOS 0" },
        ]}
        activeFilter={filter}
        onFilterChange={setFilter}
        columns={[
          { key: "poliza", header: "PÓLIZA", render: (r) => <div><span className="cs-mono">{r.poliza}</span><div className="cs-mono">{r.dateInfo}</div></div> },
          { key: "insured", header: "ASEGURADO", render: (r) => <strong>{r.insured}</strong> },
          { key: "observation", header: "OBSERVACIÓN", render: (r) => (
            <div>
              <strong>{r.observation}</strong>
              <div style={{ fontSize: 13, color: r.hasAlert ? "var(--bad)" : "var(--ink-secondary)" }}>{r.observationSub}</div>
            </div>
          )},
          { key: "billed", header: "FACTURADO", render: (r) => `$ ${r.billed.toLocaleString("es-AR")}` },
          { key: "recognized", header: "RECONOCIDO", render: (r) => (
            <span style={{ color: r.recognized === "retenido" ? "var(--muted)" : "var(--ok)" }}>
              {r.recognized === "retenido" ? "retenido" : `$ ${r.recognized.toLocaleString("es-AR")}`}
            </span>
          )},
          { key: "actions", header: "", render: (r) => (
            <div style={{ display: "flex", gap: 8 }}>
              {r.actions.map((a, i) => (
                <button key={i} className={a.primary ? "cs-btn--primary" : "cs-btn--secondary"} style={{ padding: "6px 12px", fontSize: 12, minHeight: 32 }}>
                  {a.label}
                </button>
              ))}
            </div>
          )},
        ]}
        data={filtered}
        rowKey={(r) => r.id}
      />

      <div className="ci-conc-footer">
        <div className="ci-conc-total">
          <span className="cs-mono">RECONOCIDO HASTA AHORA</span>
          <span className="ci-conc-amount">$ 2.871.200</span>
        </div>
        <div className="ci-conc-total">
          <span className="cs-mono">RETENIDO</span>
          <span className="ci-conc-amount ci-conc-amount--red">$ 108.800</span>
        </div>
      </div>
    </>
  );
}
