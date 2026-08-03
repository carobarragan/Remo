import { createContext, useContext, useState, useCallback, type ReactNode } from "react";
import { Navigate } from "react-router-dom";
import { login as apiLogin, getToken, clearToken } from "./api";

export interface ParsedToken {
  userId: string;
  roles: string[];
  exp: number;
}

export function parseToken(token: string): ParsedToken | null {
  try {
    const parts = token.split(".");
    if (parts.length !== 3) return null;
    const payload = JSON.parse(atob(parts[1]));
    return {
      userId: payload.sub ?? "",
      roles: Array.isArray(payload.roles) ? payload.roles : [],
      exp: payload.exp ?? 0,
    };
  } catch {
    return null;
  }
}

export function roleHome(user: ParsedToken): string {
  const r = user.roles;
  if (r.includes("dispatcher")) return "/console";
  if (r.includes("tow_operator")) return "/my-services";
  if (r.includes("driver")) return "/request";
  return "/";
}

interface AuthCtx {
  user: ParsedToken | null;
  login: (email: string, password: string) => Promise<ParsedToken>;
  logout: () => void;
  hasRole: (role: string) => boolean;
}

const Ctx = createContext<AuthCtx | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<ParsedToken | null>(() => {
    const t = getToken();
    return t ? parseToken(t) : null;
  });

  const login = useCallback(async (email: string, password: string) => {
    const res = await apiLogin(email, password);
    const parsed = parseToken(res.token);
    setUser(parsed);
    if (!parsed) throw new Error("Invalid token received");
    return parsed;
  }, []);

  const logout = useCallback(() => {
    clearToken();
    setUser(null);
  }, []);

  const hasRole = useCallback(
    (role: string) => user?.roles.includes(role) ?? false,
    [user]
  );

  return <Ctx.Provider value={{ user, login, logout, hasRole }}>{children}</Ctx.Provider>;
}

export function useAuth(): AuthCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useAuth must be used within AuthProvider");
  return ctx;
}

export function RoleGuard({ roles, children }: { roles: string[]; children: ReactNode }) {
  const { user } = useAuth();
  if (!user) return <Navigate to="/login" replace />;
  const allowed = roles.some((r) => user.roles.includes(r));
  if (!allowed) return <Navigate to={roleHome(user)} replace />;
  return <>{children}</>;
}
