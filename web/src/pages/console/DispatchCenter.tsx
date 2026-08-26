import { useState, useEffect, useCallback, useMemo } from "react";
import { useLang } from "../../i18n";
import { useConsole } from "../../contexts/ConsoleContext";
import { fetchDispatches, fetchCandidates, type DispatchResponse, type CandidateResponse } from "../../api";
import PageHeader from "../../components/console/PageHeader";
import KpiRow from "../../components/console/KpiRow";
import DataTable from "../../components/console/DataTable";
import DetailPanel from "../../components/console/DetailPanel";

type Filter = "unassigned" | "active" | "all";

const STATUS_BADGE: Record<string, { cls: string; label: string }> = {
  requested: { cls: "bad", label: "SIN ASIGNAR" },
  offered: { cls: "bad", label: "SIN ASIGNAR" },
  assigned: { cls: "live", label: "ASIGNADA" },
  on_route: { cls: "live", label: "EN CAMINO" },
  on_site: { cls: "live", label: "EN EL LUGAR" },
  towing: { cls: "live", label: "EN TRASLADO" },
  delivered: { cls: "ok", label: "ENTREGADO" },
  entered_shop: { cls: "ok", label: "EN TALLER" },
  exited_shop: { cls: "ok", label: "RETIRADO" },
  cancelled: { cls: "warn", label: "CANCELADO" },
};

function elapsed(dttm: number): string {
  const mins = Math.floor((Date.now() - dttm) / 60_000);
  if (mins < 60) return `${mins} min`;
  return `${Math.floor(mins / 60)}h ${mins % 60}m`;
}

export default function DispatchCenter() {
  const { t } = useLang();
  const { activeOrg } = useConsole();
  const [dispatches, setDispatches] = useState<DispatchResponse[]>([]);
  const [filter, setFilter] = useState<Filter>("unassigned");
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [candidates, setCandidates] = useState<CandidateResponse[]>([]);
  const [lastRefresh, setLastRefresh] = useState(0);
  const [, setTick] = useState(0);

  const load = useCallback(async () => {
    try {
      const data = await fetchDispatches();
      setDispatches(data);
      setLastRefresh(Date.now());
    } catch { /* ignore */ }
  }, []);

  useEffect(() => { load(); const id = setInterval(load, 4_000); return () => clearInterval(id); }, [load]);
  useEffect(() => { const id = setInterval(() => setTick((t) => t + 1), 1_000); return () => clearInterval(id); }, []);

  const unassigned = useMemo(() => dispatches.filter((d) => d.status === "requested" || d.status === "offered"), [dispatches]);
  const active = useMemo(() => dispatches.filter((d) => ["assigned", "on_route", "on_site", "towing"].includes(d.status)), [dispatches]);
  const today = useMemo(() => {
    const start = new Date(); start.setHours(0, 0, 0, 0);
    return dispatches.filter((d) => ["delivered", "entered_shop", "exited_shop"].includes(d.status) && d.dttm_created >= start.getTime());
  }, [dispatches]);

  const filtered = useMemo(() => {
    switch (filter) {
      case "unassigned": return unassigned;
      case "active": return active;
      default: return dispatches;
    }
  }, [filter, unassigned, active, dispatches]);

  const selectedDispatch = useMemo(() => dispatches.find((d) => d.id === selectedId) ?? null, [dispatches, selectedId]);

  useEffect(() => {
    if (!selectedId) { setCandidates([]); return; }
    fetchCandidates(selectedId).then(setCandidates).catch(() => setCandidates([]));
  }, [selectedId]);

  const refreshAgo = Math.max(0, Math.floor((Date.now() - lastRefresh) / 1_000));

  const overFourMin = unassigned.filter((d) => (Date.now() - d.dttm_created) > 4 * 60_000).length;

  // suppress unused warning — activeOrg available for future org-scoped filtering
  void activeOrg;

  return (
    <>
      <PageHeader
        breadcrumb={t("cd.breadcrumb")}
        title={t("cd.title")}
        actions={
          <>
            <button className="cs-btn--secondary">{t("cd.exportShift")}</button>
            <button className="cs-btn--primary">{t("cd.assignOldest")}</button>
          </>
        }
      />

      <KpiRow items={[
        { label: t("cd.unassigned"), value: unassigned.length, sub: overFourMin > 0 ? t("cd.overFourMin") : undefined, color: unassigned.length > 0 ? "red" : "default" },
        { label: t("cd.active"), value: active.length, color: "default" },
        { label: t("cd.freeUnits"), value: `—`, sub: t("cd.freeUnitsSub") },
        { label: t("cd.avgWait"), value: `—`, sub: t("cd.avgWaitSub") },
        { label: t("cd.closedToday"), value: today.length },
      ]} />

      <div className="cs-split">
        <div className="cs-split-main">
          <DataTable<DispatchResponse>
            filters={[
              { key: "unassigned", label: `${t("cd.unassigned")} ${unassigned.length}` },
              { key: "active", label: `${t("cd.active")} ${active.length}` },
              { key: "all", label: `${t("cd.all")} ${dispatches.length}` },
            ]}
            activeFilter={filter}
            onFilterChange={(k) => setFilter(k as Filter)}
            refreshLabel={t("cd.refreshedAgo").replace("{s}", String(refreshAgo))}
            columns={[
              { key: "id", header: t("cd.colService"), render: (d) => <span className="cs-mono">#{d.id.slice(0, 4)}</span> },
              { key: "vehicle", header: t("cd.colVehicle"), render: (d) => (
                <div>
                  <strong>{d.vehicle.plate}</strong>
                  <div className="cs-mono" style={{ fontSize: 11 }}>{d.vehicle.class}</div>
                </div>
              )},
              { key: "origin", header: t("cd.colOrigin"), render: (d) => (
                <span>{d.incident_lat ? `${d.incident_lat.toFixed(2)}, ${d.incident_lon?.toFixed(2)}` : "—"}</span>
              )},
              { key: "wait", header: t("cd.colWait"), render: (d) => {
                const mins = Math.floor((Date.now() - d.dttm_created) / 60_000);
                const isLong = mins > 4;
                return <span style={{ color: isLong ? "var(--bad)" : undefined, fontFamily: "var(--font-mono)" }}>{elapsed(d.dttm_created)}</span>;
              }},
              { key: "status", header: t("cd.colStatus"), render: (d) => {
                const badge = STATUS_BADGE[d.status] ?? { cls: "warn", label: d.status };
                return <span className={`cs-badge cs-badge--${badge.cls}`}><span className="cs-badge-dot" />{badge.label}</span>;
              }},
              { key: "actions", header: "", render: (d) => {
                const isUnassigned = d.status === "requested" || d.status === "offered";
                return (
                  <div style={{ display: "flex", gap: 8, justifyContent: "flex-end" }}>
                    {isUnassigned && (
                      <button className="cs-btn--primary" style={{ padding: "6px 16px", fontSize: 13, minHeight: 36 }} onClick={(e) => { e.stopPropagation(); setSelectedId(d.id); }}>
                        {t("cd.assignBtn")}
                      </button>
                    )}
                    {d.assigned_operator_name && <span style={{ color: "var(--ink-secondary)", fontSize: 13 }}>{d.assigned_operator_name}</span>}
                    <button className="cs-btn--secondary" style={{ padding: "6px 8px", minHeight: 36, minWidth: 36 }}>…</button>
                  </div>
                );
              }},
            ]}
            data={filtered}
            rowKey={(d) => d.id}
            onRowClick={(d) => setSelectedId(d.id === selectedId ? null : d.id)}
            selectedKey={selectedId}
            emptyMessage={t("cd.noDispatches")}
          />
        </div>

        {selectedDispatch && (
          <DetailPanel
            title={t("cd.assignTitle").replace("{id}", selectedDispatch.id.slice(0, 4))}
            badge={`${selectedDispatch.vehicle.plate} · ${selectedDispatch.vehicle.class}`}
            onClose={() => setSelectedId(null)}
          >
            {/* Map placeholder */}
            <div className="cd-map-placeholder">
              <span className="cs-mono">MAPA · {candidates.length} GRÚAS LIBRES</span>
            </div>

            {/* Candidates */}
            <div className="cs-mono" style={{ margin: "16px 0 12px" }}>{t("cd.candidatesHeader")}</div>
            {candidates.map((c, i) => (
              <div key={c.unit_id} className="cd-candidate">
                <div className="cd-candidate-avatar" />
                <div className="cd-candidate-info">
                  <strong>{c.plate}</strong>
                  <div className="cs-mono">{c.tow_type} · ETA {Math.round(c.eta_seconds / 60)} {t("cd.avgWaitSub")}</div>
                </div>
                <button className={i === 0 ? "cs-btn--primary" : "cs-btn--secondary"} style={{ padding: "8px 20px", fontSize: 13, minHeight: 36 }}>
                  {t("cd.assignCandidate")}
                </button>
              </div>
            ))}

            {/* Service detail */}
            <div style={{ borderTop: "1px solid var(--border)", marginTop: 16, paddingTop: 16 }}>
              <div className="cd-detail-row">
                <span className="cd-detail-label">{t("cd.detailClient")}</span>
                <span>{selectedDispatch.assigned_operator_name ?? "—"}</span>
              </div>
              <div className="cd-detail-row">
                <span className="cd-detail-label">{t("cd.detailRate")}</span>
                <span style={{ fontWeight: 600 }}>$ 60.800</span>
              </div>
            </div>
          </DetailPanel>
        )}
      </div>
    </>
  );
}
