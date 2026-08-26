import { useLang } from "../../i18n";
import PageHeader from "../../components/console/PageHeader";

interface Member {
  id: string;
  name: string;
  email: string;
  role: string;
  roleLabel: string;
  roleColor: string;
}

// Placeholder data matching mockup 10c
const MOCK_MEMBERS: Member[] = [
  { id: "1", name: "Sofía Ledesma", email: "sledesma@lacaja.com.ar", role: "billing", roleLabel: "APRUEBA PAGOS", roleColor: "var(--ok)" },
  { id: "2", name: "Nicolás Ferrer", email: "nferrer@lacaja.com.ar", role: "read_only", roleLabel: "SOLO LECTURA", roleColor: "var(--muted)" },
  { id: "3", name: "Mesa de operaciones", email: "4 personas · turnos rotativos", role: "dispatch", roleLabel: "DESPACHA", roleColor: "var(--ink)" },
];

export default function AdminPanel() {
  const { t } = useLang();

  return (
    <>
      <PageHeader breadcrumb={t("cd.adminBreadcrumb")} title={t("cd.adminTitle")} />

      <div className="cd-admin-section">
        <h2 className="cd-admin-subtitle">{t("cd.usersPermissions")}</h2>
        <div className="cd-members-list">
          {MOCK_MEMBERS.map((m) => (
            <div key={m.id} className="cd-member">
              <div className="cd-member-avatar" />
              <div className="cd-member-info">
                <strong>{m.name}</strong>
                <span className="cs-mono">{m.email}</span>
              </div>
              <span className="cs-mono" style={{ color: m.roleColor }}>{m.roleLabel}</span>
            </div>
          ))}
        </div>

        <div className="cs-warning" style={{ borderLeft: "2px solid var(--warn)", background: "var(--warn-dim)", padding: "12px 16px", margin: "16px 0" }}>
          {t("cd.permissionWarning")}
        </div>

        <div style={{ display: "flex", gap: 12 }}>
          <button className="cs-btn--secondary">{t("cd.inviteSomeone")}</button>
          <button className="cs-btn--secondary">{t("cd.viewActivity")}</button>
        </div>
      </div>
    </>
  );
}
