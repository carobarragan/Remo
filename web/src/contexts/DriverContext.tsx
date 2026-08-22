import { createContext, useContext, useState, useEffect, useCallback, type ReactNode } from "react";
import { useNavigate, useLocation } from "react-router-dom";
import {
  fetchMyActive,
  fetchMyVehicles,
  type DispatchResponse,
  type UserVehicleResponse,
} from "../api";

interface DriverCtx {
  dispatch: DispatchResponse | null;
  vehicle: UserVehicleResponse | null;
  vehicles: UserVehicleResponse[];
  loading: boolean;
  setDispatch: (d: DispatchResponse | null) => void;
  setVehicle: (v: UserVehicleResponse) => void;
  refreshVehicles: () => Promise<void>;
}

const Ctx = createContext<DriverCtx | null>(null);

const STATUS_ROUTE: Record<string, (id: string) => string> = {
  requested: () => "/request/search",
  offered: () => "/request/search",
  assigned: (id) => `/tracking/${id}`,
  on_route: (id) => `/tracking/${id}`,
  on_site: (id) => `/delivery/${id}`,
  towing: (id) => `/delivery/${id}`,
  delivered: (id) => `/delivery/${id}`,
  entered_shop: (id) => `/review/${id}`,
  exited_shop: (id) => `/review/${id}`,
};

export function DriverProvider({ children }: { children: ReactNode }) {
  const [dispatch, setDispatch] = useState<DispatchResponse | null>(null);
  const [vehicle, setVehicle] = useState<UserVehicleResponse | null>(null);
  const [vehicles, setVehicles] = useState<UserVehicleResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const nav = useNavigate();
  const location = useLocation();

  const refreshVehicles = useCallback(async () => {
    try {
      const v = await fetchMyVehicles();
      setVehicles(v);
      const defaultV = v.find((x) => x.is_default) ?? v[0] ?? null;
      setVehicle(defaultV);
    } catch { /* ignore */ }
  }, []);

  useEffect(() => {
    (async () => {
      try {
        const [active] = await Promise.all([fetchMyActive(), refreshVehicles()]);
        setDispatch(active);
        if (active && location.pathname === "/home") {
          const routeFn = STATUS_ROUTE[active.status];
          if (routeFn) nav(routeFn(active.id), { replace: true });
        }
      } catch { /* ignore */ }
      finally { setLoading(false); }
    })();
  }, []);

  return (
    <Ctx.Provider value={{ dispatch, vehicle, vehicles, loading, setDispatch, setVehicle, refreshVehicles }}>
      {children}
    </Ctx.Provider>
  );
}

export function useDriver(): DriverCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useDriver must be used within DriverProvider");
  return ctx;
}
