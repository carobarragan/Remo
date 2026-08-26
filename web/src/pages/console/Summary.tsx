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
    return <TowCompanySummary />;
  }

  // Insurer view
  if (showEmpty) {
    return (
      <>
        <PageHeader
          breadcrumb={activeOrg?.org.name ?? ""}
          title={t("ci.summaryTitle")}
          actions={<span className="cs-mono">{t("ci.summaryPeriod")}</span>}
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
        actions={<span className="cs-mono">{t("ci.summaryPeriod")}</span>}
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
              { key: "sla", label: `${t("ci.outOfSlaFilter")} ${outOfSla}` },
              { key: "all", label: `${t("ci.allFilter")} ${MOCK_SERVICES.length}` },
            ]}
            activeFilter={filter}
            onFilterChange={setFilter}
            columns={[
              { key: "poliza", header: t("ci.colPoliza"), render: (s) => <span className="cs-mono">{s.poliza}</span> },
              { key: "insured", header: t("ci.colInsured"), render: (s) => <strong>{s.insured}</strong> },
              { key: "origin", header: t("ci.colOrigin"), render: (s) => s.origin },
              { key: "wait", header: t("ci.colWait"), render: (s) => (
                <span style={{ color: s.wait > 45 ? "var(--bad)" : s.wait > 30 ? "var(--accent-hi)" : "var(--ok)", fontFamily: "var(--font-mono)" }}>
                  {s.wait} min
                </span>
              )},
              { key: "cost", header: t("ci.colCost"), render: (s) => `$ ${s.cost.toLocaleString("es-AR")}` },
            ]}
            data={filteredServices}
            rowKey={(s) => s.id}
            onRowClick={(s) => setSelectedId(s.id === selectedId ? null : s.id)}
            selectedKey={selectedId}
          />

          <HorizontalBarChart title={t("ci.waitZoneChart")} items={MOCK_ZONES} />
          <p className="cs-footnote">Ruta 11 es la única zona fuera de objetivo. Hay 3 grúas pesadas para 180 km de traza.</p>
        </div>

        {selected && (
          <DetailPanel
            title={`Servicio ${selected.poliza}`}
            badge={selected.slaOk ? undefined : t("ci.outOfSlaBadge")}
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
              <button className="cs-btn--primary">{t("ci.downloadReport")}</button>
              <button className="cs-btn--secondary">{t("ci.openClaim")}</button>
            </div>
          </DetailPanel>
        )}
      </div>
    </>
  );
}

function TowCompanySummary() {
  const { t } = useLang();
  const { activeOrg } = useConsole();

  const MOCK_PERF = [
    { name: "Martín Quiroga", unit: "PLANCHA · AB 421 KJ", services: 38, arrival: 22, rating: 4.9, billed: 962400 },
    { name: "Rubén Sosa", unit: "PLANCHA · AC 118 PL", services: 31, arrival: 34, rating: 4.7, billed: 788100 },
    { name: "Julieta Álvarez", unit: "PLANCHA · AD 774 MN", services: 27, arrival: 24, rating: 5.0, billed: 701900 },
    { name: "Diego Ramírez", unit: "PESADA · AA 093 TR", services: 22, arrival: 26, rating: 4.8, billed: 418800 },
  ];

  const MOCK_INSURERS = [
    { label: "La Caja", value: 2980000, display: "$ 2.980.000", color: "amber" as const },
    { label: "Sancor", value: 1560000, display: "$ 1.560.000", color: "amber" as const },
    { label: "Particulares", value: 452000, display: "$ 452.000", color: "amber" as const },
  ];

  const MOCK_EXPIRY = [
    { doc: "VTV · AC 118 PL", days: "EN 9 DÍAS", urgent: true },
    { doc: "Seguro · AA 093 TR", days: "EN 34 DÍAS", urgent: false },
    { doc: "Licencia · D. Ramírez", days: "EN 7 MESES", urgent: false },
  ];

  return (
    <>
      <PageHeader breadcrumb={activeOrg?.org.name ?? ""} title={t("ct.summaryTitle")} actions={<span className="cs-mono">{t("ct.summaryPeriod")}</span>} />

      <KpiRow items={[
        { label: t("ct.toCollect"), value: "$ 2.871.200", sub: "Aprobado · se paga el 15/09", color: "green" },
        { label: t("ct.inReview"), value: "$ 108.800", sub: "2 observados · 1 reclamo", color: "amber" },
        { label: t("ct.services"), value: "118", sub: "+22 vs julio" },
        { label: t("ct.acceptRate"), value: "71%", sub: "Rechazar de más baja tu prioridad" },
        { label: t("ct.avgArrival"), value: "27", sub: "min · Objetivo de La Caja: 45" },
      ]} />

      <div className="cs-split">
        <div className="cs-split-main">
          <DataTable
            columns={[
              { key: "name", header: t("ct.colDriver"), render: (r: typeof MOCK_PERF[0]) => <strong>{r.name}</strong> },
              { key: "unit", header: t("ct.colUnit"), render: (r: typeof MOCK_PERF[0]) => <span className="cs-mono">{r.unit}</span> },
              { key: "services", header: t("ct.colServices"), render: (r: typeof MOCK_PERF[0]) => r.services },
              { key: "arrival", header: t("ct.colArrival"), render: (r: typeof MOCK_PERF[0]) => (
                <span style={{ color: r.arrival > 30 ? "var(--accent-hi)" : "var(--ok)", fontFamily: "var(--font-mono)" }}>{r.arrival} min</span>
              )},
              { key: "rating", header: t("ct.colRating"), render: (r: typeof MOCK_PERF[0]) => r.rating.toFixed(1) },
              { key: "billed", header: t("ct.colBilled"), render: (r: typeof MOCK_PERF[0]) => `$ ${r.billed.toLocaleString("es-AR")}` },
            ]}
            data={MOCK_PERF}
            rowKey={(r: typeof MOCK_PERF[0]) => r.name}
          />

          <HorizontalBarChart title={t("ct.byInsurer")} items={MOCK_INSURERS} />
        </div>

        <aside className="ct-sidebar">
          {/* Open claim alert */}
          <div className="ct-alert ct-alert--red">
            <span className="cs-mono" style={{ color: "var(--bad)" }}>{t("ct.openClaim")}</span>
            <p>Servicio del 14/08, Fiat Cronos. Se retienen $71.400 hasta resolver.</p>
            <a href="#" className="ct-alert-link">{t("ct.viewEvidence")}</a>
          </div>

          {/* Fleet expiry */}
          <div className="ct-expiry">
            <span className="cs-mono">{t("ct.fleetExpiry")}</span>
            {MOCK_EXPIRY.map((e, i) => (
              <div key={i} className="ct-expiry-item">
                <span>{e.doc}</span>
                <span className="cs-mono" style={{ color: e.urgent ? "var(--bad)" : e.days.includes("34") ? "var(--accent-hi)" : "var(--muted)" }}>{e.days}</span>
              </div>
            ))}
            <p className="cs-footnote" style={{ marginTop: 8 }}>Una unidad con papeles vencidos no recibe ofertas.</p>
          </div>

          <button className="cs-btn--primary" style={{ width: "100%", marginTop: 16 }}>{t("ct.downloadSettlement")}</button>
          <button className="cs-btn--secondary" style={{ width: "100%", marginTop: 8 }}>{t("ct.addUnit")}</button>
        </aside>
      </div>
    </>
  );
}
