import { useState } from "react";
import { useLang } from "../../i18n";
import { useConsole } from "../../contexts/ConsoleContext";
import PageHeader from "../../components/console/PageHeader";
import KpiRow from "../../components/console/KpiRow";
import DataTable from "../../components/console/DataTable";
import DetailPanel from "../../components/console/DetailPanel";
import HorizontalBarChart from "../../components/console/HorizontalBarChart";
import EmptyState from "../../components/console/EmptyState";

// Placeholder data matching mockup 7a
interface ServiceRow {
  id: string;
  poliza: string;
  insured: string;
  origin: string;
  wait: number;
  cost: number;
  slaOk: boolean;
}

const MOCK_SERVICES: ServiceRow[] = [
  { id: "88-402", poliza: "88-402", insured: "Lucía Ferrari", origin: "Ruta 2, km 47", wait: 62, cost: 82800, slaOk: false },
  { id: "71-338", poliza: "71-338", insured: "Diego Sánchez", origin: "Ruta 11, km 12", wait: 22, cost: 41200, slaOk: true },
  { id: "44-891", poliza: "44-891", insured: "Marina Rossi", origin: "Autopista km 34", wait: 28, cost: 71400, slaOk: true },
  { id: "19-887", poliza: "19-887", insured: "Ernesto Vidal", origin: "Ruta 2, km 63", wait: 19, cost: 96100, slaOk: true },
];

const MOCK_ZONES = [
  { label: "CABA", value: 18, display: "18 min", color: "green" as const },
  { label: "GBA Sur", value: 26, display: "26 min", color: "green" as const },
  { label: "Ruta 2", value: 39, display: "39 min", color: "amber" as const },
  { label: "Ruta 11", value: 52, display: "52 min", color: "red" as const },
];

export default function Summary() {
  const { t } = useLang();
  const { orgType, activeOrg } = useConsole();
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [filter, setFilter] = useState("all");
  const [showEmpty, setShowEmpty] = useState(false);

  if (orgType === "tow_company") {
    return <div className="cs-page">{t("cs.loading")}</div>;
  }

  // Insurer view
  if (showEmpty) {
    return (
      <>
        <PageHeader
          breadcrumb={activeOrg?.org.name ?? ""}
          title={t("ci.summaryTitle")}
          actions={<span className="cs-mono">AGOSTO 2026</span>}
        />
        <KpiRow items={[
          { label: t("ci.sla"), value: "—" },
          { label: t("ci.avgWait"), value: "—" },
          { label: t("ci.avgCost"), value: "—" },
          { label: t("ci.claims"), value: "—" },
        ]} />
        <EmptyState
          title={t("ci.emptyTitle")}
          description={t("ci.emptyDesc")}
          primaryLabel={t("ci.viewExample")}
          secondaryLabel={t("ci.inviteTeam")}
          onPrimary={() => setShowEmpty(false)}
        />
      </>
    );
  }

  const selected = MOCK_SERVICES.find((s) => s.id === selectedId);
  const filteredServices = filter === "sla" ? MOCK_SERVICES.filter((s) => !s.slaOk) : MOCK_SERVICES;
  const outOfSla = MOCK_SERVICES.filter((s) => !s.slaOk).length;

  return (
    <>
      <PageHeader
        breadcrumb={activeOrg?.org.name ?? ""}
        title={t("ci.summaryTitle")}
        actions={<span className="cs-mono">AGOSTO 2026</span>}
      />

      <KpiRow items={[
        { label: t("ci.sla"), value: "94,2%", sub: "+2,1 vs julio · Objetivo: 90% en 45 min", color: "green" },
        { label: t("ci.avgWait"), value: "31", sub: "min · Antes de Remo: 68 min" },
        { label: t("ci.avgCost"), value: "$25.254", sub: "118 servicios este mes" },
        { label: t("ci.openClaims"), value: "2", sub: "Daño denunciado en traslado", color: "red" },
        { label: t("ci.satisfaction"), value: "4,8 ★", sub: "91 de 118 calificaron" },
      ]} />

      <div className="cs-split">
        <div className="cs-split-main">
          <DataTable<ServiceRow>
            filters={[
              { key: "sla", label: `FUERA DE SLA ${outOfSla}` },
              { key: "all", label: `TODOS ${MOCK_SERVICES.length}` },
            ]}
            activeFilter={filter}
            onFilterChange={setFilter}
            columns={[
              { key: "poliza", header: "PÓLIZA", render: (s) => <span className="cs-mono">{s.poliza}</span> },
              { key: "insured", header: "ASEGURADO", render: (s) => <strong>{s.insured}</strong> },
              { key: "origin", header: "ORIGEN", render: (s) => s.origin },
              { key: "wait", header: "ESPERA", render: (s) => (
                <span style={{ color: s.wait > 45 ? "var(--bad)" : s.wait > 30 ? "var(--accent-hi)" : "var(--ok)", fontFamily: "var(--font-mono)" }}>
                  {s.wait} min
                </span>
              )},
              { key: "cost", header: "COSTO", render: (s) => `$ ${s.cost.toLocaleString("es-AR")}` },
            ]}
            data={filteredServices}
            rowKey={(s) => s.id}
            onRowClick={(s) => setSelectedId(s.id === selectedId ? null : s.id)}
            selectedKey={selectedId}
          />

          <HorizontalBarChart title="ESPERA POR ZONA · AGOSTO" items={MOCK_ZONES} />
          <p className="cs-footnote">Ruta 11 es la única zona fuera de objetivo. Hay 3 grúas pesadas para 180 km de traza.</p>
        </div>

        {selected && (
          <DetailPanel
            title={`Servicio ${selected.poliza}`}
            badge={selected.slaOk ? undefined : "FUERA DE SLA"}
            onClose={() => setSelectedId(null)}
          >
            {/* Timeline */}
            <div className="ci-timeline">
              <div className="ci-timeline-item ci-timeline-item--done">
                <span className="ci-timeline-dot" />
                <div>
                  <strong>Pedido recibido - cobertura verificada</strong>
                  <div className="cs-mono">14:02 · AUTOMÁTICO</div>
                </div>
              </div>
              <div className="ci-timeline-item ci-timeline-item--warn">
                <span className="ci-timeline-dot" />
                <div>
                  <strong>Ninguna grúa aceptó · 18 min</strong>
                  <div className="cs-mono" style={{ color: "var(--accent-hi)" }}>CAUSA DEL INCUMPLIMIENTO</div>
                </div>
              </div>
              <div className="ci-timeline-item ci-timeline-item--done">
                <span className="ci-timeline-dot" />
                <div>
                  <strong>Asignada a Martín Quiroga</strong>
                  <div className="cs-mono">14:20 · RADIO AMPLIADO A 60 KM</div>
                </div>
              </div>
              <div className="ci-timeline-item ci-timeline-item--done">
                <span className="ci-timeline-dot" />
                <div>
                  <strong>Entregado en Taller Sur</strong>
                  <div className="cs-mono">15:04 · CÓDIGO 4719 VALIDADO</div>
                </div>
              </div>
            </div>

            {/* Evidence */}
            <div className="cs-mono" style={{ margin: "16px 0 8px" }}>EVIDENCIA FOTOGRÁFICA · ANTES Y DESPUÉS</div>
            <div className="ci-evidence-grid">
              {[1, 2, 3, 4].map((i) => <div key={i} className="ci-evidence-thumb" />)}
            </div>
            <p className="cs-footnote">Con fecha, hora y GPS. Es lo que cierra un reclamo por daño sin peritaje.</p>

            <div style={{ display: "flex", flexDirection: "column", gap: 8, marginTop: 16 }}>
              <button className="cs-btn--primary">Descargar informe del servicio</button>
              <button className="cs-btn--secondary">Abrir un reclamo</button>
            </div>
          </DetailPanel>
        )}
      </div>
    </>
  );
}
