import { createContext, useContext, useState, useEffect, useCallback, type ReactNode } from "react";
import { fetchMemberships, type OrgMembership, type OrgType, type OrgRole } from "../api/console.api";

const ORG_KEY = "remo-active-org";

interface ConsoleCtx {
  orgs: OrgMembership[];
  activeOrg: OrgMembership | null;
  setActiveOrg: (orgId: string) => void;
  orgType: OrgType | null;
  role: OrgRole | null;
  loading: boolean;
}

const Ctx = createContext<ConsoleCtx | null>(null);

export function ConsoleProvider({ children }: { children: ReactNode }) {
  const [orgs, setOrgs] = useState<OrgMembership[]>([]);
  const [activeOrg, setActiveOrgState] = useState<OrgMembership | null>(null);
  const [loading, setLoading] = useState(true);

  const setActiveOrg = useCallback((orgId: string) => {
    const found = orgs.find((m) => m.org.id === orgId);
    if (found) {
      setActiveOrgState(found);
      localStorage.setItem(ORG_KEY, orgId);
    }
  }, [orgs]);

  useEffect(() => {
    (async () => {
      try {
        const memberships = await fetchMemberships();
        setOrgs(memberships);

        // Auto-select: check subdomain, then localStorage, then first
        const hostname = window.location.hostname;
        const slug = hostname.split(".")[0];
        const bySlug = memberships.find((m) => m.org.slug === slug);
        const savedId = localStorage.getItem(ORG_KEY);
        const bySaved = savedId ? memberships.find((m) => m.org.id === savedId) : null;
        setActiveOrgState(bySlug ?? bySaved ?? memberships[0] ?? null);
      } catch { /* ignore */ }
      finally { setLoading(false); }
    })();
  }, []);

  return (
    <Ctx.Provider value={{
      orgs, activeOrg, setActiveOrg,
      orgType: activeOrg?.org.type ?? null,
      role: activeOrg?.role ?? null,
      loading,
    }}>
      {children}
    </Ctx.Provider>
  );
}

export function useConsole(): ConsoleCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useConsole must be used within ConsoleProvider");
  return ctx;
}
