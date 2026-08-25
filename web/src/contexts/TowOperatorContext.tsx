import { createContext, useContext, useState, useEffect, useCallback, type ReactNode } from "react";
import { useNavigate, useLocation } from "react-router-dom";
import {
  fetchMyActive,
  fetchMyUnits,
  fetchMyHistory,
  setAvailability,
  respondToOffer,
  type DispatchResponse,
  type TowUnitInfo,
  type PendingOffer,
  type OfferRespondResult,
} from "../api";
import { useNotifications } from "../hooks/useNotifications";

interface TowOperatorCtx {
  unit: TowUnitInfo | null;
  dispatch: DispatchResponse | null;
  available: boolean;
  offers: PendingOffer[];
  pendingCount: number;
  loading: boolean;
  setDispatch: (d: DispatchResponse | null) => void;
  setAvailable: (v: boolean) => void;
  acceptOffer: (offerId: string) => Promise<OfferRespondResult>;
  rejectOffer: (offerId: string) => Promise<void>;
  history: DispatchResponse[];
  refreshHistory: () => Promise<void>;
}

const Ctx = createContext<TowOperatorCtx | null>(null);

const STATUS_ROUTE: Record<string, (id: string) => string> = {
  assigned: (id) => `/operator/service/${id}`,
  on_route: (id) => `/operator/service/${id}`,
  on_site: (id) => `/operator/service/${id}`,
  towing: (id) => `/operator/service/${id}`,
  delivered: (id) => `/operator/receipt/${id}`,
  entered_shop: (id) => `/operator/receipt/${id}`,
};

export function TowOperatorProvider({ children }: { children: ReactNode }) {
  const [unit, setUnit] = useState<TowUnitInfo | null>(null);
  const [dispatch, setDispatch] = useState<DispatchResponse | null>(null);
  const [available, setAvailableState] = useState(false);
  const [history, setHistory] = useState<DispatchResponse[]>([]);
  const [loading, setLoading] = useState(true);
  const nav = useNavigate();
  const location = useLocation();
  const { offers, pendingCount, reject } = useNotifications();

  const refreshHistory = useCallback(async () => {
    try {
      const h = await fetchMyHistory();
      setHistory(h);
    } catch { /* ignore */ }
  }, []);

  const handleSetAvailable = useCallback(async (v: boolean) => {
    setAvailableState(v);
    try {
      if (unit) await setAvailability(unit.id, v);
    } catch {
      setAvailableState(!v);
    }
  }, [unit]);

  const acceptOffer = useCallback(async (offerId: string) => {
    const result = await respondToOffer(offerId, "accept");
    return result;
  }, []);

  const rejectOffer = useCallback(async (offerId: string) => {
    await reject(offerId);
  }, [reject]);

  useEffect(() => {
    (async () => {
      try {
        const [units, active] = await Promise.all([
          fetchMyUnits(),
          fetchMyActive(),
        ]);
        if (units.length > 0) {
          setUnit(units[0]);
          setAvailableState(units[0].available);
        }
        setDispatch(active);
        await refreshHistory();
        if (active && location.pathname === "/operator") {
          const routeFn = STATUS_ROUTE[active.status];
          if (routeFn) nav(routeFn(active.id), { replace: true });
        }
      } catch { /* ignore */ }
      finally { setLoading(false); }
    })();
  }, []);

  return (
    <Ctx.Provider value={{
      unit, dispatch, available, offers, pendingCount, loading,
      setDispatch, setAvailable: handleSetAvailable,
      acceptOffer, rejectOffer, history, refreshHistory,
    }}>
      {children}
    </Ctx.Provider>
  );
}

export function useTowOperator(): TowOperatorCtx {
  const ctx = useContext(Ctx);
  if (!ctx) throw new Error("useTowOperator must be used within TowOperatorProvider");
  return ctx;
}
