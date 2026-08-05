// Thin API client for the Remo backend. Base URL comes from VITE_API_URL, defaulting to the
// Vite dev proxy (/api/v1 → http://127.0.0.1:8080, see vite.config.ts) to avoid CORS in dev.

const BASE = import.meta.env.VITE_API_URL ?? "/api/v1";
const TOKEN_KEY = "remo-token";

export const getToken = () => localStorage.getItem(TOKEN_KEY);
export const setToken = (t: string) => localStorage.setItem(TOKEN_KEY, t);
export const clearToken = () => localStorage.removeItem(TOKEN_KEY);

export interface TokenResponse {
  token: string;
  token_type: string;
  expires_in: number;
}

export interface VehicleResponse {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  required_tow_types: string[];
  capabilities_needed: string[];
}

export interface DispatchResponse {
  id: string;
  status: string;
  dttm_created: number;
  dttm_updated: number;
  vehicle: VehicleResponse;
  assigned_unit_id?: string;
  incident_lat?: number;
  incident_lon?: number;
}

export interface CreateDispatchBody {
  plate: string;
  class: string;
  fuel: string;
  drivetrain: string;
  transmission: string;
  low_clearance: boolean;
  incident_lat: number;
  incident_lon: number;
}

async function req<T>(path: string, init: RequestInit): Promise<T> {
  const res = await fetch(`${BASE}${path}`, init);
  if (res.status === 401) {
    clearToken();
    window.location.href = "/login";
    throw new Error("session expired");
  }
  const text = await res.text();
  if (!res.ok) {
    let msg = text;
    try {
      const j = JSON.parse(text);
      msg = j.error ?? j.message ?? text;
    } catch {
      /* keep raw text */
    }
    throw new Error(`${res.status} · ${msg || res.statusText}`);
  }
  return (text ? JSON.parse(text) : {}) as T;
}

function authHeaders(): Record<string, string> {
  const token = getToken();
  return token ? { authorization: `Bearer ${token}` } : {};
}

/** POST /auth/register — creates a user with the given role. */
export async function register(email: string, password: string, role: string): Promise<void> {
  await req<unknown>("/auth/register", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, password, role }),
  });
}

/** POST /auth/login — stores and returns the bearer token. */
export async function login(email: string, password: string): Promise<TokenResponse> {
  const data = await req<TokenResponse>("/auth/login", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, password }),
  });
  setToken(data.token);
  return data;
}

export interface CandidateResponse {
  unit_id: string;
  plate: string;
  tow_type: string;
  eta_seconds: number;
}

export interface PendingOffer {
  offer_id: string;
  dispatch_id: string;
  offered_at: string;
  expires_at: string;
  incident_lat: number | null;
  incident_lon: number | null;
  vehicle_plate: string;
}

export interface OfferRespondResult {
  offer_id: string;
  outcome: string;
  dispatch_id: string;
}

/** GET /dispatches — all dispatches, newest first (dispatcher view). */
export async function fetchDispatches(): Promise<DispatchResponse[]> {
  return req<DispatchResponse[]>("/dispatches", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

/** POST /dispatches — opens a dispatch; the backend derives the vehicle's compatibility. */
export async function createDispatch(body: CreateDispatchBody): Promise<DispatchResponse> {
  return req<DispatchResponse>("/dispatches", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
}

/** GET /dispatches/{id}/candidates — ranked compatible tow units for a dispatch. */
export async function fetchCandidates(dispatchId: string): Promise<CandidateResponse[]> {
  return req<CandidateResponse[]>(`/dispatches/${dispatchId}/candidates`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

/** GET /offers/pending — pending offers for the current tow operator. */
export async function fetchPendingOffers(): Promise<PendingOffer[]> {
  return req<PendingOffer[]>("/offers/pending", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export interface OfferHistoryEntry {
  offer_id: string;
  unit_id: string;
  outcome: string;
  offered_at: string;
  responded_at: string | null;
}

/** GET /dispatches/{id}/offers — offer history for a dispatch (dispatcher view). */
export async function fetchDispatchOffers(dispatchId: string): Promise<OfferHistoryEntry[]> {
  return req<OfferHistoryEntry[]>(`/dispatches/${dispatchId}/offers`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

/** POST /dispatches/{id}/transitions — transition a dispatch to a new status. */
export async function transitionDispatch(
  dispatchId: string,
  to: string
): Promise<DispatchResponse> {
  return req<DispatchResponse>(`/dispatches/${dispatchId}/transitions`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ to }),
  });
}

/** POST /offers/{id}/respond — accept or reject an offer. */
export async function respondToOffer(
  offerId: string,
  action: "accept" | "reject"
): Promise<OfferRespondResult> {
  return req<OfferRespondResult>(`/offers/${offerId}/respond`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ action }),
  });
}

/** SSE URL for tracking a dispatch's assigned tow unit. */
export function trackDispatchUrl(dispatchId: string): string {
  return `${BASE}/dispatches/${dispatchId}/track`;
}

/** SSE URL for all fleet positions (dispatcher). */
export function fleetPositionsUrl(): string {
  return `${BASE}/fleet/positions`;
}
