import { req, authHeaders } from "./client";

export type OrgType = "operator" | "insurer" | "tow_company";
export type OrgRole = "admin" | "dispatch" | "read_only" | "billing";

export interface OrgInfo {
  id: string;
  name: string;
  slug: string;
  type: OrgType;
}

export interface OrgMembership {
  id: string;
  org: OrgInfo;
  role: OrgRole;
}

// Until backend implements GET /console/memberships, return mock data
export async function fetchMemberships(): Promise<OrgMembership[]> {
  try {
    return await req<OrgMembership[]>("/console/memberships", {
      headers: { ...authHeaders(), "content-type": "application/json" },
    });
  } catch {
    // Fallback: mock single "operator" org so the shell works before backend
    return [{
      id: "mock-membership",
      org: { id: "mock-org", name: "Remo Operaciones", slug: "remo", type: "operator" },
      role: "admin",
    }];
  }
}

export function orgHeaders(orgId: string): Record<string, string> {
  return { ...authHeaders(), "x-org-id": orgId, "content-type": "application/json" };
}
