import { createContext, useContext, useState, useCallback, type ReactNode } from "react";
import { Navigate, useLocation } from "react-router-dom";
import {
  sendOtp as apiSendOtp,
  verifyOtp as apiVerifyOtp,
  completeRegistration as apiCompleteRegistration,
  getToken, clearToken,
} from "./api";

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

export function isMaster(user: ParsedToken): boolean {
  return user.roles.length >= 3;
}

export function roleHome(user: ParsedToken): string {
  const r = user.roles;
  if (r.includes("dispatcher")) return "/console/dispatch";
  if (r.includes("tow_operator")) return "/operator";
  if (r.includes("driver")) return "/home";
  return "/";
}

interface AuthCtx {
  user: ParsedToken | null;
  sendOtp: (email: string) => Promise<void>;
  verifyOtp: (email: string, code: string) => Promise<{ needsRole: boolean; user: ParsedToken | null }>;
  completeRegistration: (email: string, role: string) => Promise<ParsedToken>;
  logout: () => void;
  hasRole: (role: string) => boolean;
}

const Ctx = createContext<AuthCtx | null>(null);

export function AuthProvider({ children }: { children: ReactNode }) {
  const [user, setUser] = useState<ParsedToken | null>(() => {
    const t = getToken();
    if (!t) return null;
    const parsed = parseToken(t);
    if (!parsed || parsed.exp * 1000 < Date.now()) {
      clearToken();
      return null;
    }
    return parsed;
  });

  const sendOtp = useCallback(async (email: string) => {
    localStorage.setItem("remo-email", email);
    await apiSendOtp(email);
  }, []);

  const verifyOtp = useCallback(async (email: string, code: string) => {
    localStorage.setItem("remo-email", email);
    const res = await apiVerifyOtp(email, code);
    let parsed: ParsedToken | null = null;
    if (res.token) {
      parsed = parseToken(res.token.token);
      setUser(parsed);
      if (!parsed) throw new Error("Invalid token received");
    }
    return { needsRole: res.needs_role, user: parsed };
  }, []);

  const completeRegistration = useCallback(async (email: string, role: string) => {
    localStorage.setItem("remo-email", email);
    const res = await apiCompleteRegistration(email, role);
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

  return (
    <Ctx.Provider value={{ user, sendOtp, verifyOtp, completeRegistration, logout, hasRole }}>
      {children}
    </Ctx.Provider>
  );
}

export function useAuth(): AuthCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useAuth must be used within AuthProvider");
  return ctx;
}

/** Extract a display name from the stored email (part before @, capitalized). */
export function getUserName(): string {
  const email = localStorage.getItem("remo-email") ?? "";
  const local = email.split("@")[0] ?? "";
  if (!local) return "";
  return local.charAt(0).toUpperCase() + local.slice(1).toLowerCase();
}

export function RoleGuard({ roles, children }: { roles: string[]; children: ReactNode }) {
  const { user } = useAuth();
  const location = useLocation();
  if (!user) {
    const redirect = encodeURIComponent(location.pathname);
    return <Navigate to={`/login?redirect=${redirect}&expired=1`} replace />;
  }
  const allowed = roles.some((r) => user.roles.includes(r));
  if (!allowed) return <Navigate to={roleHome(user)} replace />;
  return <>{children}</>;
}
