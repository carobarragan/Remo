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
  photos?: any[];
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

/** POST /auth/otp/send -- requests a code for the given email. */
export async function sendOtp(email: string): Promise<void> {
  await req<unknown>("/auth/otp/send", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email }),
  });
}

export interface OtpVerifyResponse {
  token?: TokenResponse;
  needs_role: boolean;
}

/** POST /auth/otp/verify -- verifies a code. */
export async function verifyOtp(email: string, code: string): Promise<OtpVerifyResponse> {
  return req<OtpVerifyResponse>("/auth/otp/verify", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, code }),
  });
}

/** POST /auth/otp/register -- completes registration after OTP verification. */
export async function completeRegistration(email: string, role: string): Promise<TokenResponse> {
  const data = await req<TokenResponse>("/auth/otp/register", {
    method: "POST",
    headers: { "content-type": "application/json" },
    body: JSON.stringify({ email, role }),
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

/** PUT /tow-units/:id/availability — set the operator's availability. */
export async function setAvailability(unitId: string, available: boolean): Promise<void> {
  await req<void>(`/tow-units/${unitId}/availability`, {
    method: "PUT",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ available }),
  });
}

export interface HistoryEntry {
  id: string;
  vehicle_plate: string;
  status: string;
  incident_lat: number | null;
  incident_lon: number | null;
  created_at: string;
  completed_at: string | null;
  review_score: number | null;
  review_tags: string[];
}

/** GET /dispatches/my-history — completed dispatches for the current tow operator. */
export async function fetchMyHistory(): Promise<HistoryEntry[]> {
  return req<HistoryEntry[]>("/dispatches/my-history", {
    method: "GET",
    headers: { ...authHeaders() },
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

// ── Intake SSE ──────────────────────────────────────────────────────────────

/** SSE intake request — sends a message and returns an EventSource-like reader. */
export interface IntakeMessage {
  message: string;
  location: { lat: number; lon: number } | null;
  conversation_id: string | null;
  image?: { mime_type: string; data: string };
}

export interface IntakeFieldEvent {
  type: "field";
  key: string;
  value: string;
}

export interface IntakeQuestionEvent {
  type: "question";
  text: string;
  conversation_id: string;
}

export interface IntakeCompleteEvent {
  type: "complete";
  request: {
    plate: string;
    class: string;
    fuel: string;
    drivetrain: string;
    transmission: string;
    low_clearance: boolean;
    incident_lat: number;
    incident_lon: number;
    summary?: string;
  };
}

export interface IntakeErrorEvent {
  type: "error";
  fallback: boolean;
  partial?: Record<string, unknown>;
}

export type IntakeEvent =
  | { type: "thinking"; text: string }
  | IntakeFieldEvent
  | IntakeQuestionEvent
  | IntakeCompleteEvent
  | IntakeErrorEvent;

// ── Reviews & Suggestions ────────────────────────────────────────────────────

export interface CreateReviewBody {
  dispatch_id: string;
  unit_id?: string;
  sentiment: string;
  score: number;
  tags: string[];
  summary?: string;
  conversation?: unknown;
}

export async function createReview(body: CreateReviewBody): Promise<void> {
  await req<void>("/reviews", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(body),
  });
}

export interface SuggestionResponse {
  id: string;
  category: string;
  message: string;
  votes: number;
  created_at: string;
  voted_by_me: boolean;
}

export async function fetchSuggestions(): Promise<SuggestionResponse[]> {
  return req<SuggestionResponse[]>("/suggestions?sort=votes&limit=50", {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function createSuggestion(category: string, message: string): Promise<void> {
  await req<void>("/suggestions", {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify({ category, message }),
  });
}

export async function voteSuggestion(id: string): Promise<void> {
  await req<void>(`/suggestions/${id}/vote`, {
    method: "POST",
    headers: { ...authHeaders() },
  });
}

export interface ReviewStatsResponse {
  avg_score: number;
  total: number;
  positive: number;
  neutral: number;
  negative: number;
  top_tags: { tag: string; count: number }[];
}

export async function fetchReviewStats(days?: number): Promise<ReviewStatsResponse> {
  const q = days ? `?days=${days}` : "";
  return req<ReviewStatsResponse>(`/reviews/stats${q}`, {
    method: "GET",
    headers: { ...authHeaders() },
  });
}

export async function feedbackChat(
  msg: IntakeMessage,
  onEvent: (event: unknown) => void
): Promise<void> {
  const res = await fetch(`${BASE}/feedback-chat`, {
    method: "POST",
    headers: { "content-type": "application/json", ...authHeaders() },
    body: JSON.stringify(msg),
  });
  if (!res.ok) { onEvent({ type: "error", message: "Error" }); return; }
  const reader = res.body?.getReader();
  if (!reader) { onEvent({ type: "error", message: "Error" }); return; }
  const decoder = new TextDecoder();
  let buffer = "";
  while (true) {
    const { done, value } = await reader.read();
    if (done) break;
    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split("\n");
    buffer = lines.pop() || "";
    for (const line of lines) {
      if (line.startsWith("data: ")) {
        try { onEvent(JSON.parse(line.slice(6))); } catch { /* skip malformed */ }
      }
    }
  }
}

/**
 * POST /intake as SSE — reads events from the response stream.
 * Calls `onEvent` for each parsed SSE event.
 * Returns a promise that resolves when the stream ends.
 */
export async function intakeRequest(
  msg: IntakeMessage,
  onEvent: (event: IntakeEvent) => void
): Promise<void> {
  const res = await fetch(`${BASE}/intake`, {
    method: "POST",
    headers: {
      "content-type": "application/json",
      ...authHeaders(),
    },
    body: JSON.stringify(msg),
  });

  if (!res.ok) {
    onEvent({ type: "error", fallback: true });
    return;
  }

  const reader = res.body?.getReader();
  if (!reader) {
    onEvent({ type: "error", fallback: true });
    return;
  }

  const decoder = new TextDecoder();
  let buffer = "";

  while (true) {
    const { done, value } = await reader.read();
    if (done) break;

    buffer += decoder.decode(value, { stream: true });
    const lines = buffer.split("\n");
    buffer = lines.pop() || "";

    for (const line of lines) {
      if (line.startsWith("data: ")) {
        try {
          const event: IntakeEvent = JSON.parse(line.slice(6));
          onEvent(event);
        } catch {
          // skip malformed events
        }
      }
    }
  }
}
